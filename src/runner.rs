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

#[cfg(windows)]
fn spawn_in_terminal(
    banner: &str,
    command_line: &str,
    working_dir: &str,
    context_tokens: u64,
) -> Result<(), String> {
    let script = format!(
        "$env:AGENT_HUB_CONTEXT_TOKENS = '{context_tokens}'; \
         $env:OLLAMA_CONTEXT_LENGTH = '{context_tokens}'; \
         $env:NUM_CTX = '{context_tokens}'; \
         Set-Location -LiteralPath {}; \
         Write-Host {} -ForegroundColor Cyan; \
         Write-Host 'OLLAMA_CONTEXT_LENGTH={context_tokens} | AGENT_HUB_CONTEXT_TOKENS={context_tokens}' -ForegroundColor DarkGray; \
         Write-Host ''; \
         {command_line}",
        quote_for_shell(working_dir),
        quote_for_shell(banner),
    );

    // Preferimos Windows Terminal si está instalado; si no, abrimos consola de PowerShell.
    if which::which("wt").is_ok() {
        Command::new("wt")
            .args(["-d", working_dir, "powershell", "-NoExit", "-Command", &script])
            .spawn()
            .map_err(|err| format!("No se pudo abrir Windows Terminal: {err}"))?;
        return Ok(());
    }

    Command::new("powershell")
        .args(["-NoExit", "-Command", &script])
        .current_dir(working_dir)
        .creation_flags(CREATE_NEW_CONSOLE)
        .spawn()
        .map_err(|err| format!("No se pudo abrir PowerShell: {err}"))?;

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
