use crate::config::AppConfig;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Pasos discretos del slider de ventana de contexto (en tokens).
pub const CONTEXT_PRESETS: &[u64] = &[
    4_096,
    8_192,
    16_384,
    32_768,
    65_536,
    131_072,
    200_000,
    262_144,
    524_288,
    1_048_576,
];

/// Contexto inicial por defecto para todos los agentes (64K).
pub const DEFAULT_CONTEXT_TOKENS: u64 = 65_536;

/// Formatea una cantidad de tokens de forma legible (p. ej. `64K`, `128K`, `1M`).
pub fn format_tokens(tokens: u64) -> String {
    if tokens >= 1_048_576 {
        let millions = tokens as f64 / 1_048_576.0;
        if (millions - millions.round()).abs() < 0.01 {
            format!("{}M", millions.round() as u64)
        } else {
            format!("{millions:.1}M")
        }
    } else if tokens % 1024 == 0 {
        format!("{}K", tokens / 1024)
    } else if tokens >= 1000 {
        format!("{}K", tokens / 1000)
    } else {
        tokens.to_string()
    }
}

/// Encuentra el índice de preset más cercano al valor de tokens indicado.
pub fn nearest_preset_index(tokens: u64) -> usize {
    CONTEXT_PRESETS
        .iter()
        .enumerate()
        .min_by_key(|(_, value)| value.abs_diff(tokens))
        .map(|(idx, _)| idx)
        .unwrap_or(4)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AgentCategory {
    #[default]
    CodingCli,
    PersonalGateway,
    Autonomous,
}

impl AgentCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::CodingCli => "Coding CLI",
            Self::PersonalGateway => "Personal / Gateway",
            Self::Autonomous => "Autónomo",
        }
    }
}

/// Fuente remota para comprobar si un agente instalado tiene una nueva versión.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "package")]
pub enum VersionSource {
    Npm(String),
    PyPi(String),
    GitHub(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentSpec {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub category: AgentCategory,
    pub binaries: Vec<String>,
    #[serde(default = "default_version_args")]
    pub version_args: Vec<String>,
    pub repo_url: String,
    #[serde(default)]
    pub website_url: Option<String>,
    #[serde(default)]
    pub version_source: Option<VersionSource>,
    #[serde(default)]
    pub install_win: String,
    #[serde(default)]
    pub update_win: String,
    #[serde(default)]
    pub install_unix: String,
    #[serde(default)]
    pub update_unix: String,
    pub launch_cmd: String,
    #[serde(default = "default_context_tokens")]
    pub default_context: u64,
    #[serde(default = "default_context_note")]
    pub context_note: String,
}

fn default_version_args() -> Vec<String> {
    vec!["--version".to_string()]
}

fn default_context_tokens() -> u64 {
    DEFAULT_CONTEXT_TOKENS
}

fn default_context_note() -> String {
    "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.".to_string()
}

impl AgentSpec {
    pub fn github_slug(&self) -> Option<&str> {
        self.repo_url
            .strip_prefix("https://github.com/")
            .map(|s| s.trim_end_matches('/'))
    }

    pub fn install_cmd(&self) -> &str {
        if cfg!(windows) {
            &self.install_win
        } else {
            &self.install_unix
        }
    }

    pub fn update_cmd(&self) -> &str {
        if cfg!(windows) {
            &self.update_win
        } else {
            &self.update_unix
        }
    }
}

/// Carga el catálogo integrado y añade/sobrescribe entradas definidas en `agents.json`
/// dentro de la carpeta de configuración del usuario.
pub fn load_catalog() -> (Vec<AgentSpec>, Option<String>) {
    let mut catalog = builtin_catalog();
    let Some(path) = AppConfig::custom_agents_path() else {
        return (catalog, None);
    };
    let warning = merge_custom_catalog(&mut catalog, &path);
    (catalog, warning)
}

fn merge_custom_catalog(catalog: &mut Vec<AgentSpec>, path: &Path) -> Option<String> {
    if !path.is_file() {
        return None;
    }
    let raw = match fs::read_to_string(path) {
        Ok(r) => r,
        Err(err) => return Some(format!("No se pudo leer {}: {err}", path.display())),
    };
    let custom: Vec<AgentSpec> = match serde_json::from_str(&raw) {
        Ok(entries) => entries,
        Err(err) => return Some(format!("Error en {}: {err}", path.display())),
    };
    for entry in custom {
        if entry.id.trim().is_empty() || entry.binaries.is_empty() {
            continue;
        }
        if let Some(existing) = catalog.iter_mut().find(|a| a.id == entry.id) {
            *existing = entry;
        } else {
            catalog.push(entry);
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn spec(
    id: &str,
    name: &str,
    description: &str,
    category: AgentCategory,
    binary: &str,
    repo_url: &str,
    website_url: Option<&str>,
    version_source: VersionSource,
    install_win: &str,
    update_win: &str,
    install_unix: &str,
    update_unix: &str,
    launch_cmd: &str,
    context_note: &str,
) -> AgentSpec {
    AgentSpec {
        id: id.to_string(),
        name: name.to_string(),
        description: description.to_string(),
        category,
        binaries: vec![binary.to_string()],
        version_args: default_version_args(),
        repo_url: repo_url.to_string(),
        website_url: website_url.map(ToString::to_string),
        version_source: Some(version_source),
        install_win: install_win.to_string(),
        update_win: update_win.to_string(),
        install_unix: install_unix.to_string(),
        update_unix: update_unix.to_string(),
        launch_cmd: launch_cmd.to_string(),
        default_context: DEFAULT_CONTEXT_TOKENS,
        context_note: context_note.to_string(),
    }
}

/// Catálogo integrado de agentes locales y CLI multiplataforma.
pub fn builtin_catalog() -> Vec<AgentSpec> {
    vec![
        spec(
            "pi",
            "Pi",
            "Agente de programación minimalista y extensible en terminal (antes pi-mono).",
            AgentCategory::CodingCli,
            "pi",
            "https://github.com/earendil-works/pi",
            Some("https://pi.dev"),
            VersionSource::Npm("@earendil-works/pi-coding-agent".into()),
            "npm install -g --ignore-scripts @earendil-works/pi-coding-agent",
            "npm install -g --ignore-scripts @earendil-works/pi-coding-agent@latest",
            "curl -fsSL https://pi.dev/install.sh | sh",
            "npm install -g --ignore-scripts @earendil-works/pi-coding-agent@latest",
            "pi",
            "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        ),
        spec(
            "hermes",
            "Hermes Agent",
            "Agente personal de Nous Research con memoria persistente, skills y tareas programadas.",
            AgentCategory::PersonalGateway,
            "hermes",
            "https://github.com/NousResearch/hermes-agent",
            Some("https://hermes-agent.ai"),
            VersionSource::GitHub("NousResearch/hermes-agent".into()),
            "iex (irm https://hermesagent.com/install.ps1)",
            "iex (irm https://hermesagent.com/install.ps1)",
            "curl -fsSL https://hermesagent.com/install.sh | bash",
            "curl -fsSL https://hermesagent.com/install.sh | bash",
            "hermes",
            "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        ),
        spec(
            "opencode",
            "OpenCode",
            "Agente de programación TUI multi-proveedor compatible con modelos locales y en la nube.",
            AgentCategory::CodingCli,
            "opencode",
            "https://github.com/anomalyco/opencode",
            Some("https://opencode.ai"),
            VersionSource::Npm("@opencode/cli".into()),
            "npm install -g @opencode/cli",
            "npm install -g @opencode/cli@latest",
            "curl -fsSL https://opencode.ai/v2/install | bash",
            "curl -fsSL https://opencode.ai/v2/install | bash",
            "opencode",
            "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        ),
        spec(
            "aider",
            "Aider",
            "Pair-programming en terminal con integración nativa de Git y soporte para Ollama.",
            AgentCategory::CodingCli,
            "aider",
            "https://github.com/Aider-AI/aider",
            Some("https://aider.chat"),
            VersionSource::PyPi("aider-chat".into()),
            "powershell -ExecutionPolicy ByPass -c \"irm https://aider.chat/install.ps1 | iex\"",
            "uv tool upgrade aider-chat",
            "curl -LsSf https://aider.chat/install.sh | sh",
            "uv tool upgrade aider-chat",
            "aider",
            "Ideal con Ollama local: usa OLLAMA_CONTEXT_LENGTH y NUM_CTX.",
        ),
        spec(
            "goose",
            "Goose",
            "Agente extensible open-source (AAIF / Block) con soporte MCP.",
            AgentCategory::CodingCli,
            "goose",
            "https://github.com/aaif-goose/goose",
            Some("https://goose-docs.ai"),
            VersionSource::GitHub("aaif-goose/goose".into()),
            "if (Get-Command bash -ErrorAction SilentlyContinue) { bash -c 'curl -fsSL https://github.com/aaif-goose/goose/releases/download/stable/download_cli.sh | CONFIGURE=false bash' } else { Write-Host 'Instala Git Bash o descarga el binario desde GitHub Releases.'; Start-Process 'https://github.com/aaif-goose/goose/releases' }",
            "if (Get-Command bash -ErrorAction SilentlyContinue) { bash -c 'curl -fsSL https://github.com/aaif-goose/goose/releases/download/stable/download_cli.sh | CONFIGURE=false bash' } else { Start-Process 'https://github.com/aaif-goose/goose/releases' }",
            "curl -fsSL https://github.com/aaif-goose/goose/releases/download/stable/download_cli.sh | CONFIGURE=false bash",
            "curl -fsSL https://github.com/aaif-goose/goose/releases/download/stable/download_cli.sh | CONFIGURE=false bash",
            "goose session",
            "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        ),
        spec(
            "crush",
            "Crush",
            "Agente de programación en terminal del ecosistema Charmbracelet.",
            AgentCategory::CodingCli,
            "crush",
            "https://github.com/charmbracelet/crush",
            None,
            VersionSource::GitHub("charmbracelet/crush".into()),
            "go install github.com/charmbracelet/crush@latest",
            "go install github.com/charmbracelet/crush@latest",
            "go install github.com/charmbracelet/crush@latest",
            "go install github.com/charmbracelet/crush@latest",
            "crush",
            "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        ),
        spec(
            "codex",
            "OpenAI Codex CLI",
            "Agente oficial de OpenAI para terminal con sandboxing del sistema operativo.",
            AgentCategory::CodingCli,
            "codex",
            "https://github.com/openai/codex",
            None,
            VersionSource::Npm("@openai/codex".into()),
            "npm install -g @openai/codex",
            "npm install -g @openai/codex@latest",
            "npm install -g @openai/codex",
            "npm install -g @openai/codex@latest",
            "codex",
            "Exporta AGENT_HUB_CONTEXT_TOKENS (y OLLAMA_CONTEXT_LENGTH para proveedores locales).",
        ),
        spec(
            "gemini",
            "Gemini CLI",
            "Agente oficial de Google en terminal con soporte de contexto largo.",
            AgentCategory::CodingCli,
            "gemini",
            "https://github.com/google-gemini/gemini-cli",
            Some("https://geminicli.com"),
            VersionSource::Npm("@google/gemini-cli".into()),
            "npm install -g @google/gemini-cli",
            "npm install -g @google/gemini-cli@latest",
            "npm install -g @google/gemini-cli",
            "npm install -g @google/gemini-cli@latest",
            "gemini",
            "Exporta AGENT_HUB_CONTEXT_TOKENS (los modelos Gemini admiten hasta 1M de tokens).",
        ),
        spec(
            "claude",
            "Claude Code",
            "Agente CLI oficial de Anthropic para edición, pruebas y flujos autónomos.",
            AgentCategory::CodingCli,
            "claude",
            "https://github.com/anthropics/claude-code",
            None,
            VersionSource::Npm("@anthropic-ai/claude-code".into()),
            "npm install -g @anthropic-ai/claude-code",
            "npm install -g @anthropic-ai/claude-code@latest",
            "npm install -g @anthropic-ai/claude-code",
            "npm install -g @anthropic-ai/claude-code@latest",
            "claude",
            "Exporta AGENT_HUB_CONTEXT_TOKENS al iniciar la sesión.",
        ),
        spec(
            "qwen",
            "Qwen Code",
            "CLI oficial de programación del ecosistema Qwen.",
            AgentCategory::CodingCli,
            "qwen",
            "https://github.com/QwenLM/qwen-code",
            None,
            VersionSource::Npm("@qwen-code/qwen-code".into()),
            "irm https://qwen-code-assets.oss-cn-hangzhou.aliyuncs.com/installation/install-qwen-standalone.ps1 | iex",
            "irm https://qwen-code-assets.oss-cn-hangzhou.aliyuncs.com/installation/install-qwen-standalone.ps1 | iex",
            "curl -fsSL https://qwen-code-assets.oss-cn-hangzhou.aliyuncs.com/installation/install-qwen-standalone.sh | bash",
            "curl -fsSL https://qwen-code-assets.oss-cn-hangzhou.aliyuncs.com/installation/install-qwen-standalone.sh | bash",
            "qwen",
            "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        ),
        spec(
            "vibe",
            "Mistral Vibe",
            "Agente de programación en terminal oficial de Mistral AI.",
            AgentCategory::CodingCli,
            "vibe",
            "https://github.com/mistralai/mistral-vibe",
            None,
            VersionSource::PyPi("mistral-vibe".into()),
            "uv tool install mistral-vibe",
            "uv tool upgrade mistral-vibe",
            "curl -LsSf https://mistral.ai/vibe/install.sh | bash",
            "uv tool upgrade mistral-vibe",
            "vibe",
            "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        ),
        spec(
            "kimi",
            "Kimi Code CLI",
            "Agente de programación en terminal de Moonshot AI.",
            AgentCategory::CodingCli,
            "kimi",
            "https://github.com/MoonshotAI/kimi-code",
            None,
            VersionSource::GitHub("MoonshotAI/kimi-code".into()),
            "irm https://code.kimi.com/kimi-code/install.ps1 | iex",
            "irm https://code.kimi.com/kimi-code/install.ps1 | iex",
            "curl -fsSL https://code.kimi.com/kimi-code/install.sh | bash",
            "curl -fsSL https://code.kimi.com/kimi-code/install.sh | bash",
            "kimi",
            "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        ),
        spec(
            "openclaw",
            "OpenClaw",
            "Gateway y asistente personal multicanal autoalojado (TypeScript/Node).",
            AgentCategory::PersonalGateway,
            "openclaw",
            "https://github.com/openclaw/openclaw",
            Some("https://openclaw.ai"),
            VersionSource::Npm("openclaw".into()),
            "irm https://openclaw.ai/install.ps1 | iex",
            "npm install -g openclaw@latest",
            "curl -fsSL https://openclaw.ai/install.sh | bash",
            "curl -fsSL https://openclaw.ai/install.sh | bash",
            "openclaw",
            "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        ),
        spec(
            "zeroclaw",
            "ZeroClaw",
            "Runtime autónomo ultraligero escrito en Rust con bajo consumo de memoria.",
            AgentCategory::PersonalGateway,
            "zeroclaw",
            "https://github.com/zeroclaw-labs/zeroclaw",
            None,
            VersionSource::GitHub("zeroclaw-labs/zeroclaw".into()),
            "cargo install zeroclaw",
            "cargo install zeroclaw --force",
            "curl -LsSf https://raw.githubusercontent.com/zeroclaw-labs/zeroclaw/master/install.sh | bash",
            "curl -LsSf https://raw.githubusercontent.com/zeroclaw-labs/zeroclaw/master/install.sh | bash",
            "zeroclaw",
            "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        ),
        spec(
            "nanoclaw",
            "NanoClaw",
            "Asistente personal minimalista aislado en contenedores Docker.",
            AgentCategory::PersonalGateway,
            "nanoclaw",
            "https://github.com/nanocoai/nanoclaw",
            None,
            VersionSource::GitHub("nanocoai/nanoclaw".into()),
            "git clone https://github.com/nanocoai/nanoclaw.git; Start-Process 'https://github.com/nanocoai/nanoclaw#readme'",
            "if (Test-Path 'nanoclaw/.git') { git -C nanoclaw pull } else { Start-Process 'https://github.com/nanocoai/nanoclaw' }",
            "git clone https://github.com/nanocoai/nanoclaw.git && cd nanoclaw && bash nanoclaw.sh",
            "if [ -d nanoclaw/.git ]; then git -C nanoclaw pull; else echo 'Ejecuta en la carpeta padre de nanoclaw'; fi",
            "nanoclaw",
            "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        ),
        spec(
            "nanobot",
            "nanobot",
            "Agente personal ligero de HKUDS con WebUI, TUI, MCP y canales de chat.",
            AgentCategory::PersonalGateway,
            "nanobot",
            "https://github.com/HKUDS/nanobot",
            None,
            VersionSource::PyPi("nanobot-ai".into()),
            "irm https://raw.githubusercontent.com/HKUDS/nanobot/main/scripts/install.ps1 | iex",
            "uv tool upgrade nanobot-ai",
            "curl -fsSL https://raw.githubusercontent.com/HKUDS/nanobot/main/scripts/install.sh | sh",
            "uv tool upgrade nanobot-ai",
            "nanobot",
            "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        ),
        spec(
            "interpreter",
            "Open Interpreter",
            "Ejecuta código Python, JS y comandos de shell en local mediante lenguaje natural.",
            AgentCategory::Autonomous,
            "interpreter",
            "https://github.com/openinterpreter/openinterpreter",
            None,
            VersionSource::PyPi("open-interpreter".into()),
            "uv tool install open-interpreter",
            "uv tool upgrade open-interpreter",
            "uv tool install open-interpreter",
            "uv tool upgrade open-interpreter",
            "interpreter",
            "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_tokens_human_readable() {
        assert_eq!(format_tokens(4_096), "4K");
        assert_eq!(format_tokens(65_536), "64K");
        assert_eq!(format_tokens(131_072), "128K");
        assert_eq!(format_tokens(200_000), "200K");
        assert_eq!(format_tokens(1_048_576), "1M");
    }

    #[test]
    fn nearest_preset_picks_expected_index() {
        assert_eq!(CONTEXT_PRESETS[nearest_preset_index(4_000)], 4_096);
        assert_eq!(CONTEXT_PRESETS[nearest_preset_index(64_000)], 65_536);
        assert_eq!(CONTEXT_PRESETS[nearest_preset_index(900_000)], 1_048_576);
    }

    #[test]
    fn catalog_ids_are_unique_and_default_64k() {
        let catalog = builtin_catalog();
        let mut ids = std::collections::HashSet::new();
        for agent in &catalog {
            assert!(ids.insert(agent.id.clone()), "ID duplicado: {}", agent.id);
            assert!(!agent.binaries.is_empty());
            assert!(agent.repo_url.starts_with("https://"));
            assert_eq!(agent.default_context, DEFAULT_CONTEXT_TOKENS);
        }
    }

    #[test]
    fn merges_custom_catalog_json() {
        let mut catalog = builtin_catalog();
        let tmp = std::env::temp_dir().join("agent-hub-test-custom.json");
        let json = r#"[
            {
                "id": "my-agent",
                "name": "My Agent",
                "binaries": ["my-agent"],
                "repo_url": "https://github.com/example/my-agent",
                "launch_cmd": "my-agent"
            }
        ]"#;
        fs::write(&tmp, json).unwrap();
        let warn = merge_custom_catalog(&mut catalog, &tmp);
        let _ = fs::remove_file(&tmp);
        assert!(warn.is_none());
        assert!(catalog.iter().any(|a| a.id == "my-agent"));
    }
}
