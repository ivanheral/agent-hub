use crate::catalog::AgentSpec;
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Límite de bytes leídos de stdout/stderr al consultar `--version`.
const MAX_VERSION_OUTPUT_BYTES: u64 = 16 * 1024;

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
        dirs_list.push(home.join(".volta").join("bin"));
        dirs_list.push(home.join("go").join("bin"));
        #[cfg(windows)]
        {
            dirs_list.push(home.join("scoop").join("shims"));
        }
    }

    #[cfg(windows)]
    {
        if let Ok(userprofile) = std::env::var("USERPROFILE") {
            let up = PathBuf::from(userprofile);
            dirs_list.push(up.join(".local").join("bin"));
            dirs_list.push(up.join("scoop").join("shims"));
            dirs_list.push(up.join(".volta").join("bin"));
        }
        if let Ok(appdata) = std::env::var("APPDATA") {
            let ap = PathBuf::from(appdata);
            dirs_list.push(ap.join("npm"));
            dirs_list.push(ap.join("fnm").join("aliases").join("default"));
        }
        if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
            let la = PathBuf::from(local_appdata);
            dirs_list.push(la.join("pnpm"));
            dirs_list.push(la.join("hermes").join("bin"));
            dirs_list.push(la.join("agent-hub").join("bin"));
            dirs_list.push(la.join("Microsoft").join("WinGet").join("Links"));
            dirs_list.push(la.join("Programs"));
        }
        for (var, suffix) in [
            ("NVM_SYMLINK", None),
            ("FNM_DIR", Some("aliases/default")),
            ("SCOOP", Some("shims")),
        ] {
            if let Ok(val) = std::env::var(var)
                && !val.trim().is_empty()
            {
                let mut path = PathBuf::from(val);
                if let Some(sub) = suffix {
                    for part in sub.split('/') {
                        path.push(part);
                    }
                }
                dirs_list.push(path);
            }
        }
    }

    #[cfg(not(windows))]
    {
        dirs_list.push(PathBuf::from("/opt/homebrew/bin"));
        dirs_list.push(PathBuf::from("/usr/local/bin"));
        if let Some(home) = dirs::home_dir() {
            dirs_list.push(home.join(".local").join("share").join("pnpm"));
            dirs_list.push(
                home.join(".local")
                    .join("share")
                    .join("fnm")
                    .join("aliases")
                    .join("default")
                    .join("bin"),
            );
            dirs_list.push(home.join(".nvm").join("current").join("bin"));
        }
    }

    // Deduplica preservando el orden de prioridad.
    let mut unique = Vec::with_capacity(dirs_list.len());
    for dir in dirs_list {
        if !unique.contains(&dir) {
            unique.push(dir);
        }
    }
    unique
}

fn find_executable(bin: &str, search_dirs: &[PathBuf]) -> Option<PathBuf> {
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

    for dir in search_dirs {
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

fn read_pipe_bounded<R: Read + Send + 'static>(pipe: Option<R>) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let Some(reader) = pipe else {
            return String::new();
        };
        let mut buf = Vec::new();
        let _ = reader.take(MAX_VERSION_OUTPUT_BYTES).read_to_end(&mut buf);
        String::from_utf8_lossy(&buf).into_owned()
    })
}

type VersionCacheKey = (PathBuf, Vec<String>, Option<SystemTime>);

fn version_cache() -> &'static Mutex<HashMap<VersionCacheKey, Option<String>>> {
    static CACHE: OnceLock<Mutex<HashMap<VersionCacheKey, Option<String>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn probe_version_cached(exe: &Path, args: &[String]) -> Option<String> {
    let mtime = fs::metadata(exe).and_then(|m| m.modified()).ok();
    let key = (exe.to_path_buf(), args.to_vec(), mtime);
    if mtime.is_some()
        && let Ok(guard) = version_cache().lock()
        && let Some(cached) = guard.get(&key)
    {
        return cached.clone();
    }
    let detected = probe_version(exe, args);
    if mtime.is_some()
        && let Ok(mut guard) = version_cache().lock()
    {
        guard.insert(key, detected.clone());
    }
    detected
}

fn probe_version(exe: &Path, args: &[String]) -> Option<String> {
    let ext = exe
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());

    let mut cmd = if cfg!(windows) && matches!(ext.as_deref(), Some("cmd" | "bat")) {
        let mut c = Command::new("cmd");
        c.arg("/C").arg(exe);
        for arg in args {
            c.arg(arg);
        }
        c
    } else if cfg!(windows) && matches!(ext.as_deref(), Some("ps1")) {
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
    // Drena stdout y stderr en hilos separados para evitar deadlocks si la salida supera el buffer del pipe.
    let stdout_handle = read_pipe_bounded(child.stdout.take());
    let stderr_handle = read_pipe_bounded(child.stderr.take());

    let deadline = Instant::now() + Duration::from_millis(2500);
    let timed_out = loop {
        match child.try_wait() {
            Ok(Some(_)) => break false,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    break true;
                }
                thread::sleep(Duration::from_millis(30));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                break true;
            }
        }
    };

    if timed_out {
        return None;
    }

    let stdout = stdout_handle.join().unwrap_or_default();
    let stderr = stderr_handle.join().unwrap_or_default();
    let text = if !stdout.trim().is_empty() {
        stdout
    } else {
        stderr
    };

    let first_line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    let clipped: String = first_line.chars().take(64).collect();
    Some(clipped)
}

/// Detecta todos los agentes del catálogo en paralelo usando `std::thread::scope`.
pub fn scan_catalog(catalog: &[AgentSpec]) -> Vec<AgentStatus> {
    if catalog.is_empty() {
        return Vec::new();
    }

    let search_dirs = extra_search_dirs();

    thread::scope(|scope| {
        let handles: Vec<_> = catalog
            .iter()
            .map(|spec| {
                let dirs_ref = &search_dirs;
                scope.spawn(move || {
                    let executable = spec
                        .binaries
                        .iter()
                        .find_map(|bin| find_executable(bin, dirs_ref));
                    let installed = executable.is_some();
                    let version = executable
                        .as_ref()
                        .and_then(|exe| probe_version_cached(exe, &spec.version_args));
                    AgentStatus {
                        id: spec.id.clone(),
                        installed,
                        executable,
                        version,
                    }
                })
            })
            .collect();

        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extra_search_dirs_are_unique() {
        let dirs = extra_search_dirs();
        let mut seen = std::collections::HashSet::new();
        for dir in &dirs {
            assert!(
                seen.insert(dir.clone()),
                "Directorio duplicado: {}",
                dir.display()
            );
        }
    }

    #[test]
    fn scan_catalog_handles_empty_input() {
        assert!(scan_catalog(&[]).is_empty());
    }
}
