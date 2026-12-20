use serde::{Deserialize, Serialize};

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

/// Formatea una cantidad de tokens de forma legible (p. ej. `128K`, `1M`).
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
        .unwrap_or(5)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentCategory {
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
#[derive(Debug, Clone, Copy)]
pub enum VersionSource {
    Npm(&'static str),
    PyPi(&'static str),
    GitHub(&'static str),
}

#[derive(Debug, Clone)]
pub struct AgentSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub category: AgentCategory,
    pub binaries: &'static [&'static str],
    pub version_args: &'static [&'static str],
    pub repo_url: &'static str,
    pub website_url: Option<&'static str>,
    pub version_source: VersionSource,
    pub install_win: &'static str,
    pub update_win: &'static str,
    pub install_unix: &'static str,
    pub update_unix: &'static str,
    pub launch_cmd: &'static str,
    pub default_context: u64,
    pub context_note: &'static str,
}

impl AgentSpec {
    pub fn github_slug(&self) -> Option<&'static str> {
        self.repo_url
            .strip_prefix("https://github.com/")
            .map(|s| s.trim_end_matches('/'))
    }
    pub fn install_cmd(&self) -> &'static str {
        if cfg!(windows) {
            self.install_win
        } else {
            self.install_unix
        }
    }

    pub fn update_cmd(&self) -> &'static str {
        if cfg!(windows) {
            self.update_win
        } else {
            self.update_unix
        }
    }
}

/// Catálogo integrado de agentes locales y CLI multiplataforma.
pub fn builtin_catalog() -> Vec<AgentSpec> {
    vec![
        AgentSpec {
            id: "pi",
            name: "Pi",
            description: "Agente de programación minimalista y extensible en terminal (antes pi-mono).",
            category: AgentCategory::CodingCli,
            binaries: &["pi"],
            version_args: &["--version"],
            repo_url: "https://github.com/earendil-works/pi",
            website_url: Some("https://pi.dev"),
            version_source: VersionSource::Npm("@earendil-works/pi-coding-agent"),
            install_win: "npm install -g --ignore-scripts @earendil-works/pi-coding-agent",
            update_win: "npm install -g --ignore-scripts @earendil-works/pi-coding-agent@latest",
            install_unix: "curl -fsSL https://pi.dev/install.sh | sh",
            update_unix: "npm install -g --ignore-scripts @earendil-works/pi-coding-agent@latest",
            launch_cmd: "pi",
            default_context: 131_072,
            context_note: "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        },
        AgentSpec {
            id: "hermes",
            name: "Hermes Agent",
            description: "Agente personal de Nous Research con memoria persistente, skills y tareas programadas.",
            category: AgentCategory::PersonalGateway,
            binaries: &["hermes"],
            version_args: &["--version"],
            repo_url: "https://github.com/NousResearch/hermes-agent",
            website_url: Some("https://hermes-agent.ai"),
            version_source: VersionSource::GitHub("NousResearch/hermes-agent"),
            install_win: "iex (irm https://hermesagent.com/install.ps1)",
            update_win: "iex (irm https://hermesagent.com/install.ps1)",
            install_unix: "curl -fsSL https://hermesagent.com/install.sh | bash",
            update_unix: "curl -fsSL https://hermesagent.com/install.sh | bash",
            launch_cmd: "hermes",
            default_context: 131_072,
            context_note: "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        },
        AgentSpec {
            id: "opencode",
            name: "OpenCode",
            description: "Agente de programación TUI multi-proveedor compatible con modelos locales y en la nube.",
            category: AgentCategory::CodingCli,
            binaries: &["opencode"],
            version_args: &["--version"],
            repo_url: "https://github.com/anomalyco/opencode",
            website_url: Some("https://opencode.ai"),
            version_source: VersionSource::Npm("@opencode/cli"),
            install_win: "npm install -g @opencode/cli",
            update_win: "npm install -g @opencode/cli@latest",
            install_unix: "curl -fsSL https://opencode.ai/v2/install | bash",
            update_unix: "curl -fsSL https://opencode.ai/v2/install | bash",
            launch_cmd: "opencode",
            default_context: 131_072,
            context_note: "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        },
        AgentSpec {
            id: "aider",
            name: "Aider",
            description: "Pair-programming en terminal con integración nativa de Git y soporte para Ollama.",
            category: AgentCategory::CodingCli,
            binaries: &["aider"],
            version_args: &["--version"],
            repo_url: "https://github.com/Aider-AI/aider",
            website_url: Some("https://aider.chat"),
            version_source: VersionSource::PyPi("aider-chat"),
            install_win: "powershell -ExecutionPolicy ByPass -c \"irm https://aider.chat/install.ps1 | iex\"",
            update_win: "uv tool upgrade aider-chat",
            install_unix: "curl -LsSf https://aider.chat/install.sh | sh",
            update_unix: "uv tool upgrade aider-chat",
            launch_cmd: "aider",
            default_context: 65_536,
            context_note: "Ideal con Ollama local: usa OLLAMA_CONTEXT_LENGTH y NUM_CTX.",
        },
        AgentSpec {
            id: "goose",
            name: "Goose",
            description: "Agente extensible open-source (AAIF / Block) con soporte MCP.",
            category: AgentCategory::CodingCli,
            binaries: &["goose"],
            version_args: &["--version"],
            repo_url: "https://github.com/aaif-goose/goose",
            website_url: Some("https://goose-docs.ai"),
            version_source: VersionSource::GitHub("aaif-goose/goose"),
            install_win: "if (Get-Command bash -ErrorAction SilentlyContinue) { bash -c 'curl -fsSL https://github.com/aaif-goose/goose/releases/download/stable/download_cli.sh | CONFIGURE=false bash' } else { Write-Host 'Instala Git Bash o descarga el binario desde GitHub Releases.'; Start-Process 'https://github.com/aaif-goose/goose/releases' }",
            update_win: "if (Get-Command bash -ErrorAction SilentlyContinue) { bash -c 'curl -fsSL https://github.com/aaif-goose/goose/releases/download/stable/download_cli.sh | CONFIGURE=false bash' } else { Start-Process 'https://github.com/aaif-goose/goose/releases' }",
            install_unix: "curl -fsSL https://github.com/aaif-goose/goose/releases/download/stable/download_cli.sh | CONFIGURE=false bash",
            update_unix: "curl -fsSL https://github.com/aaif-goose/goose/releases/download/stable/download_cli.sh | CONFIGURE=false bash",
            launch_cmd: "goose session",
            default_context: 131_072,
            context_note: "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        },
        AgentSpec {
            id: "crush",
            name: "Crush",
            description: "Agente de programación en terminal del ecosistema Charmbracelet.",
            category: AgentCategory::CodingCli,
            binaries: &["crush"],
            version_args: &["--version"],
            repo_url: "https://github.com/charmbracelet/crush",
            website_url: None,
            version_source: VersionSource::GitHub("charmbracelet/crush"),
            install_win: "go install github.com/charmbracelet/crush@latest",
            update_win: "go install github.com/charmbracelet/crush@latest",
            install_unix: "go install github.com/charmbracelet/crush@latest",
            update_unix: "go install github.com/charmbracelet/crush@latest",
            launch_cmd: "crush",
            default_context: 131_072,
            context_note: "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        },
        AgentSpec {
            id: "codex",
            name: "OpenAI Codex CLI",
            description: "Agente oficial de OpenAI para terminal con sandboxing del sistema operativo.",
            category: AgentCategory::CodingCli,
            binaries: &["codex"],
            version_args: &["--version"],
            repo_url: "https://github.com/openai/codex",
            website_url: None,
            version_source: VersionSource::Npm("@openai/codex"),
            install_win: "npm install -g @openai/codex",
            update_win: "npm install -g @openai/codex@latest",
            install_unix: "npm install -g @openai/codex",
            update_unix: "npm install -g @openai/codex@latest",
            launch_cmd: "codex",
            default_context: 200_000,
            context_note: "Exporta AGENT_HUB_CONTEXT_TOKENS (y OLLAMA_CONTEXT_LENGTH para proveedores locales).",
        },
        AgentSpec {
            id: "gemini",
            name: "Gemini CLI",
            description: "Agente oficial de Google en terminal con soporte de contexto largo.",
            category: AgentCategory::CodingCli,
            binaries: &["gemini"],
            version_args: &["--version"],
            repo_url: "https://github.com/google-gemini/gemini-cli",
            website_url: Some("https://geminicli.com"),
            version_source: VersionSource::Npm("@google/gemini-cli"),
            install_win: "npm install -g @google/gemini-cli",
            update_win: "npm install -g @google/gemini-cli@latest",
            install_unix: "npm install -g @google/gemini-cli",
            update_unix: "npm install -g @google/gemini-cli@latest",
            launch_cmd: "gemini",
            default_context: 1_048_576,
            context_note: "Exporta AGENT_HUB_CONTEXT_TOKENS (los modelos Gemini admiten hasta 1M de tokens).",
        },
        AgentSpec {
            id: "claude",
            name: "Claude Code",
            description: "Agente CLI oficial de Anthropic para edición, pruebas y flujos autónomos.",
            category: AgentCategory::CodingCli,
            binaries: &["claude"],
            version_args: &["--version"],
            repo_url: "https://github.com/anthropics/claude-code",
            website_url: None,
            version_source: VersionSource::Npm("@anthropic-ai/claude-code"),
            install_win: "npm install -g @anthropic-ai/claude-code",
            update_win: "npm install -g @anthropic-ai/claude-code@latest",
            install_unix: "npm install -g @anthropic-ai/claude-code",
            update_unix: "npm install -g @anthropic-ai/claude-code@latest",
            launch_cmd: "claude",
            default_context: 200_000,
            context_note: "Exporta AGENT_HUB_CONTEXT_TOKENS al iniciar la sesión.",
        },
        AgentSpec {
            id: "qwen",
            name: "Qwen Code",
            description: "CLI oficial de programación del ecosistema Qwen.",
            category: AgentCategory::CodingCli,
            binaries: &["qwen"],
            version_args: &["--version"],
            repo_url: "https://github.com/QwenLM/qwen-code",
            website_url: None,
            version_source: VersionSource::Npm("@qwen-code/qwen-code"),
            install_win: "irm https://qwen-code-assets.oss-cn-hangzhou.aliyuncs.com/installation/install-qwen-standalone.ps1 | iex",
            update_win: "irm https://qwen-code-assets.oss-cn-hangzhou.aliyuncs.com/installation/install-qwen-standalone.ps1 | iex",
            install_unix: "curl -fsSL https://qwen-code-assets.oss-cn-hangzhou.aliyuncs.com/installation/install-qwen-standalone.sh | bash",
            update_unix: "curl -fsSL https://qwen-code-assets.oss-cn-hangzhou.aliyuncs.com/installation/install-qwen-standalone.sh | bash",
            launch_cmd: "qwen",
            default_context: 131_072,
            context_note: "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        },
        AgentSpec {
            id: "vibe",
            name: "Mistral Vibe",
            description: "Agente de programación en terminal oficial de Mistral AI.",
            category: AgentCategory::CodingCli,
            binaries: &["vibe"],
            version_args: &["--version"],
            repo_url: "https://github.com/mistralai/mistral-vibe",
            website_url: None,
            version_source: VersionSource::PyPi("mistral-vibe"),
            install_win: "uv tool install mistral-vibe",
            update_win: "uv tool upgrade mistral-vibe",
            install_unix: "curl -LsSf https://mistral.ai/vibe/install.sh | bash",
            update_unix: "uv tool upgrade mistral-vibe",
            launch_cmd: "vibe",
            default_context: 131_072,
            context_note: "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        },
        AgentSpec {
            id: "kimi",
            name: "Kimi Code CLI",
            description: "Agente de programación en terminal de Moonshot AI.",
            category: AgentCategory::CodingCli,
            binaries: &["kimi"],
            version_args: &["--version"],
            repo_url: "https://github.com/MoonshotAI/kimi-code",
            website_url: None,
            version_source: VersionSource::GitHub("MoonshotAI/kimi-code"),
            install_win: "irm https://code.kimi.com/kimi-code/install.ps1 | iex",
            update_win: "irm https://code.kimi.com/kimi-code/install.ps1 | iex",
            install_unix: "curl -fsSL https://code.kimi.com/kimi-code/install.sh | bash",
            update_unix: "curl -fsSL https://code.kimi.com/kimi-code/install.sh | bash",
            launch_cmd: "kimi",
            default_context: 200_000,
            context_note: "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        },
        AgentSpec {
            id: "openclaw",
            name: "OpenClaw",
            description: "Gateway y asistente personal multicanal autoalojado (TypeScript/Node).",
            category: AgentCategory::PersonalGateway,
            binaries: &["openclaw"],
            version_args: &["--version"],
            repo_url: "https://github.com/openclaw/openclaw",
            website_url: Some("https://openclaw.ai"),
            version_source: VersionSource::Npm("openclaw"),
            install_win: "irm https://openclaw.ai/install.ps1 | iex",
            update_win: "npm install -g openclaw@latest",
            install_unix: "curl -fsSL https://openclaw.ai/install.sh | bash",
            update_unix: "curl -fsSL https://openclaw.ai/install.sh | bash",
            launch_cmd: "openclaw",
            default_context: 131_072,
            context_note: "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        },
        AgentSpec {
            id: "zeroclaw",
            name: "ZeroClaw",
            description: "Runtime autónomo ultraligero escrito en Rust con bajo consumo de memoria.",
            category: AgentCategory::PersonalGateway,
            binaries: &["zeroclaw"],
            version_args: &["--version"],
            repo_url: "https://github.com/zeroclaw-labs/zeroclaw",
            website_url: None,
            version_source: VersionSource::GitHub("zeroclaw-labs/zeroclaw"),
            install_win: "cargo install zeroclaw",
            update_win: "cargo install zeroclaw --force",
            install_unix: "curl -LsSf https://raw.githubusercontent.com/zeroclaw-labs/zeroclaw/master/install.sh | bash",
            update_unix: "curl -LsSf https://raw.githubusercontent.com/zeroclaw-labs/zeroclaw/master/install.sh | bash",
            launch_cmd: "zeroclaw",
            default_context: 65_536,
            context_note: "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        },
        AgentSpec {
            id: "nanoclaw",
            name: "NanoClaw",
            description: "Asistente personal minimalista aislado en contenedores Docker.",
            category: AgentCategory::PersonalGateway,
            binaries: &["nanoclaw"],
            version_args: &["--version"],
            repo_url: "https://github.com/nanocoai/nanoclaw",
            website_url: None,
            version_source: VersionSource::GitHub("nanocoai/nanoclaw"),
            install_win: "git clone https://github.com/nanocoai/nanoclaw.git; Start-Process 'https://github.com/nanocoai/nanoclaw#readme'",
            update_win: "if (Test-Path 'nanoclaw/.git') { git -C nanoclaw pull } else { Start-Process 'https://github.com/nanocoai/nanoclaw' }",
            install_unix: "git clone https://github.com/nanocoai/nanoclaw.git && cd nanoclaw && bash nanoclaw.sh",
            update_unix: "if [ -d nanoclaw/.git ]; then git -C nanoclaw pull; else echo 'Ejecuta en la carpeta padre de nanoclaw'; fi",
            launch_cmd: "nanoclaw",
            default_context: 65_536,
            context_note: "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        },
        AgentSpec {
            id: "nanobot",
            name: "nanobot",
            description: "Agente personal ligero de HKUDS con WebUI, TUI, MCP y canales de chat.",
            category: AgentCategory::PersonalGateway,
            binaries: &["nanobot"],
            version_args: &["--version"],
            repo_url: "https://github.com/HKUDS/nanobot",
            website_url: None,
            version_source: VersionSource::PyPi("nanobot-ai"),
            install_win: "irm https://raw.githubusercontent.com/HKUDS/nanobot/main/scripts/install.ps1 | iex",
            update_win: "uv tool upgrade nanobot-ai",
            install_unix: "curl -fsSL https://raw.githubusercontent.com/HKUDS/nanobot/main/scripts/install.sh | sh",
            update_unix: "uv tool upgrade nanobot-ai",
            launch_cmd: "nanobot",
            default_context: 65_536,
            context_note: "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        },
        AgentSpec {
            id: "interpreter",
            name: "Open Interpreter",
            description: "Ejecuta código Python, JS y comandos de shell en local mediante lenguaje natural.",
            category: AgentCategory::Autonomous,
            binaries: &["interpreter"],
            version_args: &["--version"],
            repo_url: "https://github.com/openinterpreter/openinterpreter",
            website_url: None,
            version_source: VersionSource::PyPi("open-interpreter"),
            install_win: "uv tool install open-interpreter",
            update_win: "uv tool upgrade open-interpreter",
            install_unix: "uv tool install open-interpreter",
            update_unix: "uv tool upgrade open-interpreter",
            launch_cmd: "interpreter",
            default_context: 32_768,
            context_note: "Exporta OLLAMA_CONTEXT_LENGTH, NUM_CTX y AGENT_HUB_CONTEXT_TOKENS al lanzar.",
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_tokens_human_readable() {
        assert_eq!(format_tokens(4_096), "4K");
        assert_eq!(format_tokens(32_768), "32K");
        assert_eq!(format_tokens(131_072), "128K");
        assert_eq!(format_tokens(200_000), "200K");
        assert_eq!(format_tokens(1_048_576), "1M");
    }

    #[test]
    fn nearest_preset_picks_expected_index() {
        assert_eq!(CONTEXT_PRESETS[nearest_preset_index(4_000)], 4_096);
        assert_eq!(CONTEXT_PRESETS[nearest_preset_index(128_000)], 131_072);
        assert_eq!(CONTEXT_PRESETS[nearest_preset_index(900_000)], 1_048_576);
    }

    #[test]
    fn catalog_ids_are_unique() {
        let catalog = builtin_catalog();
        let mut ids = std::collections::HashSet::new();
        for agent in &catalog {
            assert!(ids.insert(agent.id), "ID duplicado: {}", agent.id);
            assert!(!agent.binaries.is_empty());
            assert!(agent.repo_url.starts_with("https://"));
        }
    }
}
