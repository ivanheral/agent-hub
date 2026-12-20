use crate::catalog::AgentSpec;
use std::path::Path;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

/// Acción solicitada por el usuario sobre un agente.
#[derive(Debug, Clone, Copy)]
pub enum AgentAction {
    Install,
    Update,
    Launch,
}

impl AgentAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::Install => "Instalar",
            Self::Update => "Actualizar",
            Self::Launch => "Lanzar",
        }
    }
}

/// Ejecuta la acción indicada abriendo una terminal visible del sistema operativo.
pub fn run_action(
    spec: &AgentSpec,
    action: AgentAction,
    context_tokens: u64,
    extra_args: &str,
    working_dir: &str,
    detected_exe: Option<&Path>,
) -> Result<String, String> {
    let dir = resolve_working_dir(working_dir);
    let command_line = match action {
        AgentAction::Install => spec.install_cmd().to_string(),
        AgentAction::Update => spec.update_cmd().to_string(),
        AgentAction::Launch => build_launch_command(spec, context_tokens, extra_args, detected_exe),
    };

    let banner = format!(
        "[Agent Hub] {} -> {} (contexto: {} tokens)",
        action.label(),
        spec.name,
        context_tokens
    );

    spawn_in_terminal(&banner, &command_line, &dir, context_tokens)?;
    Ok(format!("{}: {}", action.label(), command_line))
}

fn build_launch_command(
    spec: &AgentSpec,
    context_tokens: u64,
    extra_args: &str,
    detected_exe: Option<&Path>,
) -> String {
    let base = if let Some(exe) = detected_exe {
        // Conserva posibles subcomandos (p. ej. "goose session").
        let mut parts = spec.launch_cmd.split_whitespace();
        let _first = parts.next();
        let rest: Vec<&str> = parts.collect();
        let quoted_exe = quote_for_shell(&exe.to_string_lossy());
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
    } else {
        spec.launch_cmd.to_string()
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
) -> Result<(), String> {
    let shell = preferred_powershell();
    // Si caemos a Windows PowerShell 5.1 tras heredarse PSModulePath de PowerShell 7,
    // cmdlets integrados como `Get-FileHash` pueden no encontrarse sin limpiar/cargar el módulo.
    let module_bootstrap = if shell == "powershell.exe" {
        "if (-not (Get-Command Get-FileHash -ErrorAction SilentlyContinue)) { $env:PSModulePath = \"$PSHOME\\Modules;$env:PSModulePath\"; Import-Module Microsoft.PowerShell.Utility -ErrorAction SilentlyContinue }\n"
    } else {
        ""
    };

    let script = format!(
        "{module_bootstrap}\
         $env:AGENT_HUB_CONTEXT_TOKENS = '{context_tokens}'\n\
         $env:OLLAMA_CONTEXT_LENGTH = '{context_tokens}'\n\
         $env:NUM_CTX = '{context_tokens}'\n\
         Set-Location -LiteralPath {}\n\
         Write-Host {} -ForegroundColor Cyan\n\
         Write-Host 'OLLAMA_CONTEXT_LENGTH={context_tokens} | AGENT_HUB_CONTEXT_TOKENS={context_tokens}' -ForegroundColor DarkGray\n\
         Write-Host ''\n\
         {command_line}\n",
        quote_for_shell(working_dir),
        quote_for_shell(banner),
    );
    // `-EncodedCommand` evita que Windows Terminal (`wt.exe`) interprete `;` o comillas
    // del comando como separadores de pestañas/paneles.
    let encoded = encode_powershell_command(&script);

    // Preferimos Windows Terminal si está instalado; si no, abrimos consola de PowerShell.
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
            .map_err(|err| format!("No se pudo abrir Windows Terminal: {err}"))?;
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
        .map_err(|err| format!("No se pudo abrir {shell}: {err}"))?;

    Ok(())
}

#[cfg(target_os = "macos")]
fn spawn_in_terminal(
    banner: &str,
    command_line: &str,
    working_dir: &str,
    context_tokens: u64,
) -> Result<(), String> {
    let inner = format!(
        "cd {} && export AGENT_HUB_CONTEXT_TOKENS={context_tokens} OLLAMA_CONTEXT_LENGTH={context_tokens} NUM_CTX={context_tokens} && printf '%s\\n\\n' {} && {command_line}",
        quote_for_shell(working_dir),
        quote_for_shell(banner),
    );
    let escaped = inner.replace('\\', "\\\\").replace('"', "\\\"");
    let apple_script = format!("tell application \"Terminal\" to do script \"{escaped}\"");

    Command::new("osascript")
        .args(["-e", "tell application \"Terminal\" to activate"])
        .args(["-e", &apple_script])
        .spawn()
        .map_err(|err| format!("No se pudo abrir Terminal.app: {err}"))?;

    Ok(())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn spawn_in_terminal(
    banner: &str,
    command_line: &str,
    working_dir: &str,
    context_tokens: u64,
) -> Result<(), String> {
    let inner = format!(
        "cd {} && export AGENT_HUB_CONTEXT_TOKENS={context_tokens} OLLAMA_CONTEXT_LENGTH={context_tokens} NUM_CTX={context_tokens} && printf '%s\\n\\n' {} && {command_line}; echo ''; read -r -p 'Pulsa Enter para cerrar...'",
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

    Err("No se encontró un emulador de terminal compatible en Linux.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_powershell_command_without_shell_metachars() {
        let encoded = encode_powershell_command("irm https://example.com/a.ps1 | iex; echo ok");
        assert!(!encoded.is_empty());
        assert!(!encoded.contains(';'));
        assert!(!encoded.contains(' '));
        assert!(!encoded.contains('"'));
        // UTF-16LE base64 de "A" ([0x41, 0x00]) es "QQA="
        assert_eq!(encode_powershell_command("A"), "QQA=");
    }
}
