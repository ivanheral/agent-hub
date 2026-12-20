# Agent Hub

Aplicación de escritorio multiplataforma en **Rust** (`eframe` / `egui`) para **detectar**, **instalar**, **actualizar** y **lanzar** agentes de IA locales desde una única interfaz, con un **slider de ventana de contexto** independiente para cada agente.

## Características

- **Detección automática en segundo plano**: comprueba `PATH` y las rutas habituales de instalación (`~/.local/bin`, `~/.hermes/bin`, `~/.cargo/bin`, `~/.opencode/bin`, `~/.bun/bin`, `~/go/bin`, `%APPDATA%\npm`, WinGet, Homebrew, etc.) e intenta obtener la versión de cada agente sin bloquear la interfaz.
- **Tres acciones por agente**:
  - **Instalar**: abre una terminal con el comando oficial de instalación según tu sistema operativo.
  - **Actualizar**: ejecuta el comando oficial de actualización (habilitado cuando el agente está instalado).
  - **Lanzar**: abre una terminal en la carpeta de trabajo configurada con el ejecutable detectado y las variables de contexto seleccionadas.
- **Slider de contexto por agente**: pasos discretos desde `4K` hasta `1M` tokens (`4K`, `8K`, `16K`, `32K`, `64K`, `128K`, `200K`, `256K`, `512K`, `1M`). Las preferencias se guardan automáticamente en la carpeta de configuración del usuario (`agent-hub/settings.json`).
- **Argumentos extra opcionales**: cada tarjeta permite añadir flags personalizados con el marcador `{context}` (por ejemplo `--max-tokens {context}`).
- **Filtros rápidos**: búsqueda por nombre/descripción, filtro por estado (`Todos`, `Instalados`, `No instalados`) y por categoría (`Coding CLI`, `Personal / Gateway`, `Autónomo`).

## Cómo funciona el slider de contexto

Al pulsar **Lanzar**, Agent Hub exporta estas variables de entorno en la terminal antes de arrancar el agente:

- `AGENT_HUB_CONTEXT_TOKENS`: valor exacto en tokens seleccionado en el slider.
- `OLLAMA_CONTEXT_LENGTH`: usado automáticamente por Ollama y los agentes conectados a modelos locales vía Ollama.
- `NUM_CTX`: convención común para scripts y wrappers locales.

Si un agente concreto acepta un flag de CLI específico para la ventana de contexto, puedes configurarlo desplegando **Args extra** e incluyendo `{context}`.

## Catálogo incluido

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

## Compilar y ejecutar

Requisitos: Rust estable (`cargo`). En Linux, `eframe` puede requerir librerías de sistema estándar (`libxcb`, `libxkbcommon`, `libssl-dev` o equivalentes de tu distro).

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

Genera `dist\AgentHub-Setup-0.1.0.exe` con el icono `assets\icon.ico` embebido tanto en el instalador como en `agent-hub.exe`.

## Estructura del proyecto

```text
src/
├── main.rs      # Punto de entrada eframe
├── app.rs       # Interfaz gráfica egui (cabecera, filtros, tarjetas, slider)
├── catalog.rs   # Catálogo de agentes, presets de contexto y comandos por SO
├── config.rs    # Persistencia JSON de preferencias y contexto por agente
├── detector.rs  # Detección de binarios y obtención de versiones
└── runner.rs    # Ejecución multiplataforma en terminal con variables de contexto
```

## Licencia

MIT
