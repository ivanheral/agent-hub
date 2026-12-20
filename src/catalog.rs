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
    pub uninstall_win: String,
    #[serde(default)]
    pub install_unix: String,
    #[serde(default)]
    pub update_unix: String,
    #[serde(default)]
    pub uninstall_unix: String,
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

    pub fn uninstall_cmd(&self) -> &str {
        if cfg!(windows) {
            &self.uninstall_win
        } else {
            &self.uninstall_unix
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
    uninstall_win: &str,
    install_unix: &str,
    update_unix: &str,
    uninstall_unix: &str,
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
        uninstall_win: uninstall_win.to_string(),
        install_unix: install_unix.to_string(),
        update_unix: update_unix.to_string(),
        uninstall_unix: uninstall_unix.to_string(),
        launch_cmd: launch_cmd.to_string(),
        default_context: DEFAULT_CONTEXT_TOKENS,
        context_note: context_note.to_string(),
    }
}

/// Catálogo integrado de agentes locales y CLI multiplataforma.
/// Todos los comandos han sido auditados para instalación, actualización y desinstalación limpias.
pub fn builtin_catalog() -> Vec<AgentSpec> {
    const GOOSE_WIN_INSTALL: &str = "$dest = Join-Path $env:LOCALAPPDATA 'agent-hub\\bin'; New-Item -ItemType Directory -Force -Path $dest | Out-Null; $zip = Join-Path $env:TEMP 'goose-win.zip'; Invoke-WebRequest -Uri 'https://github.com/aaif-goose/goose/releases/download/stable/goose-x86_64-pc-windows-msvc.zip' -OutFile $zip -UseBasicParsing; & C:\\Windows\\System32\\tar.exe -xf $zip -C $dest --strip-components=1; Remove-Item -Force $zip -ErrorAction SilentlyContinue; $up = [Environment]::GetEnvironmentVariable('Path', 'User'); if ($up -notlike \"*$dest*\") { [Environment]::SetEnvironmentVariable('Path', \"$up;$dest\", 'User') }; Write-Host \"Goose instalado en $dest\" -ForegroundColor Green";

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
            "npm install -g --ignore-scripts @earendil-works/pi-coding-agent@latest",
            "npm install -g --ignore-scripts @earendil-works/pi-coding-agent@latest",
            "npm uninstall -g @earendil-works/pi-coding-agent",
            "curl -fsSL https://pi.dev/install.sh | sh",
            "npm install -g --ignore-scripts @earendil-works/pi-coding-agent@latest",
            "npm uninstall -g @earendil-works/pi-coding-agent",
            "pi",
            "Sincroniza ~/.pi/agent/models.json (contextWindow) al lanzar.",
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
            "if (Get-Command hermes -ErrorAction SilentlyContinue) { hermes uninstall } elseif (Test-Path \"$env:LOCALAPPDATA\\hermes\") { Remove-Item -Recurse -Force \"$env:LOCALAPPDATA\\hermes\" } else { Write-Host 'Hermes no encontrado.' }",
            "curl -fsSL https://hermesagent.com/install.sh | bash",
            "curl -fsSL https://hermesagent.com/install.sh | bash",
            "if command -v hermes >/dev/null 2>&1; then hermes uninstall || rm -rf \"$HOME/.hermes\"; else rm -rf \"$HOME/.hermes/bin\" \"$HOME/.local/bin/hermes\"; fi",
            "hermes",
            "Sincroniza ~/.hermes/config.yaml (context_length y threshold_tokens al 75%) al lanzar.",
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
            "npm install -g @opencode/cli@latest",
            "npm install -g @opencode/cli@latest",
            "npm uninstall -g @opencode/cli",
            "curl -fsSL https://opencode.ai/v2/install | bash",
            "curl -fsSL https://opencode.ai/v2/install | bash",
            "npm uninstall -g @opencode/cli 2>/dev/null || true; rm -rf \"$HOME/.opencode/bin\" \"$HOME/.local/bin/opencode\"",
            "opencode",
            "Sincroniza ~/.config/opencode/opencode.json (limit.context) al lanzar.",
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
            "if (Get-Command uv -ErrorAction SilentlyContinue) { uv tool install --force aider-chat@latest } else { irm https://aider.chat/install.ps1 | iex }",
            "uv tool upgrade aider-chat",
            "uv tool uninstall aider-chat",
            "if command -v uv >/dev/null 2>&1; then uv tool install --force aider-chat@latest; else curl -LsSf https://aider.chat/install.sh | sh; fi",
            "uv tool upgrade aider-chat",
            "uv tool uninstall aider-chat",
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
            GOOSE_WIN_INSTALL,
            GOOSE_WIN_INSTALL,
            "Remove-Item -Force -ErrorAction SilentlyContinue (Join-Path $env:LOCALAPPDATA 'agent-hub\\bin\\goose.exe')",
            "curl -fsSL https://github.com/aaif-goose/goose/releases/download/stable/download_cli.sh | CONFIGURE=false bash",
            "curl -fsSL https://github.com/aaif-goose/goose/releases/download/stable/download_cli.sh | CONFIGURE=false bash",
            "rm -f \"$HOME/.local/bin/goose\"",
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
            "if (Get-Command winget -ErrorAction SilentlyContinue) { winget install --id charmbracelet.crush -e --accept-package-agreements --accept-source-agreements } else { go install github.com/charmbracelet/crush@latest }",
            "if (Get-Command winget -ErrorAction SilentlyContinue) { winget upgrade --id charmbracelet.crush -e --accept-package-agreements --accept-source-agreements } else { go install github.com/charmbracelet/crush@latest }",
            "if (Get-Command winget -ErrorAction SilentlyContinue) { winget uninstall --id charmbracelet.crush -e } elseif (Test-Path \"$env:USERPROFILE\\go\\bin\\crush.exe\") { Remove-Item -Force \"$env:USERPROFILE\\go\\bin\\crush.exe\" }",
            "go install github.com/charmbracelet/crush@latest",
            "go install github.com/charmbracelet/crush@latest",
            "rm -f \"$HOME/go/bin/crush\"",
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
            "npm install -g @openai/codex@latest",
            "npm install -g @openai/codex@latest",
            "npm uninstall -g @openai/codex",
            "npm install -g @openai/codex@latest",
            "npm install -g @openai/codex@latest",
            "npm uninstall -g @openai/codex",
            "codex",
            "Sincroniza ~/.codex/config.toml (model_context_window y compact al 75%) al lanzar.",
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
            "npm install -g @google/gemini-cli@latest",
            "npm install -g @google/gemini-cli@latest",
            "npm uninstall -g @google/gemini-cli",
            "npm install -g @google/gemini-cli@latest",
            "npm install -g @google/gemini-cli@latest",
            "npm uninstall -g @google/gemini-cli",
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
            "npm install -g @anthropic-ai/claude-code@latest",
            "npm install -g @anthropic-ai/claude-code@latest",
            "npm uninstall -g @anthropic-ai/claude-code",
            "npm install -g @anthropic-ai/claude-code@latest",
            "npm install -g @anthropic-ai/claude-code@latest",
            "npm uninstall -g @anthropic-ai/claude-code",
            "claude",
            "Sincroniza ~/.claude/settings.json y exporta CLAUDE_CODE_MAX_CONTEXT_TOKENS al lanzar.",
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
            "npm install -g @qwen-code/qwen-code@latest",
            "npm install -g @qwen-code/qwen-code@latest",
            "npm uninstall -g @qwen-code/qwen-code",
            "npm install -g @qwen-code/qwen-code@latest",
            "npm install -g @qwen-code/qwen-code@latest",
            "npm uninstall -g @qwen-code/qwen-code",
            "qwen",
            "Sincroniza ~/.qwen/settings.json (generationConfig.contextWindowSize) al lanzar.",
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
            "uv tool install --force mistral-vibe",
            "uv tool upgrade mistral-vibe",
            "uv tool uninstall mistral-vibe",
            "if command -v uv >/dev/null 2>&1; then uv tool install --force mistral-vibe; else curl -LsSf https://mistral.ai/vibe/install.sh | bash; fi",
            "uv tool upgrade mistral-vibe",
            "uv tool uninstall mistral-vibe",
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
            "Remove-Item -Force -ErrorAction SilentlyContinue \"$env:USERPROFILE\\.local\\bin\\kimi.exe\"; if (Test-Path \"$env:LOCALAPPDATA\\kimi\") { Remove-Item -Recurse -Force \"$env:LOCALAPPDATA\\kimi\" }",
            "curl -fsSL https://code.kimi.com/kimi-code/install.sh | bash",
            "curl -fsSL https://code.kimi.com/kimi-code/install.sh | bash",
            "rm -f \"$HOME/.local/bin/kimi\"",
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
            "npm install -g openclaw@latest",
            "npm install -g openclaw@latest",
            "npm uninstall -g openclaw",
            "npm install -g openclaw@latest",
            "npm install -g openclaw@latest",
            "npm uninstall -g openclaw",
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
            "if (Get-Command winget -ErrorAction SilentlyContinue) { winget install --id ZeroClawLabs.ZeroClaw -e --accept-package-agreements --accept-source-agreements } else { cargo install zeroclaw }",
            "if (Get-Command winget -ErrorAction SilentlyContinue) { winget upgrade --id ZeroClawLabs.ZeroClaw -e --accept-package-agreements --accept-source-agreements } else { cargo install zeroclaw --force }",
            "if (Get-Command winget -ErrorAction SilentlyContinue) { winget uninstall --id ZeroClawLabs.ZeroClaw -e } else { cargo uninstall zeroclaw }",
            "curl -LsSf https://raw.githubusercontent.com/zeroclaw-labs/zeroclaw/master/install.sh | bash",
            "curl -LsSf https://raw.githubusercontent.com/zeroclaw-labs/zeroclaw/master/install.sh | bash",
            "rm -f \"$HOME/.local/bin/zeroclaw\" \"$HOME/.cargo/bin/zeroclaw\"",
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
            "if (Test-Path 'nanoclaw') { Remove-Item -Recurse -Force 'nanoclaw' } else { Write-Host 'No se encontró la carpeta nanoclaw en el directorio actual.' }",
            "git clone https://github.com/nanocoai/nanoclaw.git && cd nanoclaw && bash nanoclaw.sh",
            "if [ -d nanoclaw/.git ]; then git -C nanoclaw pull; else echo 'Ejecuta en la carpeta padre de nanoclaw'; fi",
            "if [ -d nanoclaw ]; then rm -rf nanoclaw; else echo 'No se encontró la carpeta nanoclaw en el directorio actual.'; fi",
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
            "if (Get-Command uv -ErrorAction SilentlyContinue) { uv tool install --force nanobot-ai } else { irm https://raw.githubusercontent.com/HKUDS/nanobot/main/scripts/install.ps1 | iex }",
            "uv tool upgrade nanobot-ai",
            "uv tool uninstall nanobot-ai",
            "if command -v uv >/dev/null 2>&1; then uv tool install --force nanobot-ai; else curl -fsSL https://raw.githubusercontent.com/HKUDS/nanobot/main/scripts/install.sh | sh; fi",
            "uv tool upgrade nanobot-ai",
            "uv tool uninstall nanobot-ai",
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
            "uv tool install --force open-interpreter",
            "uv tool upgrade open-interpreter",
            "uv tool uninstall open-interpreter",
            "uv tool install --force open-interpreter",
            "uv tool upgrade open-interpreter",
            "uv tool uninstall open-interpreter",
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
    fn catalog_ids_are_unique_and_have_install_update_uninstall() {
        let catalog = builtin_catalog();
        let mut ids = std::collections::HashSet::new();
        for agent in &catalog {
            assert!(ids.insert(agent.id.clone()), "ID duplicado: {}", agent.id);
            assert!(!agent.binaries.is_empty());
            assert!(agent.repo_url.starts_with("https://"));
            assert_eq!(agent.default_context, DEFAULT_CONTEXT_TOKENS);
            assert!(!agent.install_win.is_empty(), "Falta install_win en {}", agent.id);
            assert!(!agent.update_win.is_empty(), "Falta update_win en {}", agent.id);
            assert!(!agent.uninstall_win.is_empty(), "Falta uninstall_win en {}", agent.id);
            assert!(!agent.install_unix.is_empty(), "Falta install_unix en {}", agent.id);
            assert!(!agent.update_unix.is_empty(), "Falta update_unix en {}", agent.id);
            assert!(!agent.uninstall_unix.is_empty(), "Falta uninstall_unix en {}", agent.id);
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
