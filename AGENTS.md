# AGENTS.md — Agent Hub

Guía de contexto y convenciones para agentes de IA que trabajen en este repositorio.

## Resumen del proyecto

**Agent Hub** es un lanzador de escritorio nativo en **Rust (Edition 2024)** con **`eframe` / `egui` 0.31** (sin Electron ni WebView) para detectar, instalar, actualizar, sincronizar ventana de contexto, gestionar servidores MCP y lanzar 17 agentes de IA de programación en local.

- **Plataformas:** Windows (PowerShell + Inno Setup 6), Linux (`sh` + terminales comunes) y macOS (`osascript` / Terminal.app).
- **Idiomas de UI:** Español (`es`) e Inglés (`en`), autodetectados desde el SO en `src/i18n.rs`.
- **Idioma del repositorio:** Comentarios de código, documentación y notas en **español** (manteniendo términos técnicos en inglés cuando sea estándar).

## Mapa de arquitectura (`src/`)

| Módulo | Responsabilidad |
| --- | --- |
| `main.rs` | Punto de entrada `eframe`, carga de icono embebido (`assets/icon.png`) y restauración de tamaño de ventana. |
| `app.rs` | Estado principal `AgentHubApp`, cabecera compacta de 2 filas, rail `CTX` de 10 pasos, tarjetas y orquestación con hilos/canales (`mpsc`). |
| `theme.rs` | Paleta minimalista *Paper & Ink* (`#F5F5F2` papel, `#111110` tinta, `#D9480F` naranja técnico). |
| `ui_icons.rs` | Iconografía vectorial dibujada con `egui::Painter` (sin depender de emojis ni fuentes Unicode del SO). |
| `icons.rs` | Caché GPU de logotipos PNG embebidos (`include_bytes!`) y carga de iconos personalizados desde `agents.json`. |
| `catalog.rs` | Catálogo integrado de 17 agentes, `CONTEXT_PRESETS` (`4K`–`1M`), `VersionSource` y fusión con `agents.json` del usuario. |
| `config.rs` | Persistencia `settings.json` con escritura atómica (`tmp` + `sync_all` + `rename`) y respaldo `.corrupt.bak`. |
| `context_sync.rs` | Sincronización segura de ventana de contexto en JSON/JSONC, YAML y TOML (Pi, Hermes, OpenCode, Codex, Claude Code, Qwen) con `.agent-hub.bak`. |
| `detector.rs` | Escaneo paralelo (`std::thread::scope`) en `PATH` y rutas habituales de cada SO; caché `(ruta, args, mtime)` y lectura acotada sin deadlock de `--version`. |
| `http_cache.rs` | Cliente HTTP compartido (`OnceLock<ureq::Agent>`), `CACHE_TTL_SECS`, `USER_AGENT` y helpers genéricos de caché JSON atómica. |
| `updater.rs` | Comprobación de actualizaciones en npm, PyPI y GitHub Releases (`http_cache`, backoff de rate-limit en GitHub, volcado agrupado `flush_update_cache()` y SemVer) y auto-update de Agent Hub. |
| `runner.rs` | Generación y lanzamiento de comandos en terminal visible del SO, archivo testigo (`done_marker`), detección de binarios nativos vs npm y `-EncodedCommand` en Windows. |
| `mcp_registry.rs` | Catálogo MCP local curado (12 servidores), búsqueda en MCP Registry oficial y npm, caché TTL 15 min y helpers de sanitización/secretos. |
| `mcp_sync.rs` | Adaptadores de lectura/escritura/borrado MCP para 12 agentes (JSON/JSONC, TOML, YAML) preservando comentarios y `.agent-hub.bak`. |
| `mcp_ui.rs` | Vista de pestaña **MCPs** (Instalados / Buscar), filtros, modales de instalación/edición/manual y confirmación de borrado. |
| `i18n.rs` | Localización ES/EN compacta mediante la macro `static_str!` y helpers de formato. |

Otros directorios clave:
- `assets/logos/<id>.png`: logotipos embebidos en el binario.
- `installer/agent-hub.iss` y `installer/build-installer.ps1`: empaquetado de `dist/AgentHub-Setup-<versión>.exe` (lee la versión desde `Cargo.toml`).
- `.github/workflows/ci.yml`: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` y `cargo test` en Ubuntu y Windows.
- `.github/workflows/release.yml`: tests en Windows/Linux/macOS y build/release al subir tags `v*` o por `workflow_dispatch`.

## Reglas e invariantes obligatorias

1. **Seguridad al editar configuraciones de usuario:**
   - Usa siempre `AppConfig::write_atomic` para escribir archivos de configuración o caché.
   - Antes de modificar por primera vez un archivo de un agente externo, llama a `ensure_first_time_backup` (crea `.agent-hub.bak`).
   - Preserva comentarios y secciones no relacionadas en **JSONC**, **YAML** y **TOML** (`strip_jsonc`, `split_yaml_comment`, helpers de `mcp_sync.rs`).
   - Si un archivo externo no existe o tiene formato inválido, reporta aviso sin bloquear el lanzamiento del agente.
2. **Seguridad al ejecutar comandos en terminal:**
   - Entrecomilla rutas/argumentos con `quote_for_shell`.
   - En Windows, los scripts de terminal se codifican en UTF-16LE Base64 (`encode_powershell_command` + `-EncodedCommand`).
   - No ejecutes `npm update` / `npm uninstall` sobre instalaciones nativas standalone (ver `is_npm_global_path` y `resolve_update_command` / `resolve_uninstall_command`).
   - En operaciones destructivas (ej. `nanoclaw`), verifica antes el objetivo real (como el remoto de `.git/config`).
3. **Bilingüismo completo (ES/EN):**
   - Todo texto visible nuevo en UI debe declararse en `src/i18n.rs` (`static_str!` o método con `match self.lang`).
   - Toda entrada nueva en `catalog.rs` debe incluir `description` (ES) y `description_en` (EN), además de `context_note` / `context_note_en`.
4. **Estilo de interfaz *Paper & Ink*:**
   - Reutiliza colores desde `theme::Palette::light()` y helpers de `ui_icons.rs`. No metas colores hardcodeados sueltos ni emojis en la UI.
5. **Rendimiento y concurrencia:**
   - No bloquees el hilo de render de `egui` con I/O de red o procesos externos; usa `std::thread::spawn` + `mpsc::Receiver` y `std::thread::scope` para escaneos paralelos.
   - Reutiliza el cliente HTTP `ureq::Agent` con `OnceLock` y timeouts cortos.
   - En `detector.rs`, mantén el drenado paralelo acotado (`MAX_VERSION_OUTPUT_BYTES`) y el timeout de `probe_version` para evitar deadlocks.
6. **Compatibilidad con `settings.json` existentes:**
   - Añade `#[serde(default)]` (o `#[serde(default = "...")]`) a cualquier campo nuevo en `AppConfig` o estructuras serializadas.
7. **Dependencias mínimas:**
   - Evita añadir crates pesados o dependencias de OpenSSL (`ureq` ya usa `rustls`). Mantén la compatibilidad con `cargo test --locked`.

## Validación antes de finalizar cambios

Ejecuta siempre el equivalente a `.github/workflows/ci.yml`:

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Si modificas `Cargo.toml`, `src/catalog.rs`, `src/context_sync.rs`, `src/mcp_sync.rs` o `installer/`, añade o actualiza los tests unitarios correspondientes y revisa si `README.md` necesita reflejar el cambio.

## Skills del proyecto

- `.agents/skills/add-agent/SKILL.md`: añadir o actualizar un agente en el catálogo integrado.
- `.agents/skills/add-mcp-adapter/SKILL.md`: añadir soporte MCP para un agente en `mcp_sync.rs`.
- `.agents/skills/add-context-sync/SKILL.md`: añadir sincronización de contexto para un agente en `context_sync.rs`.
- `.agents/skills/ci-verify/SKILL.md`: ejecutar la verificación completa de CI local.
- `.agents/skills/release-agent-hub/SKILL.md`: preparar y empaquetar una nueva release (incluyendo instalador Windows).
