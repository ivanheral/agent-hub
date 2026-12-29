---
name: add-mcp-adapter
description: >-
  Usa esta skill cuando el usuario pida añadir o corregir el adaptador de servidores
  MCP para un agente en src/mcp_sync.rs (JSON/JSONC, TOML o YAML), incluyendo
  detección de ruta de configuración, lectura, upsert, borrado seguro y tests.
---

# Añadir un adaptador MCP en `mcp_sync.rs`

## Pasos

1. **Registrar el agente en `src/mcp_sync.rs`:**
   - Añade su `id` a `MCP_SUPPORTED_AGENT_IDS`.
   - Si necesita un esquema distinto a los existentes en `McpFormat`, añade una nueva variante; si comparte esquema (por ejemplo `StandardJson` o `GeminiJson`), reutilízalo.
   - Añade la correspondencia en `agent_format(agent_id)`.
   - Define su ruta por defecto en `mcp_config_path(agent_id)` (usa `dirs::home_dir()` y, si difiere en Windows, `dirs::config_dir()` como `resolve_goose_config_path`).

2. **Implementar parseo, upsert y remove:**
   - **JSON/JSONC:** usa `parse_json_root_or_empty` (que delega en `parse_json_or_jsonc`), preserva todas las claves ajenas y serializa con `serde_json::to_string_pretty` + `\n`.
   - **TOML / YAML:** preserva comentarios, orden y secciones no relacionadas. Apóyate en `strip_toml_comment`, `parse_toml_header` y `split_yaml_comment`.
   - Soporta los transportes `McpTransport::Stdio`, `StreamableHttp` y `Sse` (o documenta el mapeo si el formato del agente usa nombres propios como `remote`/`local`, `httpUrl`, `transport`).

3. **Garantizar seguridad:**
   - No omitas `ensure_first_time_backup(&path)` antes de modificar un archivo existente.
   - Escribe siempre mediante `AppConfig::write_atomic`.

4. **Añadir tests unitarios:**
   - Añade tests en el módulo `#[cfg(test)]` de `src/mcp_sync.rs` cubriendo:
     - Parseo de servidores `stdio` y remotos (`http`/`sse`).
     - Upsert de un servidor nuevo y actualización de uno existente sin perder otras secciones/comentarios.
     - Remove de un servidor existente y retorno `Ok(None)` cuando no existe.

5. **Actualizar documentación y validar:**
   - Añade la fila del agente en la tabla MCP de `README.md` y actualiza el contador si cambia.
   - Ejecuta `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` y `cargo test`.
