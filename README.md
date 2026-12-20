# Agent Hub

Aplicación de escritorio multiplataforma en **Rust** (`eframe` / `egui`) para **detectar**, **instalar**, **actualizar** y **lanzar** agentes de IA en local desde una interfaz minimalista en **tema claro u oscuro** e idioma **ES/EN** (autodetectado del SO), con **slider global de ventana de contexto** (`64K` por defecto).

## Características

- **Detección paralela en segundo plano**: busca en `PATH` y en las rutas habituales (`~/.local/bin`, `~/.hermes/bin`, `~/.cargo/bin`, `~/.opencode/bin`, `~/.bun/bin`, `~/.volta/bin`, `~/go/bin`, `%APPDATA%\npm`, `%LOCALAPPDATA%\pnpm`, Scoop, WinGet, fnm/nvm, Homebrew, etc.) usando hilos en paralelo (`std::thread::scope`) y drenado no bloqueante de `stdout`/`stderr`.
- **Comprobación inteligente de actualizaciones**: consulta **npm**, **PyPI** o **GitHub Releases** con caché TTL de 15 minutos, conexión HTTP reutilizada, soporte opcional de `GITHUB_TOKEN`/`GH_TOKEN`, comparación SemVer con pre-releases y 4º segmento, y comprobación discreta de nuevas versiones del propio **Agent Hub**.
- **Actualizar todos**: cuando hay 2 o más agentes desactualizados, aparece un botón **Actualizar (N)** en la barra superior para actualizarlos en lote.
- **Acciones completas con confirmación modal integrada**:
  - **Instalar**, **Actualizar**, **Lanzar** y **Desinstalar** (modal propio dentro de `egui`, sin congelar la interfaz).
  - **Copiar comando** al portapapeles y argumentos extra por agente (`{context}`) desde el panel de ajustes de cada tarjeta.
  - **Redetección automática**: captura el código de salida real en el archivo testigo y avisa si terminó bien o con error (con timeout de espera para no dejar tareas colgadas si se cierra la terminal).
- **Slider global de contexto en la barra superior**: pasos discretos de `4K` a `1M` tokens (`4K`, `8K`, `16K`, `32K`, `64K`, `128K`, `200K`, `256K`, `512K`, `1M`), inicializado a `64K`.
- **Sincronización segura de contexto**:
  - Soporte de **JSONC** (comentarios y comas finales) en `opencode.json`, `settings.json`, etc.
  - Respeto de secciones y comentarios inline en `~/.hermes/config.yaml`.
  - Copia de seguridad `.agent-hub.bak` la primera vez que se modifica cada archivo y escritura atómica (`tmp` + `rename`).
  - Interruptor **Sincronizar configs** en el panel de opciones para desactivarla si solo quieres exportar variables de entorno.
- **Vista adaptable y persistente**: modo **Auto / 1 col / 2 col**, filtros por estado/categoría, ordenación (*Catálogo*, *Activos*, *Updates*, *A-Z*), tamaño de ventana guardado y persistencia atómica en `settings.json`.
- **Atajos de teclado**: `Ctrl+F` (buscar), `F5` / `Ctrl+R` (recargar y refrescar), `Esc` (cerrar modal / limpiar búsqueda / cerrar opciones).
- **Catálogo externo `agents.json`**: permite añadir o sobrescribir agentes sin recompilar, incluyendo descripciones en inglés (`description_en`, `context_note_en`) e iconos locales personalizados (`icon`).
- **Logotipos e icono embebidos**: los 17 logotipos e icono de la aplicación van dentro del binario (`include_bytes!`).

## Cómo funciona el slider de contexto

Al pulsar **Lanzar**, Agent Hub aplica la ventana seleccionada en dos capas:

1. **Sincronización con la configuración propia del agente (`context_sync.rs`)** (activable/desactivable desde el panel de opciones):
   - **Pi**: `~/.pi/agent/models.json` → `providers.*.models[].contextWindow`
   - **Hermes Agent**: `~/.hermes/config.yaml` → `context_length` (en `model`/`auxiliary`/`compression`) y `compression.threshold_tokens` (75%)
   - **OpenCode**: `~/.config/opencode/opencode.json` → `provider.*.models.*.limit.context` (soporta JSONC)
   - **Codex**: `~/.codex/config.toml` → `model_context_window` y `model_auto_compact_token_limit` (75%)
   - **Claude Code**: `~/.claude/settings.json` → `env.CLAUDE_CODE_MAX_CONTEXT_TOKENS`
   - **Qwen Code**: `~/.qwen/settings.json` → `model.generationConfig.contextWindowSize` (y `modelProviders` si existe)

   Si la sincronización de un archivo falla, Agent Hub **avisa en la barra de estado pero no bloquea el lanzamiento**.

2. **Variables de entorno** exportadas en la terminal antes de arrancar:
   - `AGENT_HUB_CONTEXT_TOKENS`: valor exacto en tokens seleccionado en el slider.
   - `OLLAMA_CONTEXT_LENGTH`: usado por Ollama y los agentes conectados a modelos locales vía Ollama.
   - `NUM_CTX`: convención común para scripts y wrappers locales.
   - `CLAUDE_CODE_MAX_CONTEXT_TOKENS`: leída directamente por Claude Code.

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
    "description_en": "Short description",
    "category": "CodingCli",
    "binaries": ["mi-agente"],
    "repo_url": "https://github.com/usuario/mi-agente",
    "icon": "icons/mi-agente.png",
    "install_win": "npm install -g mi-agente",
    "update_win": "npm install -g mi-agente@latest",
    "uninstall_win": "npm uninstall -g mi-agente",
    "install_unix": "npm install -g mi-agente",
    "update_unix": "npm install -g mi-agente@latest",
    "uninstall_unix": "npm uninstall -g mi-agente",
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

Lee la versión automáticamente desde `Cargo.toml` y genera `dist\AgentHub-Setup-<versión>.exe` con el icono `assets\icon.ico` embebido.

## Estructura del proyecto

```text
.github/workflows/release.yml   # CI/CD multiplataforma (Windows, macOS, Linux)
assets/                         # Icono de la app y logotipos embebidos
installer/                      # Script Inno Setup y helper de compilación
src/
├── main.rs         # Punto de entrada eframe, icono y restauración de ventana
├── app.rs          # Interfaz responsive, atajos, modal y lógica de UI
├── catalog.rs      # Catálogo integrado bilingüe y carga de agents.json externo
├── config.rs       # Persistencia JSON atómica (cwd, shell, contexto, vista, orden)
├── context_sync.rs # Sincronización segura (JSONC/YAML/TOML + .bak) del contexto
├── detector.rs     # Detección paralela de binarios y lectura segura de versiones
├── i18n.rs         # Localización ES/EN con detección de idioma del SO
├── icons.rs        # Caché de texturas PNG embebidas e iconos personalizados
├── runner.rs       # Ejecución multiplataforma segura y código de salida
├── ui_icons.rs     # Iconografía vectorial dibujada con egui::Painter
└── updater.rs      # Comprobación remota con caché TTL, SemVer y auto-update
```

## Licencia

MIT
