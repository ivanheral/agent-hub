use crate::i18n::Language;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

/// Shell preferido para **Lanzar** agentes en Windows.
/// (Instalar/Actualizar siempre usan PowerShell porque los instaladores oficiales son `.ps1`.)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LaunchShell {
    #[default]
    PowerShell,
    Cmd,
}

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

/// Preferencias guardadas por cada agente.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentSettings {
    pub context_tokens: u64,
    #[serde(default)]
    pub extra_args: String,
}

fn default_global_context() -> u64 {
    crate::catalog::DEFAULT_CONTEXT_TOKENS
}

/// Configuración persistente de la aplicación.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub working_dir: String,
    #[serde(default)]
    pub launch_shell: LaunchShell,
    #[serde(default = "default_global_context")]
    pub global_context_tokens: u64,
    #[serde(default)]
    pub language: Option<Language>,
    #[serde(default)]
    pub theme: Theme,
    #[serde(default)]
    pub agents: HashMap<String, AgentSettings>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            working_dir: String::new(),
            launch_shell: LaunchShell::PowerShell,
            global_context_tokens: default_global_context(),
            language: None,
            theme: Theme::Light,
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

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::with_default_dir();
        };
        let Ok(raw) = fs::read_to_string(&path) else {
            return Self::with_default_dir();
        };
        let mut cfg: Self = serde_json::from_str(&raw).unwrap_or_else(|_| Self::with_default_dir());
        if cfg.working_dir.trim().is_empty() {
            cfg.working_dir = default_working_dir();
        }
        cfg
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path()
            .ok_or_else(|| "No se pudo determinar la carpeta de configuración.".to_string())?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("No se pudo crear {}: {err}", parent.display()))?;
        }
        let data = serde_json::to_string_pretty(self)
            .map_err(|err| format!("No se pudo serializar la configuración: {err}"))?;
        fs::write(&path, data)
            .map_err(|err| format!("No se pudo guardar {}: {err}", path.display()))?;
        Ok(())
    }

    pub fn extra_args_for(&self, agent_id: &str) -> &str {
        self.agents
            .get(agent_id)
            .map(|s| s.extra_args.as_str())
            .unwrap_or("")
    }

    pub fn set_extra_args(&mut self, agent_id: &str, args: String) {
        let ctx = self.global_context_tokens;
        self.agents
            .entry(agent_id.to_string())
            .and_modify(|s| s.extra_args = args.clone())
            .or_insert_with(|| AgentSettings {
                context_tokens: ctx,
                extra_args: args,
            });
    }

    fn with_default_dir() -> Self {
        Self {
            working_dir: default_working_dir(),
            launch_shell: LaunchShell::PowerShell,
            global_context_tokens: default_global_context(),
            language: None,
            theme: Theme::Light,
            agents: HashMap::new(),
        }
    }
}

fn default_working_dir() -> String {
    std::env::current_dir()
        .or_else(|_| dirs::home_dir().ok_or_else(|| std::io::Error::other("no home")))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}
