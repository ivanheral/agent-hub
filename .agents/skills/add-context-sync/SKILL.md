---
name: add-context-sync
description: >-
  Usa esta skill cuando el usuario pida añadir o modificar la sincronización
  automática de la ventana de contexto (slider global CTX) con el archivo de
  configuración de un agente en src/context_sync.rs.
---

# Añadir sincronización de contexto en `context_sync.rs`

## Pasos

1. **Verificar el archivo y claves del agente:**
   - Confirma la ruta relativa al `home` del usuario y el formato (JSON/JSONC, YAML o TOML).
   - Identifica el campo de ventana de contexto y si existe un campo de compactación automática (normalmente calculado con `compact_threshold(context_tokens)` al 75%) o de salida máxima (`maxTokens` / `output`, que debe ajustarse con `clamp_json_u64` si supera `context_tokens`).

2. **Añadir la rama en `sync_agent_context` (`src/context_sync.rs`):**
   - Usa `sync_if_exists(&path, lang, |raw| ...)`, que ya gestiona:
     - No crear archivos que no existan.
     - Crear `.agent-hub.bak` la primera vez.
     - Escritura atómica con `AppConfig::write_atomic`.
     - Devolver `SyncReport` con `file_name`, `clamped_output` y `created_backup`.
   - En la función updater, devuelve `Ok(None)` si el valor ya coincide (evita reescrituras y backups innecesarios).
   - Para JSON/JSONC usa `parse_json_or_jsonc`. Para YAML usa `split_yaml_comment` y respeta la pila de secciones/indentación. Para TOML preserva todas las tablas y comentarios.

3. **Actualizar textos y notas:**
   - Actualiza `context_note` y `context_note_en` del agente en `src/catalog.rs`.
   - Si cambia la lista de agentes sincronizados, actualiza el tooltip `tip_ctx_slider` en `src/i18n.rs` y la tabla en `README.md`.

4. **Añadir tests unitarios:**
   - En `src/context_sync.rs`, verifica:
     - Actualización correcta de los campos objetivo.
     - Preservación de comentarios y claves/secciones no relacionadas.
     - Clamping de salida cuando corresponda.
     - Que devuelve `Ok(None)` cuando no hay cambios.

5. **Validar:**
   - Ejecuta `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` y `cargo test`.
