use crate::i18n::{Language, Strings};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Shell preferido para **Lanzar** agentes en Windows.
/// (Instalar/Actualizar siempre usan PowerShell porque los instaladores oficiales son `.ps1`.)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LaunchShell {
    #[default]
    PowerShell,
    Cmd,
}

#[cfg(windows)]
impl LaunchShell {
    pub fn label(self) -> &'static str {
        match self {
            Self::PowerShell => "pwsh",
            Self::Cmd => "cmd",
        }
    }
}

/// Tema visual de la interfaz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Light,
    Dark,
}

/// Modo de columnas para la lista de agentes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutMode {
    #[default]
    Auto,
    OneColumn,
    TwoColumns,
}

/// Ordenación de las tarjetas de agentes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortMode {
    #[default]
    Catalog,
    InstalledFirst,
    OutdatedFirst,
    NameAsc,
}

/// Filtro de estado persistido.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatusFilter {
    #[default]
    All,
    Installed,
    Outdated,
    Missing,
}

/// Filtro de categoría persistido.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CategoryFilter {
    #[default]
    All,
    CodingCli,
    PersonalGateway,
    Autonomous,
}

/// Preferencias guardadas por cada agente.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AgentSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_tokens: Option<u64>,
    #[serde(default)]
    pub extra_args: String,
}

fn default_global_context() -> u64 {
    crate::catalog::DEFAULT_CONTEXT_TOKENS
}

fn default_true() -> bool {
    true
}

/// Configuración persistente de la aplicación.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub working_dir: String,
    #[serde(default)]
    pub launch_shell: LaunchShell,
    #[serde(default = "default_global_context")]
    pub global_context_tokens: u64,
    #[serde(default = "default_true")]
    pub sync_context: bool,
    #[serde(default)]
    pub mcp_include_npm: bool,
    #[serde(default = "default_true")]
    pub auto_check_self_update: bool,
    #[serde(default)]
    pub language: Option<Language>,
    #[serde(default)]
    pub theme: Theme,
    #[serde(default)]
    pub layout_mode: LayoutMode,
    #[serde(default)]
    pub sort_mode: SortMode,
    #[serde(default)]
    pub last_status_filter: StatusFilter,
    #[serde(default)]
    pub last_category_filter: CategoryFilter,
    #[serde(default)]
    pub window_size: Option<[f32; 2]>,
    #[serde(default)]
    pub agents: HashMap<String, AgentSettings>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            working_dir: String::new(),
            launch_shell: LaunchShell::PowerShell,
            global_context_tokens: default_global_context(),
            sync_context: true,
            mcp_include_npm: false,
            auto_check_self_update: true,
            language: None,
            theme: Theme::Light,
            layout_mode: LayoutMode::Auto,
            sort_mode: SortMode::Catalog,
            last_status_filter: StatusFilter::All,
            last_category_filter: CategoryFilter::All,
            window_size: None,
            agents: HashMap::new(),
        }
    }
}

impl AppConfig {
    pub fn config_dir() -> Option<PathBuf> {
        dirs::config_dir().map(|dir| dir.join("agent-hub"))
    }

    pub fn config_path() -> Option<PathBuf> {
        Self::config_dir().map(|dir| dir.join("settings.json"))
    }

    pub fn custom_agents_path() -> Option<PathBuf> {
        Self::config_dir().map(|dir| dir.join("agents.json"))
    }

    /// Escritura atómica en el mismo directorio (`tmp` + `sync_all` + `rename`).
    pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
        let parent = path
            .parent()
            .ok_or_else(|| format!("Invalid parent directory for {}", path.display()))?;
        fs::create_dir_all(parent).map_err(|err| format!("{}: {err}", parent.display()))?;

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("config");
        let tmp_path = parent.join(format!(".{file_name}.tmp-{}-{nanos}", std::process::id()));

        let write_result = (|| -> std::io::Result<()> {
            let mut file = File::create(&tmp_path)?;
            file.write_all(bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp_path, path)?;
            Ok(())
        })();

        if let Err(err) = write_result {
            let _ = fs::remove_file(&tmp_path);
            return Err(format!("{}: {err}", path.display()));
        }
        Ok(())
    }

    pub fn load() -> (Self, Option<String>) {
        let Some(path) = Self::config_path() else {
            return (Self::with_default_dir(), None);
        };
        let Ok(raw) = fs::read_to_string(&path) else {
            return (Self::with_default_dir(), None);
        };
        match serde_json::from_str::<Self>(&raw) {
            Ok(mut cfg) => {
                if cfg.working_dir.trim().is_empty() {
                    cfg.working_dir = default_working_dir();
                }
                (cfg, None)
            }
            Err(err) => {
                // Respalda el archivo corrupto antes de usar valores por defecto.
                let backup = path.with_extension("json.corrupt.bak");
                let _ = fs::copy(&path, &backup);
                let lang = Language::detect_system();
                let s = Strings::new(lang);
                let msg = s.config_corrupt_warning(&path.display().to_string(), &err.to_string());
                (Self::with_default_dir(), Some(msg))
            }
        }
    }

    pub fn save(&self, lang: Language) -> Result<(), String> {
        let s = Strings::new(lang);
        let path = Self::config_path().ok_or_else(|| s.err_no_config_dir().to_string())?;
        let data = serde_json::to_string_pretty(self)
            .map_err(|err| s.err_serialize_config(&err.to_string()))?;
        Self::write_atomic(&path, data.as_bytes()).map_err(|err| s.err_save_config(&err))
    }

    pub fn extra_args_for(&self, agent_id: &str) -> &str {
        self.agents
            .get(agent_id)
            .map(|s| s.extra_args.as_str())
            .unwrap_or("")
    }

    pub fn set_extra_args(&mut self, agent_id: &str, args: String) {
        self.agents
            .entry(agent_id.to_string())
            .and_modify(|s| s.extra_args = args.clone())
            .or_insert_with(|| AgentSettings {
                context_tokens: None,
                extra_args: args,
            });
    }

    fn with_default_dir() -> Self {
        Self {
            working_dir: default_working_dir(),
            ..Self::default()
        }
    }
}

fn default_working_dir() -> String {
    std::env::current_dir()
        .or_else(|_| dirs::home_dir().ok_or_else(|| std::io::Error::other("no home")))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_atomic_creates_and_replaces_file() {
        let dir =
            std::env::temp_dir().join(format!("agent-hub-atomic-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("settings.json");

        AppConfig::write_atomic(&path, b"{\"a\":1}").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"a\":1}");

        AppConfig::write_atomic(&path, b"{\"a\":2}").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"a\":2}");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn loads_legacy_settings_json_with_defaults() {
        let legacy = r#"{
            "working_dir": "C:\\tmp",
            "launch_shell": "Cmd",
            "global_context_tokens": 131072,
            "agents": {
                "claude": { "context_tokens": 65536, "extra_args": "--verbose" }
            }
        }"#;
        let cfg: AppConfig = serde_json::from_str(legacy).unwrap();
        assert_eq!(cfg.launch_shell, LaunchShell::Cmd);
        assert_eq!(cfg.global_context_tokens, 131072);
        assert!(cfg.sync_context);
        assert!(cfg.auto_check_self_update);
        assert_eq!(cfg.extra_args_for("claude"), "--verbose");
    }
}
