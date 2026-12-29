---
name: add-agent
description: >-
  Usa esta skill cuando el usuario pida añadir un nuevo agente al catálogo integrado
  de Agent Hub o modificar las especificaciones de un agente existente (comandos de
  instalación/actualización/desinstalación, VersionSource, logotipo embebido o notas
  de contexto).
---

# Añadir o actualizar un agente en el catálogo

Sigue este procedimiento para añadir un agente de forma consistente con los tests y la arquitectura de Agent Hub.

## Pasos

1. **Añadir la entrada en `src/catalog.rs`:**
   - Usa el helper `spec(...)` dentro de `builtin_catalog()`.
   - Asegúrate de definir:
     - `id` único en minúsculas (sin espacios).
     - `name`, `description` (ES) y `description_en` (EN).
     - `category`: `AgentCategory::CodingCli`, `PersonalGateway` o `Autonomous`.
     - `binary` (y si usa varios nombres alternativos, ajusta `binaries` tras crear el `AgentSpec`).
     - `repo_url` (HTTPS) y `website_url` opcional.
     - `version_source`: `VersionSource::Npm(...)`, `VersionSource::PyPi(...)` o `VersionSource::GitHub("owner/repo")`.
     - Comandos completos y no vacíos para `install_win`, `update_win`, `uninstall_win`, `install_unix`, `update_unix` y `uninstall_unix`.
     - `launch_cmd`, `context_note` (ES) y `context_note_en` (EN).
   - Para desinstalaciones destructivas de repos clonados, verifica el origen real (similar al test `nanoclaw_uninstall_verifies_git_remote_before_deleting`).

2. **Añadir el logotipo embebido:**
   - Guarda el PNG en `assets/logos/<id>.png`.
   - Regístralo en `logo_bytes(id)` dentro de `src/icons.rs` usando `include_bytes!("../assets/logos/<id>.png")`.

3. **Evaluar integraciones opcionales:**
   - **¿Instalación nativa vs npm?** Si el agente suele instalarse como binario standalone además de npm, revisa `resolve_update_command` y `resolve_uninstall_command` en `src/runner.rs`.
   - **¿Configuración de contexto en archivo?** Usa la skill `add-context-sync`.
   - **¿Soporte MCP en archivo?** Usa la skill `add-mcp-adapter`.

4. **Actualizar documentación:**
   - Actualiza el contador y la tabla de catálogo en `README.md` (y mención en `AGENTS.md` si aplica).

5. **Validar:**
   - Ejecuta `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` y `cargo test`.
   - Verifica en particular el test `catalog_ids_are_unique_and_have_commands_and_en_descriptions`.
