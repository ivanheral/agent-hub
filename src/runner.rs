use crate::catalog::AgentSpec;
use crate::config::LaunchShell;
use crate::i18n::{ActionKey, Language, Strings};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

/// Acción solicitada por el usuario sobre un agente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentAction {
    Install,
    Update,
    Uninstall,
    Launch,
}

impl AgentAction {
    pub fn key(self) -> ActionKey {
        match self {
            Self::Install => ActionKey::Install,
            Self::Update => ActionKey::Update,
            Self::Uninstall => ActionKey::Uninstall,
            Self::Launch => ActionKey::Launch,
        }
    }
}

/// Resultado de lanzar una acción en una terminal externa.
pub struct RunOutcome {
    pub message: String,
    /// Archivo testigo que se crea al terminar Instalar/Actualizar/Desinstalar.
    pub done_marker: Option<PathBuf>,
}

fn new_done_marker(agent_id: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("agent-hub-done-{agent_id}-{nanos}.flag"))
}

/// Lee el archivo testigo y devuelve `Some(true)` si terminó con éxito (`0`),
/// `Some(false)` si terminó con error, o `None` si aún no existe.
pub fn read_done_marker(path: &Path) -> Option<bool> {
    if !path.exists() {
        return None;
    }
    let content = fs::read_to_string(path).unwrap_or_default();
    let trimmed = content.trim();
    let ok = trimmed.is_empty() || trimmed == "0" || trimmed.eq_ignore_ascii_case("done");
    Some(ok)
}

/// Devuelve la línea de comando exacta que se ejecutará para la acción indicada.
pub fn preview_command(
    spec: &AgentSpec,
    action: AgentAction,
    context_tokens: u64,
    extra_args: &str,
    detected_exe: Option<&Path>,
    launch_shell: LaunchShell,
) -> String {
    let use_cmd = matches!(action, AgentAction::Launch) && launch_shell == LaunchShell::Cmd;
    match action {
        AgentAction::Install => spec.install_cmd().to_string(),
        AgentAction::Update => resolve_update_command(spec, detected_exe),
        AgentAction::Uninstall => resolve_uninstall_command(spec, detected_exe),
        AgentAction::Launch => {
            build_launch_command(spec, context_tokens, extra_args, detected_exe, use_cmd)
        }
    }
}

/// Ejecuta la acción indicada abriendo una terminal visible del sistema operativo.
#[allow(clippy::too_many_arguments)]
pub fn run_action(
    spec: &AgentSpec,
    action: AgentAction,
    context_tokens: u64,
    extra_args: &str,
    working_dir: &str,
    detected_exe: Option<&Path>,
    launch_shell: LaunchShell,
    lang: Language,
) -> Result<RunOutcome, String> {
    let s = Strings::new(lang);
    let dir = resolve_working_dir(working_dir);
    let use_cmd = matches!(action, AgentAction::Launch) && launch_shell == LaunchShell::Cmd;
    let command_line = preview_command(
        spec,
        action,
        context_tokens,
        extra_args,
        detected_exe,
        launch_shell,
    );

    let action_label = s.action_label(action.key());
    let banner = s.banner_text(action_label, &spec.name, context_tokens);

    let done_marker = matches!(
        action,
        AgentAction::Install | AgentAction::Update | AgentAction::Uninstall
    )
    .then(|| new_done_marker(&spec.id));

    spawn_in_terminal(
        &banner,
        &command_line,
        &dir,
        context_tokens,
        use_cmd,
        done_marker.as_deref(),
        lang,
    )?;

    Ok(RunOutcome {
        message: format!("{action_label}: {command_line}"),
        done_marker,
    })
}

fn is_npm_global_path(path: &Path) -> bool {
    let lower = path.to_string_lossy().replace('\\', "/").to_ascii_lowercase();
    lower.contains("/appdata/roaming/npm/")
        || lower.contains("/node_modules/")
        || lower.contains("/.nvm/")
        || lower.contains("/pnpm/")
        || lower.contains("/npm-global/")
}

/// Elige el comando de actualización adecuado según cómo esté instalado el binario detectado.
fn resolve_update_command(spec: &AgentSpec, detected_exe: Option<&Path>) -> String {
    if let Some(exe) = detected_exe {
        if !is_npm_global_path(exe) {
            let quoted = quote_for_shell(&exe.to_string_lossy());
            match spec.id.as_str() {
                "claude" => {
                    return if cfg!(windows) {
                        format!(
                            "Remove-Item Env:DISABLE_AUTOUPDATER -ErrorAction SilentlyContinue; & {quoted} update"
                        )
                    } else {
                        format!("env -u DISABLE_AUTOUPDATER {quoted} update")
                    };
                }
                "pi" => {
                    return if cfg!(windows) {
                        format!("& {quoted} update self")
                    } else {
                        format!("{quoted} update self")
                    };
                }
                _ => {}
            }
        }
    }
    spec.update_cmd().to_string()
}

/// Evita ejecutar `npm uninstall` cuando el binario detectado de Claude Code es nativo.
fn resolve_uninstall_command(spec: &AgentSpec, detected_exe: Option<&Path>) -> String {
    if let Some(exe) = detected_exe {
        if spec.id == "claude" && !is_npm_global_path(exe) {
            let quoted = quote_for_shell(&exe.to_string_lossy());
            return if cfg!(windows) {
                format!(
                    "Remove-Item -Force -ErrorAction SilentlyContinue {quoted}; if (Test-Path \"$env:USERPROFILE\\.local\\share\\claude\") {{ Remove-Item -Recurse -Force \"$env:USERPROFILE\\.local\\share\\claude\" }}"
                )
            } else {
                format!("rm -f {quoted} && rm -rf \"$HOME/.local/share/claude\"")
            };
        }
    }
    spec.uninstall_cmd().to_string()
}

fn build_launch_command(
    spec: &AgentSpec,
    context_tokens: u64,
    extra_args: &str,
    detected_exe: Option<&Path>,
    use_cmd: bool,
) -> String {
    let base = if let Some(exe) = detected_exe {
        let mut parts = spec.launch_cmd.split_whitespace();
        let _first = parts.next();
        let rest: Vec<&str> = parts.collect();
        let exe_str = exe.to_string_lossy();
        if cfg!(windows) && use_cmd {
            let quoted = format!("\"{}\"", exe_str.replace('"', "\"\""));
            if rest.is_empty() {
                quoted
            } else {
                format!("{quoted} {}", rest.join(" "))
            }
        } else {
            let quoted_exe = quote_for_shell(&exe_str);
            if cfg!(windows) {
                if rest.is_empty() {
                    format!("& {quoted_exe}")
                } else {
                    format!("& {quoted_exe} {}", rest.join(" "))
                }
            } else if rest.is_empty() {
                quoted_exe
            } else {
                format!("{quoted_exe} {}", rest.join(" "))
            }
        }
    } else {
        spec.launch_cmd.clone()
    };

    let trimmed_extra = extra_args.trim();
    if trimmed_extra.is_empty() {
        base
    } else {
        let expanded = trimmed_extra.replace("{context}", &context_tokens.to_string());
        format!("{base} {expanded}")
    }
}

fn resolve_working_dir(raw: &str) -> String {
    let candidate = Path::new(raw.trim());
    if !raw.trim().is_empty() && candidate.is_dir() {
        return candidate.to_string_lossy().into_owned();
    }
    dirs::home_dir()
        .or_else(|| std::env::current_dir().ok())
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| ".".to_string())
}

fn quote_for_shell(value: &str) -> String {
    if cfg!(windows) {
        format!("'{}'", value.replace('\'', "''"))
    } else {
        format!("'{}'", value.replace('\'', "'\\''"))
    }
}

/// Escapa metacaracteres de `cmd.exe` para mostrar texto literal de forma segura con `echo`.
#[cfg(any(windows, test))]
fn escape_cmd_echo(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 8);
    for ch in value.chars() {
        match ch {
            '^' | '&' | '|' | '<' | '>' | '(' | ')' => {
                out.push('^');
                out.push(ch);
            }
            '%' => out.push_str("%%"),
            '\r' | '\n' => out.push(' '),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(any(windows, test))]
fn encode_powershell_command(script: &str) -> String {
    let mut bytes = Vec::with_capacity(script.len() * 2);
    for unit in script.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    base64_encode(&bytes)
}

#[cfg(any(windows, test))]
fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(windows)]
fn preferred_powershell() -> &'static str {
    if which::which("pwsh").is_ok() {
        "pwsh.exe"
    } else {
        "powershell.exe"
    }
}

#[cfg(windows)]
fn spawn_in_terminal(
    banner: &str,
    command_line: &str,
    working_dir: &str,
    context_tokens: u64,
    use_cmd: bool,
    done_marker: Option<&Path>,
    lang: Language,
) -> Result<(), String> {
    let s = Strings::new(lang);

    if use_cmd {
        let safe_banner = escape_cmd_echo(banner);
        // No interpolamos `working_dir` en `cd /d`: lo fijamos mediante `current_dir` / `wt -d`.
        let cmd_script = format!(
            "set \"AGENT_HUB_CONTEXT_TOKENS={context_tokens}\" && \
             set \"OLLAMA_CONTEXT_LENGTH={context_tokens}\" && \
             set \"NUM_CTX={context_tokens}\" && \
             set \"CLAUDE_CODE_MAX_CONTEXT_TOKENS={context_tokens}\" && \
             echo {safe_banner} && \
             echo. && \
             {command_line}"
        );

        if which::which("wt").is_ok() {
            Command::new("wt")
                .args(["-d", working_dir, "cmd.exe", "/K", &cmd_script])
                .current_dir(working_dir)
                .spawn()
                .map_err(|err| s.err_spawn_terminal("Windows Terminal (cmd)", &err.to_string()))?;
            return Ok(());
        }

        Command::new("cmd.exe")
            .args(["/K", &cmd_script])
            .current_dir(working_dir)
            .creation_flags(CREATE_NEW_CONSOLE)
            .spawn()
            .map_err(|err| s.err_spawn_terminal("cmd.exe", &err.to_string()))?;
        return Ok(());
    }

    let shell = preferred_powershell();
    let module_bootstrap = if shell == "powershell.exe" {
        "if (-not (Get-Command Get-FileHash -ErrorAction SilentlyContinue)) { $env:PSModulePath = \"$PSHOME\\Modules;$env:PSModulePath\"; Import-Module Microsoft.PowerShell.Utility -ErrorAction SilentlyContinue }\n"
    } else {
        ""
    };

    let body = if let Some(marker) = done_marker {
        format!(
            "$global:LASTEXITCODE = 0\n\
             $__hubExit = 0\n\
             try {{\n\
             {command_line}\n\
             if (-not $?) {{ $__hubExit = 1 }}\n\
             if ($LASTEXITCODE -is [int] -and $LASTEXITCODE -ne 0) {{ $__hubExit = $LASTEXITCODE }}\n\
             }} catch {{\n\
             $__hubExit = 1\n\
             Write-Host $_ -ForegroundColor Red\n\
             }} finally {{\n\
             Set-Content -LiteralPath {} -Value \"$__hubExit\" -ErrorAction SilentlyContinue\n\
             }}",
            quote_for_shell(&marker.to_string_lossy())
        )
    } else {
        command_line.to_string()
    };

    let script = format!(
        "{module_bootstrap}\
         $env:AGENT_HUB_CONTEXT_TOKENS = '{context_tokens}'\n\
         $env:OLLAMA_CONTEXT_LENGTH = '{context_tokens}'\n\
         $env:NUM_CTX = '{context_tokens}'\n\
         $env:CLAUDE_CODE_MAX_CONTEXT_TOKENS = '{context_tokens}'\n\
         Set-Location -LiteralPath {}\n\
         Write-Host {} -ForegroundColor Cyan\n\
         Write-Host 'OLLAMA_CONTEXT_LENGTH={context_tokens} | AGENT_HUB_CONTEXT_TOKENS={context_tokens}' -ForegroundColor DarkGray\n\
         Write-Host ''\n\
         {body}\n",
        quote_for_shell(working_dir),
        quote_for_shell(banner),
    );
    let encoded = encode_powershell_command(&script);

    if which::which("wt").is_ok() {
        Command::new("wt")
            .env_remove("PSModulePath")
            .args([
                "-d",
                working_dir,
                shell,
                "-NoLogo",
                "-NoExit",
                "-ExecutionPolicy",
                "Bypass",
                "-EncodedCommand",
                &encoded,
            ])
            .spawn()
            .map_err(|err| s.err_spawn_terminal("Windows Terminal", &err.to_string()))?;
        return Ok(());
    }

    Command::new(shell)
        .env_remove("PSModulePath")
        .args([
            "-NoLogo",
            "-NoExit",
            "-ExecutionPolicy",
            "Bypass",
            "-EncodedCommand",
            &encoded,
        ])
        .current_dir(working_dir)
        .creation_flags(CREATE_NEW_CONSOLE)
        .spawn()
        .map_err(|err| s.err_spawn_terminal(shell, &err.to_string()))?;

    Ok(())
}

#[cfg(target_os = "macos")]
fn spawn_in_terminal(
    banner: &str,
    command_line: &str,
    working_dir: &str,
    context_tokens: u64,
    _use_cmd: bool,
    done_marker: Option<&Path>,
    lang: Language,
) -> Result<(), String> {
    let s = Strings::new(lang);
    let marker_suffix = done_marker
        .map(|m| {
            format!(
                "; rc=$?; printf '%s' \"$rc\" > {}",
                quote_for_shell(&m.to_string_lossy())
            )
        })
        .unwrap_or_default();
    let inner = format!(
        "cd {} && export AGENT_HUB_CONTEXT_TOKENS={context_tokens} OLLAMA_CONTEXT_LENGTH={context_tokens} NUM_CTX={context_tokens} CLAUDE_CODE_MAX_CONTEXT_TOKENS={context_tokens} && printf '%s\\n\\n' {} && ({command_line}){marker_suffix}",
        quote_for_shell(working_dir),
        quote_for_shell(banner),
    );
    let escaped = inner.replace('\\', "\\\\").replace('"', "\\\"");
    let apple_script = format!("tell application \"Terminal\" to do script \"{escaped}\"");

    Command::new("osascript")
        .args(["-e", "tell application \"Terminal\" to activate"])
        .args(["-e", &apple_script])
        .spawn()
        .map_err(|err| s.err_spawn_terminal("Terminal.app", &err.to_string()))?;

    Ok(())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn spawn_in_terminal(
    banner: &str,
    command_line: &str,
    working_dir: &str,
    context_tokens: u64,
    _use_cmd: bool,
    done_marker: Option<&Path>,
    lang: Language,
) -> Result<(), String> {
    let s = Strings::new(lang);
    let marker_suffix = done_marker
        .map(|m| {
            format!(
                "; rc=$?; printf '%s' \"$rc\" > {}",
                quote_for_shell(&m.to_string_lossy())
            )
        })
        .unwrap_or_default();
    let inner = format!(
        "cd {} && export AGENT_HUB_CONTEXT_TOKENS={context_tokens} OLLAMA_CONTEXT_LENGTH={context_tokens} NUM_CTX={context_tokens} CLAUDE_CODE_MAX_CONTEXT_TOKENS={context_tokens} && printf '%s\\n\\n' {} && ({command_line}){marker_suffix}; echo ''; read -r -p 'Press Enter to close...'",
        quote_for_shell(working_dir),
        quote_for_shell(banner),
    );

    let candidates: &[(&str, &[&str])] = &[
        ("x-terminal-emulator", &["-e", "sh", "-lc"]),
        ("gnome-terminal", &["--", "sh", "-lc"]),
        ("konsole", &["-e", "sh", "-lc"]),
        ("alacritty", &["-e", "sh", "-lc"]),
        ("kitty", &["sh", "-lc"]),
        ("xterm", &["-e", "sh", "-lc"]),
    ];

    for (term, args) in candidates {
        if which::which(term).is_ok() {
            let mut cmd = Command::new(term);
            cmd.args(*args).arg(&inner).current_dir(working_dir);
            if cmd.spawn().is_ok() {
                return Ok(());
            }
        }
    }

    Err(s.err_no_linux_terminal().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_cmd_echo_metacharacters() {
        assert_eq!(escape_cmd_echo("a & b (c) | 100%"), "a ^& b ^(c^) ^| 100%%");
    }

    #[test]
    fn read_done_marker_distinguishes_success_and_error() {
        let ok_path = std::env::temp_dir().join("agent-hub-test-marker-ok.flag");
        let err_path = std::env::temp_dir().join("agent-hub-test-marker-err.flag");
        fs::write(&ok_path, "0").unwrap();
        fs::write(&err_path, "1").unwrap();
        assert_eq!(read_done_marker(&ok_path), Some(true));
        assert_eq!(read_done_marker(&err_path), Some(false));
        let _ = fs::remove_file(&ok_path);
        let _ = fs::remove_file(&err_path);
    }

    #[test]
    fn encodes_powershell_command_without_shell_metachars() {
        let encoded = encode_powershell_command("irm https://example.com/a.ps1 | iex; echo ok");
        assert!(!encoded.is_empty());
        assert!(!encoded.contains(';'));
        assert!(!encoded.contains(' '));
        assert!(!encoded.contains('"'));
        assert_eq!(encode_powershell_command("A"), "QQA=");
    }

    #[test]
    fn prefers_native_self_update_for_standalone_claude_and_pi() {
        let catalog = crate::catalog::builtin_catalog();
        let claude = catalog.iter().find(|a| a.id == "claude").unwrap();
        let pi = catalog.iter().find(|a| a.id == "pi").unwrap();

        let native_claude = Path::new(r"C:\Users\demo\.local\bin\claude.exe");
        let npm_claude = Path::new(r"C:\Users\demo\AppData\Roaming\npm\claude.cmd");
        assert!(resolve_update_command(claude, Some(native_claude)).contains(" update"));
        assert!(resolve_update_command(claude, Some(native_claude)).contains("DISABLE_AUTOUPDATER"));
        assert!(resolve_update_command(claude, Some(npm_claude)).contains("npm install"));

        let native_pi = Path::new(r"C:\Users\demo\.pi\agent\bin\pi.cmd");
        let npm_pi = Path::new(r"C:\Users\demo\AppData\Roaming\npm\pi.cmd");
        assert!(resolve_update_command(pi, Some(native_pi)).contains("update self"));
        assert!(resolve_update_command(pi, Some(npm_pi)).contains("npm install"));
    }

    #[test]
    fn uninstalls_native_claude_without_npm() {
        let catalog = crate::catalog::builtin_catalog();
        let claude = catalog.iter().find(|a| a.id == "claude").unwrap();
        let native_claude = Path::new(r"C:\Users\demo\.local\bin\claude.exe");
        let cmd = resolve_uninstall_command(claude, Some(native_claude));
        assert!(!cmd.contains("npm uninstall"));
        assert!(cmd.contains("claude"));
    }
}
