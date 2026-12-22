<div align="center">

<img src="assets/icon.png" alt="Logotipo de Agent Hub" width="84" height="84" />

# Agent Hub

**Lanzador de escritorio nativo y ultrarrápido en Rust (`eframe` / `egui`) para detectar, instalar, actualizar, sincronizar contexto y lanzar 17 agentes de IA de programación en local.**

*Cross-Platform AI Coding Agents Launcher · Context Window Sync · npm / PyPI / GitHub Releases Updater · ES/EN · Light & Dark Theme*

[![CI](https://github.com/ivanheral/agent-hub/actions/workflows/ci.yml/badge.svg)](https://github.com/ivanheral/agent-hub/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/ivanheral/agent-hub?include_prereleases&sort=semver)](https://github.com/ivanheral/agent-hub/releases/latest)
[![Rust Edition 2024](https://img.shields.io/badge/Rust-2024-000000?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![egui / eframe](https://img.shields.io/badge/UI-eframe%20%2F%20egui-2563eb)](https://github.com/emilk/egui)
[![Plataformas](https://img.shields.io/badge/SO-Windows%20%7C%20Linux%20%7C%20macOS-4b5563)](#-instalación)
[![Licencia MIT](https://img.shields.io/badge/Licencia-MIT-green.svg)](LICENSE)

</div>

---

## Tabla de contenidos

- [¿Qué es Agent Hub?](#-qué-es-agent-hub)
- [¿Por qué usar Agent Hub?](#-por-qué-usar-agent-hub)
- [Características principales](#-características-principales)
- [Cómo funciona el slider global de contexto](#-cómo-funciona-el-slider-global-de-contexto)
- [Buscador y gestor de MCPs](#-buscador-y-gestor-de-mcps)
- [Catálogo integrado (17 agentes)](#-catálogo-integrado-17-agentes)
- [Añadir agentes personalizados (`agents.json`)](#-añadir-agentes-personalizados-agentsjson)
- [Instalación](#-instalación)
- [Atajos de teclado](#-atajos-de-teclado)
- [Arquitectura técnica](#-arquitectura-técnica)
- [Compilar, probar y generar el instalador](#-compilar-probar-y-generar-el-instalador)
- [CI/CD y publicación de releases](#-cicd-y-publicación-de-releases)
- [Preguntas frecuentes (FAQ)](#-preguntas-frecuentes-faq)
- [Tags y Topics SEO](#-tags-y-topics-seo)
- [Licencia](#-licencia)

---

## ¿Qué es Agent Hub?

**Agent Hub** es un panel de control nativo de escritorio escrito íntegramente en **Rust** (sin Electron ni Chromium embebido) que centraliza el ciclo de vida de los principales **agentes de IA de terminal y gateways autónomos**: **Pi**, **Hermes Agent**, **OpenCode**, **Aider**, **Goose**, **Crush**, **OpenAI Codex CLI**, **Gemini CLI**, **Claude Code**, **Qwen Code**, **Mistral Vibe**, **Kimi Code CLI**, **OpenClaw**, **ZeroClaw**, **NanoClaw**, **nanobot** y **Open Interpreter**.

En una única ventana ligera puedes:

1. **Ver de un vistazo** qué agentes tienes instalados, en qué versión están y cuáles tienen actualización disponible.
2. **Instalar, actualizar (individual o en lote), lanzar y desinstalar** cualquier agente en una terminal visible del sistema operativo.
3. **Ajustar un único slider global de ventana de contexto (`4K` – `1M` tokens)** que se sincroniza de forma segura en los archivos de configuración (JSONC, YAML, TOML) y variables de entorno de cada agente al lanzarlo.
4. **Personalizar y ampliar el catálogo** mediante un archivo externo `agents.json` sin recompilar la aplicación.

---

## ¿Por qué usar Agent Hub?

- **Binario nativo ligero:** compila con `eframe`/`egui` y los 17 logotipos embebidos (`include_bytes!`), arranque instantáneo y consumo mínimo de memoria.
- **Sin recordar 17 gestores distintos:** algunos agentes se instalan vía `npm`, otros por `uv`/`pip`, Go, Cargo, WinGet o instaladores nativos; Agent Hub conoce el comando exacto para cada sistema operativo y detecta instalaciones nativas frente a instalaciones globales de `npm`.
- **Sincronización de contexto segura para modelos locales:** cambiar de `32K` a `128K` o `256K` al usar servidores locales (Ollama, llama.cpp, vLLM, Basalt, LM Studio) deja de ser un proceso propenso a errores editando 6 archivos con sintaxis diferentes.
- **Multiplataforma real:** Windows (PowerShell / `cmd.exe` + instalador Inno Setup), Linux y macOS.

---

## Características principales

### Detección paralela y sin bloqueos
- Escanea en paralelo (`std::thread::scope`) el `PATH` y las rutas habituales de cada plataforma: `~/.local/bin`, `~/.hermes/bin`, `~/.pi/agent/bin`, `~/.cargo/bin`, `~/.opencode/bin`, `~/.bun/bin`, `~/.volta/bin`, `~/go/bin`, `%APPDATA%\npm`, `%LOCALAPPDATA%\pnpm`, Scoop, WinGet, fnm/nvm y Homebrew.
- Drenado no bloqueante de `stdout`/`stderr` al consultar versiones locales.

### Comprobación inteligente de actualizaciones
- Consulta **npm**, **PyPI** y **GitHub Releases** usando un cliente `ureq` reutilizado (`OnceLock`) sobre TLS nativo `rustls` (sin dependencia de OpenSSL).
- Caché TTL de **15 minutos**, soporte opcional de `GITHUB_TOKEN` / `GH_TOKEN` para evitar límites de rate-limit en GitHub, y comparación SemVer completa (incluyendo pre-releases y versiones de 4 segmentos).
- Botón **Actualizar (N)** automático cuando hay 2 o más agentes desactualizados para actualizarlos en lote.
- Comprobación discreta de nuevas versiones del propio **Agent Hub**.

### Acciones seguras con confirmación integrada
- **Instalar**, **Actualizar**, **Lanzar** y **Desinstalar** (con modal de confirmación propio dentro de `egui`, sin bloquear la interfaz).
- **Detección inteligente de instalación nativa:** evita lanzar `npm update` o `npm uninstall` sobre binarios standalone (p. ej. **Claude Code** o **Pi**).
- **Redetección automática:** archivo testigo de salida para comprobar si el comando en terminal terminó correctamente o con error (con timeout de seguridad si se cierra la ventana).
- **Copiar comando** al portapapeles y **argumentos extra por agente** (con placeholder `{context}`) desde el panel de ajustes de cada tarjeta.

### Interfaz adaptable, bilingüe y persistente
- **Tema claro y oscuro** con paleta centralizada (`theme.rs`).
- **Idioma ES / EN** autodetectado desde el sistema operativo (y conmutable desde la UI).
- **Vista adaptable:** **Auto / 1 col / 2 col**, filtros por estado (*Todos*, *Activos*, *Updates*, *Faltan*) y por categoría (*Todas*, *Coding CLI*, *Personal*, *Autónomo*), ordenación (*Catálogo*, *Activos*, *Updates*, *A-Z*).
- **Persistencia atómica** (`tmp` + `rename`) en `settings.json` (tamaño de ventana, carpeta de trabajo, shell en Windows, filtro, idioma, tema y contexto global).

---

## Cómo funciona el slider global de contexto

El slider de la barra superior ofrece 10 pasos discretos: **`4K`**, **`8K`**, **`16K`**, **`32K`**, **`64K`** (por defecto), **`128K`**, **`200K`**, **`256K`**, **`512K`** y **`1M`** tokens.

Al pulsar **Lanzar**, Agent Hub aplica ese valor en dos capas:

### 1. Sincronización automática de archivos de configuración (`context_sync.rs`)
*(Desactivable desde el interruptor **Sincronizar configs** en el panel de opciones.)*

| Agente | Archivo | Campo sincronizado | Notas |
| --- | --- | --- | --- |
| **Pi** | `~/.pi/agent/models.json` | `providers.*.models[].contextWindow` | Ajusta `maxTokens` si excede el contexto |
| **Hermes Agent** | `~/.hermes/config.yaml` | `context_length` y `compression.threshold_tokens` (75%) | Respeta secciones y comentarios inline |
| **OpenCode** | `~/.config/opencode/opencode.json` | `provider.*.models.*.limit.context` | Soporta **JSONC** (comentarios y comas finales) y ajusta `output` |
| **OpenAI Codex CLI** | `~/.codex/config.toml` | `model_context_window` y `model_auto_compact_token_limit` (75%) | No altera el resto de tablas TOML |
| **Claude Code** | `~/.claude/settings.json` | `env.CLAUDE_CODE_MAX_CONTEXT_TOKENS` | Respeta claves existentes |
| **Qwen Code** | `~/.qwen/settings.json` | `model.generationConfig.contextWindowSize` y `modelProviders` | Soporta ambos formatos |

- Crea una copia de seguridad **`.agent-hub.bak`** la primera vez que modifica cada archivo.
- Escribe siempre de forma **atómica** (`tmp` + `rename`).
- Si un archivo no existe o tiene formato inválido, **avisa en la barra de estado pero no bloquea el lanzamiento**.

### 2. Variables de entorno exportadas en la terminal
- `AGENT_HUB_CONTEXT_TOKENS` — valor exacto en tokens elegido en el slider.
- `OLLAMA_CONTEXT_LENGTH` — consumida por Ollama y agentes conectados a modelos locales vía Ollama.
- `NUM_CTX` — convención habitual en scripts y launchers locales.
- `CLAUDE_CODE_MAX_CONTEXT_TOKENS` — leída directamente por Claude Code.

---

## Buscador y gestor de MCPs

La pestaña **MCPs** (accesible desde la barra superior o mediante el botón rápido **MCP** de cada tarjeta compatible) centraliza la instalación, edición, sincronización y desinstalación de servidores **Model Context Protocol (MCP)** entre varios agentes a la vez.

- **Buscador unificado:** consulta en vivo el **MCP Registry oficial** (`registry.modelcontextprotocol.io/v0.1/servers`) con caché local TTL de 15 min, permite ampliar la búsqueda con paquetes de **npm** (*Incluir npm*), incluye un **catálogo local curado** de 12 MCPs populares disponible sin red (Filesystem, GitHub, Context7, Playwright, Memory, Sequential Thinking, Fetch, SQLite, PostgreSQL, Brave Search, Puppeteer y Time) y un botón **+ Manual** para servidores `stdio`, `http` o `sse`.
- **Sincronización multi-agente:** desde un único modal puedes instalar, editar o quitar un MCP en uno o varios agentes mediante checkboxes (con atajos *Detectados / Todos / Ninguno*).
- **Seguridad:** crea copia `.agent-hub.bak` la primera vez que modifica cada archivo, escribe de forma atómica (`tmp` + `rename`), conserva comentarios/secciones existentes en TOML y YAML, y enmascara claves sensibles (`TOKEN`, `KEY`, `SECRET`, `PASSWORD`, `AUTH`, etc.) con toggle mostrar/ocultar.

| Agente | Archivo | Formato / clave MCP |
| --- | --- | --- |
| **Claude Code** | `~/.claude.json` | JSON (`mcpServers`) |
| **OpenAI Codex CLI** | `~/.codex/config.toml` | TOML (`[mcp_servers.<id>]`) |
| **Gemini CLI** | `~/.gemini/settings.json` | JSON (`mcpServers`, `httpUrl`/`url`) |
| **Qwen Code** | `~/.qwen/settings.json` | JSON (`mcpServers`, `httpUrl`/`url`) |
| **OpenCode** | `~/.config/opencode/opencode.json` (`.jsonc`) | JSONC (`mcp` v1 / `mcp.servers` v2) |
| **Pi** | `~/.pi/agent/mcp.json` | JSON (`mcpServers`) |
| **Hermes Agent** | `~/.hermes/config.yaml` | YAML (`mcp_servers:`) |
| **Goose** | `%APPDATA%\Block\goose\config\config.yaml` / `~/.config/goose/config.yaml` | YAML (`extensions:`) |
| **Crush** | `~/.config/crush/crush.json` | JSON (`mcp`) |
| **Kimi Code CLI** | `~/.kimi-code/mcp.json` | JSON (`mcpServers`, `transport`) |
| **Mistral Vibe** | `~/.vibe/config.toml` | TOML (`[[mcp_servers]]`) |
| **nanobot** | `~/.nanobot/config.json` | JSON (`tools.mcpServers`) |

---

## Catálogo integrado (17 agentes)

| Agente | Categoría | Repositorio oficial |
| --- | --- | --- |
| **Pi** | Coding CLI | [earendil-works/pi](https://github.com/earendil-works/pi) |
| **Hermes Agent** | Personal / Gateway | [NousResearch/hermes-agent](https://github.com/NousResearch/hermes-agent) |
| **OpenCode** | Coding CLI | [anomalyco/opencode](https://github.com/anomalyco/opencode) |
| **Aider** | Coding CLI | [Aider-AI/aider](https://github.com/Aider-AI/aider) |
| **Goose** | Coding CLI | [aaif-goose/goose](https://github.com/aaif-goose/goose) |
| **Crush** | Coding CLI | [charmbracelet/crush](https://github.com/charmbracelet/crush) |
| **OpenAI Codex CLI** | Coding CLI | [openai/codex](https://github.com/openai/codex) |
| **Gemini CLI** | Coding CLI | [google-gemini/gemini-cli](https://github.com/google-gemini/gemini-cli) |
| **Claude Code** | Coding CLI | [anthropics/claude-code](https://github.com/anthropics/claude-code) |
| **Qwen Code** | Coding CLI | [QwenLM/qwen-code](https://github.com/QwenLM/qwen-code) |
| **Mistral Vibe** | Coding CLI | [mistralai/mistral-vibe](https://github.com/mistralai/mistral-vibe) |
| **Kimi Code CLI** | Coding CLI | [MoonshotAI/kimi-code](https://github.com/MoonshotAI/kimi-code) |
| **OpenClaw** | Personal / Gateway | [openclaw/openclaw](https://github.com/openclaw/openclaw) |
| **ZeroClaw** | Personal / Gateway | [zeroclaw-labs/zeroclaw](https://github.com/zeroclaw-labs/zeroclaw) |
| **NanoClaw** | Personal / Gateway | [nanocoai/nanoclaw](https://github.com/nanocoai/nanoclaw) |
| **nanobot** | Personal / Gateway | [HKUDS/nanobot](https://github.com/HKUDS/nanobot) |
| **Open Interpreter** | Autónomo | [openinterpreter/openinterpreter](https://github.com/openinterpreter/openinterpreter) |

---

## Añadir agentes personalizados (`agents.json`)

Puedes ampliar o sobrescribir entradas del catálogo sin recompilar abriendo `agents.json` desde el icono de carpeta de la barra superior (`%APPDATA%\agent-hub\agents.json` en Windows, `~/.config/agent-hub/agents.json` en Linux/macOS):

```json
[
  {
    "id": "mi-agente",
    "name": "Mi Agente",
    "description": "Descripción breve en español",
    "description_en": "Short description in English",
    "category": "CodingCli",
    "binaries": ["mi-agente"],
    "repo_url": "https://github.com/usuario/mi-agente",
    "website_url": "https://ejemplo.com",
    "icon": "icons/mi-agente.png",
    "install_win": "npm install -g mi-agente",
    "update_win": "npm install -g mi-agente@latest",
    "uninstall_win": "npm uninstall -g mi-agente",
    "install_unix": "npm install -g mi-agente",
    "update_unix": "npm install -g mi-agente@latest",
    "uninstall_unix": "npm uninstall -g mi-agente",
    "launch_cmd": "mi-agente",
    "context_note": "Lee AGENT_HUB_CONTEXT_TOKENS",
    "context_note_en": "Reads AGENT_HUB_CONTEXT_TOKENS"
  }
]
```

Después pulsa **Refrescar (`F5`)** para recargar el catálogo al instante.

---

## Instalación

Descarga el artefacto correspondiente desde **[GitHub Releases](https://github.com/ivanheral/agent-hub/releases/latest)**:

| Plataforma | Artefacto |
| --- | --- |
| **Windows (x64)** | `AgentHub-Setup-<versión>.exe` (instalador Inno Setup) o `agent-hub-windows-x64.exe` (portable) |
| **Linux (x86_64)** | `agent-hub-x86_64-unknown-linux-gnu.tar.gz` |
| **macOS (Apple Silicon)** | `agent-hub-aarch64-apple-darwin.tar.gz` |

---

## Atajos de teclado

| Atajo | Acción |
| --- | --- |
| `Ctrl+F` | Enfocar el buscador de agentes (o de MCPs en la pestaña MCPs) |
| `F5` / `Ctrl+R` | Recargar `agents.json`, redetectar agentes/MCPs y comprobar actualizaciones |
| `Esc` | Cerrar modal activo, panel de opciones o limpiar búsqueda |

---

## Arquitectura técnica

```mermaid
flowchart LR
    UI["app.rs + theme.rs + ui_icons.rs\n(eframe / egui · ES/EN · Claro/Oscuro)"]
    Cat["catalog.rs\n17 agentes + agents.json"]
    Cfg["config.rs\nsettings.json atómico"]
    Det["detector.rs\nEscaneo paralelo en PATH/rutas"]
    Upd["updater.rs\nnpm / PyPI / GitHub (TTL 15 min)"]
    Sync["context_sync.rs\nJSONC / YAML / TOML + .bak"]
    Mcp["mcp_sync.rs + mcp_registry.rs + mcp_ui.rs\n12 agentes + Registry/npm + curados"]
    Run["runner.rs\nPowerShell / cmd / sh + marker"]

    UI --> Cat
    UI --> Cfg
    UI --> Det
    UI --> Upd
    UI --> Sync
    UI --> Mcp
    UI --> Run
    Det --> OS["Binarios CLI locales"]
    Upd --> Net["npm / PyPI / GitHub API"]
    Mcp --> Reg["MCP Registry / npm / configs"]
    Run --> Term["Terminal nativa del SO"]
```

```text
agent-hub/
├── .github/workflows/
│   ├── ci.yml                  # fmt, clippy -D warnings y tests (Linux/Windows)
│   └── release.yml             # Builds y Releases (Windows, Linux, macOS)
├── assets/                     # Icono de la app (png/ico) y 17 logotipos embebidos
├── installer/
│   ├── agent-hub.iss           # Script Inno Setup 6
│   └── build-installer.ps1     # Compila release y empaqueta dist/AgentHub-Setup-*.exe
├── Cargo.toml                  # Rust edition 2024
└── src/
    ├── main.rs                 # Punto de entrada eframe, icono y restauración de ventana
    ├── app.rs                  # Interfaz responsive, atajos, modal y orquestación
    ├── theme.rs                # Paleta centralizada Claro/Oscuro
    ├── catalog.rs              # Catálogo integrado bilingüe y carga de agents.json
    ├── config.rs               # Persistencia JSON atómica
    ├── context_sync.rs         # Sincronización segura JSONC/YAML/TOML + .bak
    ├── detector.rs             # Detección paralela de binarios y versiones
    ├── i18n.rs                 # Localización compacta ES/EN con macro static_str!
    ├── icons.rs                # Caché de texturas PNG embebidas e iconos locales
    ├── mcp_registry.rs         # Catálogo curado + búsqueda en MCP Registry y npm
    ├── mcp_sync.rs             # Adaptadores MCP (JSON/JSONC, TOML, YAML) para 12 agentes
    ├── mcp_ui.rs               # Vista MCPs, buscador y modales de instalación/edición
    ├── runner.rs               # Ejecución multiplataforma segura y código de salida
    ├── ui_icons.rs             # Iconografía vectorial dibujada con egui::Painter
    └── updater.rs              # Caché TTL, SemVer y comprobación de auto-update
```

---

## Compilar, probar y generar el instalador

### Requisitos
- **Rust** estable (`cargo`, `rustfmt`, `clippy`).
- **Linux (Ubuntu/Debian):** `libgtk-3-dev`, `libxcb-render0-dev`, `libxcb-shape0-dev`, `libxcb-xfixes0-dev`, `libxkbcommon-dev`, `libwayland-dev`, `pkg-config`.
- **Windows (opcional para instalador):** [Inno Setup 6](https://jrsoftware.org/isinfo.php) (`winget install JRSoftware.InnoSetup`).

### Comandos

```bash
# Ejecutar en modo release
cargo run --release

# Validaciones equivalentes a CI
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

# Generar instalador de Windows (lee la versión desde Cargo.toml)
.\installer\build-installer.ps1
```

---

## CI/CD y publicación de releases

- **`ci.yml`:** ejecuta `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` y `cargo test` en `ubuntu-latest` y `windows-latest`.
- **`release.yml`:** ejecuta tests en Windows, Linux y macOS; al hacer push de un tag `v*` o ejecutar `workflow_dispatch`, compila los binarios release (`x86_64-pc-windows-msvc`, `x86_64-unknown-linux-gnu`, `aarch64-apple-darwin`), genera `AgentHub-Setup-<versión>.exe` y publica el Release en GitHub con notas automáticas.

---

## Preguntas frecuentes (FAQ)

<details>
<summary><strong>¿Funciona con servidores locales como Ollama, llama.cpp, vLLM o Basalt?</strong></summary>

Sí. El slider exporta `OLLAMA_CONTEXT_LENGTH`, `NUM_CTX`, `AGENT_HUB_CONTEXT_TOKENS` y `CLAUDE_CODE_MAX_CONTEXT_TOKENS`, además de sincronizar directamente los archivos de configuración de Pi, Hermes, OpenCode, Codex, Claude Code y Qwen Code.
</details>

<details>
<summary><strong>¿Es seguro que modifique mis archivos de configuración?</strong></summary>

Sí: la primera vez que cambia un archivo crea una copia `.agent-hub.bak`, escribe de forma atómica (`tmp` + `rename`) y puedes desactivar la sincronización en cualquier momento con el interruptor **Sincronizar configs**.
</details>

<details>
<summary><strong>¿Cómo evito límites de tasa (rate-limit 403) de GitHub al comprobar actualizaciones?</strong></summary>

Define la variable de entorno `GITHUB_TOKEN` o `GH_TOKEN`. Además, Agent Hub almacena en caché los resultados remotos durante 15 minutos.
</details>

<details>
<summary><strong>¿Por qué en Windows puedo elegir PowerShell o cmd.exe para lanzar?</strong></summary>

Algunos flujos y wrappers locales prefieren `cmd.exe` o `pwsh`. **Instalar / Actualizar** siempre usan PowerShell porque los instaladores oficiales de Windows lo requieren.
</details>

---

## Tags y Topics SEO

**GitHub Topics recomendados** *(máximo 20 permitidos por GitHub — Settings → General → Topics)*:

```text
agent-hub ai-agents coding-agents llm-agents cli-launcher rust egui eframe local-llm ollama context-window claude-code codex-cli opencode aider goose gemini-cli qwen-code hermes-agent cross-platform
```

**Palabras clave de descubrimiento:** lanzador multiplataforma de agentes de IA en Rust, gestor de coding CLI agents (Claude Code, OpenCode, Codex CLI, Aider, Goose, Gemini CLI, Qwen Code, Hermes Agent, Pi, Crush), sincronización de ventana de contexto (`4K` a `1M` tokens), actualizador automático npm / PyPI / GitHub Releases, alternativa nativa ligera a Electron.

---

## Licencia

Distribuido bajo la licencia [MIT](LICENSE).
