# Agent Hub

Aplicación de escritorio multiplataforma en **Rust** (`eframe` / `egui`) para **detectar**, **instalar**, **actualizar** y **lanzar** agentes de IA en local desde una interfaz minimalista en dos columnas, con **control de ventana de contexto** por agente (`64K` por defecto).

## Características

- **Detección automática en segundo plano**: busca en `PATH` y en las rutas habituales de instalación (`~/.local/bin`, `~/.hermes/bin`, `~/.cargo/bin`, `~/.opencode/bin`, `~/.bun/bin`, `~/go/bin`, `%APPDATA%\npm`, WinGet, Homebrew, etc.) e intenta obtener `--version` sin bloquear la interfaz.
- **Comprobación automática de actualizaciones**: al arrancar (y al refrescar) consulta la última versión publicada en **npm**, **PyPI** o **GitHub Releases** para los agentes instalados y resalta en ámbar/naranja el botón **Actualizar** cuando hay nueva versión.
- **Tres acciones principales + desinstalación con iconografía vectorial propia**:
  - **Instalar**: abre una terminal con el comando oficial según tu sistema operativo (se desactiva si el agente ya está instalado).
  - **Actualizar**: ejecuta el comando oficial de actualización (se resalta cuando está desactualizado).
  - **Lanzar**: abre una terminal en la carpeta de trabajo configurada aplicando el contexto del slider.
  - **Desinstalar**: icono de papelera en los agentes instalados con diálogo nativo de confirmación (`Sí`/`No`).
- **Redetección automática**: tras finalizar **Instalar**, **Actualizar** o **Desinstalar**, Agent Hub detecta automáticamente el nuevo estado y versión sin tener que refrescar a mano.
- **Slider de contexto por agente**: pasos discretos de `4K` a `1M` tokens (`4K`, `8K`, `16K`, `32K`, `64K`, `128K`, `200K`, `256K`, `512K`, `1M`), inicializado a `64K` para todos los agentes.
- **Opciones rápidas desde el icono de carpeta**:
  - **Selector nativo de carpeta (`Examinar...`)** para `cwd`.
  - **Selector `pwsh` / `cmd`** en Windows para elegir el shell al **Lanzar** (`Instalar`/`Actualizar` siempre usan PowerShell por compatibilidad con los instaladores `.ps1`).
  - **Catálogo externo `agents.json`**: permite añadir o sobrescribir agentes sin recompilar.
- **Logotipos oficiales embebidos**: los 17 iconos van incluidos dentro del binario (`include_bytes!`).
- **Argumentos extra opcionales**: cada tarjeta permite añadir flags personalizados con `{context}` (por ejemplo `--max-tokens {context}`).
- **Icono de app embebido** tanto en el ejecutable de Windows como en la ventana y el instalador.

## Cómo funciona el slider de contexto

Al pulsar **Lanzar**, Agent Hub aplica la ventana seleccionada en dos capas:

1. **Sincronización con la configuración propia del agente (`context_sync.rs`)**, para evitar que límites fijos previos de **Strata**, **Basalt** u **Ollama** (p. ej. `524288`) se impongan sobre el slider:
   - **Pi**: `~/.pi/agent/models.json` → `providers.*.models[].contextWindow`
   - **Hermes Agent**: `~/.hermes/config.yaml` → `context_length` y `compression.threshold_tokens` (75%)
   - **OpenCode**: `~/.config/opencode/opencode.json` → `provider.*.models.*.limit.context`
   - **Codex**: `~/.codex/config.toml` → `model_context_window` y `model_auto_compact_token_limit` (75%)
   - **Claude Code**: `~/.claude/settings.json` → `env.CLAUDE_CODE_MAX_CONTEXT_TOKENS` (y variable de entorno)
   - **Qwen Code**: `~/.qwen/settings.json` → `model.generationConfig.contextWindowSize` (y `modelProviders` si existe)
2. **Variables de entorno** exportadas en la terminal antes de arrancar:
   - `AGENT_HUB_CONTEXT_TOKENS`: valor exacto en tokens seleccionado en el slider.
   - `OLLAMA_CONTEXT_LENGTH`: usado automáticamente por Ollama y los agentes conectados a modelos locales vía Ollama.
   - `NUM_CTX`: convención común para scripts y wrappers locales.
   - `CLAUDE_CODE_MAX_CONTEXT_TOKENS`: leída directamente por Claude Code.

No sobrescribe tus archivos al arrancar, solo al pulsar **Lanzar**, preservando el resto de claves, proveedores, API keys y comentarios. Si un agente admite un flag de CLI específico para la ventana de contexto, puedes añadirlo en el icono de ajustes de la tarjeta usando `{context}`.

## Catálogo integrado

| Agente | Categoría | Repositorio |
| --- | --- | --- |
| Pi | Coding CLI | https://github.com/earendil-works/pi |
| Hermes Agent | Personal / Gateway | https://github.com/NousResearch/hermes-agent |
| OpenCode | Coding CLI | https://github.com/anomalyco/opencode |
| Aider | Coding CLI | https://github.com/Aider-AI/aider |
| Goose | Coding CLI | https://github.com/aaif-goose/goose |
| Crush | Coding CLI | https://github.com/charmbracelet/crush |
| OpenAI Codex CLI | Coding CLI | https://github.com/openai/codex |
| Gemini CLI | Coding CLI | https://github.com/google-gemini/gemini-cli |
| Claude Code | Coding CLI | https://github.com/anthropics/claude-code |
| Qwen Code | Coding CLI | https://github.com/QwenLM/qwen-code |
| Mistral Vibe | Coding CLI | https://github.com/mistralai/mistral-vibe |
| Kimi Code CLI | Coding CLI | https://github.com/MoonshotAI/kimi-code |
| OpenClaw | Personal / Gateway | https://github.com/openclaw/openclaw |
| ZeroClaw | Personal / Gateway | https://github.com/zeroclaw-labs/zeroclaw |
| NanoClaw | Personal / Gateway | https://github.com/nanocoai/nanoclaw |
| nanobot | Personal / Gateway | https://github.com/HKUDS/nanobot |
| Open Interpreter | Autónomo | https://github.com/openinterpreter/openinterpreter |

### Añadir agentes personalizados (`agents.json`)

Puedes abrir o crear `agents.json` desde el panel de carpeta en la barra superior (`%APPDATA%\agent-hub\agents.json` en Windows, `~/.config/agent-hub/agents.json` en Linux/macOS):

```json
[
  {
    "id": "mi-agente",
    "name": "Mi Agente",
    "description": "Descripción breve",
    "category": "CodingCli",
    "binaries": ["mi-agente"],
    "repo_url": "https://github.com/usuario/mi-agente",
    "install_win": "npm install -g mi-agente",
    "update_win": "npm install -g mi-agente@latest",
    "install_unix": "npm install -g mi-agente",
    "update_unix": "npm install -g mi-agente@latest",
    "launch_cmd": "mi-agente"
  }
]
```

## Compilar y ejecutar

Requisitos: Rust estable (`cargo`). En Linux pueden ser necesarias `libxcb`, `libxkbcommon`, `libssl-dev` y `libgtk-3-dev` (para `eframe` y `rfd`).

```bash
cargo run --release
```

Ejecutar tests unitarios:

```bash
cargo test
```

## Generar instalador de Windows (Inno Setup)

Con [Inno Setup 6](https://jrsoftware.org/isinfo.php) instalado (`winget install JRSoftware.InnoSetup`):

```powershell
.\installer\build-installer.ps1
```

Genera `dist\AgentHub-Setup-0.1.1.exe` con el icono `assets\icon.ico` embebido en el instalador y en `agent-hub.exe`.

## Estructura del proyecto

```text
.github/workflows/release.yml   # CI/CD multiplataforma (Windows, macOS, Linux)
assets/                         # Icono de la app y logotipos embebidos
installer/                      # Script Inno Setup y helper de compilación
src/
├── main.rs       # Punto de entrada eframe e icono de ventana
├── app.rs        # Interfaz minimalista en 2 columnas y lógica de UI
├── catalog.rs      # Catálogo integrado y carga de agents.json externo
├── config.rs       # Persistencia JSON (cwd, shell de lanzamiento, contexto)
├── context_sync.rs # Sincronización del contexto del slider con Pi/Hermes/OpenCode/Codex/Claude/Qwen
├── detector.rs     # Detección de binarios y obtención de versiones
├── icons.rs        # Caché de texturas PNG embebidas
├── runner.rs       # Ejecución multiplataforma (pwsh/cmd/Terminal) y marcador fin
├── ui_icons.rs     # Iconografía vectorial dibujada con egui::Painter
└── updater.rs      # Comprobación remota de actualizaciones y semver
```

## Licencia

MIT
