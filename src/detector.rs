use crate::catalog::AgentSpec;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone)]
pub struct AgentStatus {
    pub id: String,
    pub installed: bool,
    pub executable: Option<PathBuf>,
    pub version: Option<String>,
}

/// Directorios adicionales donde suelen instalarse binarios de agentes aunque
/// la terminal actual aún no haya recargado `PATH`.
fn extra_search_dirs() -> Vec<PathBuf> {
    let mut dirs_list = Vec::new();
    if let Some(home) = dirs::home_dir() {
        dirs_list.push(home.join(".local").join("bin"));
        dirs_list.push(home.join(".hermes").join("bin"));
        dirs_list.push(home.join(".pi").join("agent").join("bin"));
        dirs_list.push(home.join(".cargo").join("bin"));
        dirs_list.push(home.join(".opencode").join("bin"));
        dirs_list.push(home.join(".bun").join("bin"));
        dirs_list.push(home.join("go").join("bin"));
    }

    #[cfg(windows)]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            dirs_list.push(PathBuf::from(appdata).join("npm"));
        }
        if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
            dirs_list.push(PathBuf::from(&local_appdata).join("hermes").join("bin"));
            dirs_list.push(
                PathBuf::from(&local_appdata)
                    .join("agent-hub")
                    .join("bin"),
            );
            dirs_list.push(
                PathBuf::from(&local_appdata)
                    .join("Microsoft")
                    .join("WinGet")
                    .join("Links"),
            );
            dirs_list.push(PathBuf::from(local_appdata).join("Programs"));
        }
    }

    #[cfg(not(windows))]
    {
        dirs_list.push(PathBuf::from("/opt/homebrew/bin"));
        dirs_list.push(PathBuf::from("/usr/local/bin"));
    }

    dirs_list
}

fn find_executable(bin: &str) -> Option<PathBuf> {
    if let Ok(found) = which::which(bin) {
        return Some(found);
    }

    let candidate_names: Vec<String> = if cfg!(windows) {
        vec![
            format!("{bin}.exe"),
            format!("{bin}.cmd"),
            format!("{bin}.bat"),
            format!("{bin}.ps1"),
            bin.to_string(),
        ]
    } else {
        vec![bin.to_string()]
    };

    for dir in extra_search_dirs() {
        if !dir.is_dir() {
            continue;
        }
        for name in &candidate_names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

fn probe_version(exe: &Path, args: &[String]) -> Option<String> {
    let mut cmd = if cfg!(windows)
        && matches!(
            exe.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase()),
            Some(ext) if ext == "cmd" || ext == "bat"
        ) {
        let mut c = Command::new("cmd");
        c.arg("/C").arg(exe);
        for arg in args {
            c.arg(arg);
        }
        c
    } else if cfg!(windows)
        && matches!(
            exe.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase()),
            Some(ext) if ext == "ps1"
        ) {
        let mut c = Command::new("powershell");
        c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]);
        c.arg(exe);
        for arg in args {
            c.arg(arg);
        }
        c
    } else {
        let mut c = Command::new(exe);
        for arg in args {
            c.arg(arg);
        }
        c
    };

    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd.spawn().ok()?;
    let deadline = Instant::now() + Duration::from_millis(2500);

    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(40));
            }
            Err(_) => return None,
        }
    }

    let output = child.wait_with_output().ok()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let text = if !stdout.trim().is_empty() {
        stdout
    } else {
        stderr
    };

    let first_line = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())?;

    let clipped: String = first_line.chars().take(64).collect();
    Some(clipped)
}

/// Detecta todos los agentes del catálogo en paralelo ligero (sin bloquear la UI
/// cuando se invoca desde un hilo secundario).
pub fn scan_catalog(catalog: &[AgentSpec]) -> Vec<AgentStatus> {
    catalog
        .iter()
        .map(|spec| {
            let executable = spec.binaries.iter().find_map(|bin| find_executable(bin));
            let installed = executable.is_some();
            let version = executable
                .as_ref()
                .and_then(|exe| probe_version(exe, &spec.version_args));
            AgentStatus {
                id: spec.id.clone(),
                installed,
                executable,
                version,
            }
        })
        .collect()
}
