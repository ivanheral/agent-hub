use serde_json::{Map, Value};
use std::fs;
use std::path::Path;

/// Calcula el umbral de compactación proporcional (75% de la ventana elegida).
fn compact_threshold(context_tokens: u64) -> u64 {
    ((context_tokens as f64) * 0.75).round() as u64
}

/// Sincroniza el límite de contexto elegido en el slider con el archivo de configuración
/// propio del agente (cuando existe), evitando que queden impuestos los valores fijos
/// de Strata, Basalt u Ollama (p. ej. `524288`).
///
/// Devuelve una breve descripción de la sincronización realizada si se actualizó un archivo.
pub fn sync_agent_context(agent_id: &str, context_tokens: u64) -> Result<Option<String>, String> {
    let Some(home) = dirs::home_dir() else {
        return Ok(None);
    };

    match agent_id {
        "pi" => {
            let path = home.join(".pi").join("agent").join("models.json");
            sync_if_exists(&path, |raw| update_pi_models(raw, context_tokens))
        }
        "hermes" => {
            let path = home.join(".hermes").join("config.yaml");
            sync_if_exists(&path, |raw| update_hermes_yaml(raw, context_tokens))
        }
        "opencode" => {
            let path = home.join(".config").join("opencode").join("opencode.json");
            sync_if_exists(&path, |raw| update_opencode_json(raw, context_tokens))
        }
        "codex" => {
            let path = home.join(".codex").join("config.toml");
            sync_if_exists(&path, |raw| update_codex_toml(raw, context_tokens))
        }
        "claude" => {
            let path = home.join(".claude").join("settings.json");
            sync_if_exists(&path, |raw| update_claude_json(raw, context_tokens))
        }
        "qwen" => {
            let path = home.join(".qwen").join("settings.json");
            sync_if_exists(&path, |raw| update_qwen_json(raw, context_tokens))
        }
        _ => Ok(None),
    }
}

fn sync_if_exists<F>(path: &Path, updater: F) -> Result<Option<String>, String>
where
    F: FnOnce(&str) -> Result<Option<String>, String>,
{
    if !path.is_file() {
        return Ok(None);
    }
    let raw = fs::read_to_string(path)
        .map_err(|err| format!("No se pudo leer {}: {err}", path.display()))?;
    let Some(updated) = updater(&raw)? else {
        return Ok(None);
    };
    fs::write(path, updated)
        .map_err(|err| format!("No se pudo escribir {}: {err}", path.display()))?;
    let file_name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    Ok(Some(file_name))
}

/// Actualiza `providers.*.models[].contextWindow` en `~/.pi/agent/models.json`.
fn update_pi_models(raw: &str, context_tokens: u64) -> Result<Option<String>, String> {
    let mut root: Value = serde_json::from_str(raw)
        .map_err(|err| format!("JSON inválido en models.json de Pi: {err}"))?;
    let mut changed = false;

    if let Some(providers) = root.get_mut("providers").and_then(Value::as_object_mut) {
        for provider in providers.values_mut() {
            if let Some(models) = provider.get_mut("models").and_then(Value::as_array_mut) {
                for model in models {
                    if let Some(obj) = model.as_object_mut() {
                        if obj.get("contextWindow").and_then(Value::as_u64) != Some(context_tokens)
                        {
                            obj.insert("contextWindow".into(), Value::from(context_tokens));
                            changed = true;
                        }
                        if let Some(max_tok) = obj.get("maxTokens").and_then(Value::as_u64) {
                            if max_tok > context_tokens {
                                obj.insert("maxTokens".into(), Value::from(context_tokens));
                                changed = true;
                            }
                        }
                    }
                }
            }
        }
    }

    if !changed {
        return Ok(None);
    }
    serde_json::to_string_pretty(&root)
        .map(Some)
        .map_err(|err| format!("Error serializando models.json de Pi: {err}"))
}

/// Actualiza `context_length` y `compression.threshold_tokens` en `~/.hermes/config.yaml`
/// preservando el resto del archivo tal cual.
fn update_hermes_yaml(raw: &str, context_tokens: u64) -> Result<Option<String>, String> {
    let threshold = compact_threshold(context_tokens);
    let mut changed = false;
    let mut out_lines = Vec::new();
    let newline = if raw.contains("\r\n") { "\r\n" } else { "\n" };

    for line in raw.lines() {
        let trimmed = line.trim_start();
        let indent_len = line.len() - trimmed.len();
        let indent = &line[..indent_len];

        if let Some(rest) = trimmed.strip_prefix("context_length:") {
            if rest.trim() != context_tokens.to_string() {
                changed = true;
            }
            out_lines.push(format!("{indent}context_length: {context_tokens}"));
        } else if let Some(rest) = trimmed.strip_prefix("threshold_tokens:") {
            if rest.trim() != threshold.to_string() {
                changed = true;
            }
            out_lines.push(format!("{indent}threshold_tokens: {threshold}"));
        } else {
            out_lines.push(line.to_string());
        }
    }

    if !changed {
        return Ok(None);
    }
    let mut result = out_lines.join(newline);
    if raw.ends_with('\n') {
        result.push_str(newline);
    }
    Ok(Some(result))
}

/// Actualiza `provider.*.models.*.limit.context` en `~/.config/opencode/opencode.json`.
fn update_opencode_json(raw: &str, context_tokens: u64) -> Result<Option<String>, String> {
    let mut root: Value = serde_json::from_str(raw)
        .map_err(|err| format!("JSON inválido en opencode.json: {err}"))?;
    let mut changed = false;

    if let Some(providers) = root.get_mut("provider").and_then(Value::as_object_mut) {
        for provider in providers.values_mut() {
            if let Some(models) = provider.get_mut("models").and_then(Value::as_object_mut) {
                for model in models.values_mut() {
                    if let Some(limit) = model.get_mut("limit").and_then(Value::as_object_mut) {
                        if limit.get("context").and_then(Value::as_u64) != Some(context_tokens) {
                            limit.insert("context".into(), Value::from(context_tokens));
                            changed = true;
                        }
                        if let Some(output) = limit.get("output").and_then(Value::as_u64) {
                            if output > context_tokens {
                                limit.insert("output".into(), Value::from(context_tokens));
                                changed = true;
                            }
                        }
                    }
                }
            }
        }
    }

    if !changed {
        return Ok(None);
    }
    serde_json::to_string_pretty(&root)
        .map(Some)
        .map_err(|err| format!("Error serializando opencode.json: {err}"))
}

/// Actualiza `model_context_window` y `model_auto_compact_token_limit` en `~/.codex/config.toml`
/// preservando secciones, proveedores y comentarios existentes.
fn update_codex_toml(raw: &str, context_tokens: u64) -> Result<Option<String>, String> {
    let compact = compact_threshold(context_tokens);
    let newline = if raw.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out_lines = Vec::new();
    let mut found_window = false;
    let mut found_compact = false;
    let mut in_table = false;
    let mut changed = false;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if !in_table {
                if !found_window {
                    out_lines.push(format!("model_context_window = {context_tokens}"));
                    found_window = true;
                    changed = true;
                }
                if !found_compact {
                    out_lines.push(format!("model_auto_compact_token_limit = {compact}"));
                    found_compact = true;
                    changed = true;
                }
            }
            in_table = true;
            out_lines.push(line.to_string());
            continue;
        }

        if !in_table {
            if let Some(rest) = trimmed.strip_prefix("model_context_window") {
                if rest.trim_start().starts_with('=') {
                    let expected = format!("model_context_window = {context_tokens}");
                    if trimmed != expected {
                        changed = true;
                    }
                    out_lines.push(expected);
                    found_window = true;
                    continue;
                }
            }
            if let Some(rest) = trimmed.strip_prefix("model_auto_compact_token_limit") {
                if rest.trim_start().starts_with('=') {
                    let expected = format!("model_auto_compact_token_limit = {compact}");
                    if trimmed != expected {
                        changed = true;
                    }
                    out_lines.push(expected);
                    found_compact = true;
                    continue;
                }
            }
        }

        out_lines.push(line.to_string());
    }

    if !in_table {
        if !found_window {
            out_lines.push(format!("model_context_window = {context_tokens}"));
            changed = true;
        }
        if !found_compact {
            out_lines.push(format!("model_auto_compact_token_limit = {compact}"));
            changed = true;
        }
    }

    if !changed {
        return Ok(None);
    }
    let mut result = out_lines.join(newline);
    if raw.ends_with('\n') {
        result.push_str(newline);
    }
    Ok(Some(result))
}

/// Actualiza `env.CLAUDE_CODE_MAX_CONTEXT_TOKENS` en `~/.claude/settings.json`.
fn update_claude_json(raw: &str, context_tokens: u64) -> Result<Option<String>, String> {
    let mut root: Value = serde_json::from_str(raw)
        .map_err(|err| format!("JSON inválido en settings.json de Claude: {err}"))?;
    let target = context_tokens.to_string();

    let obj = root
        .as_object_mut()
        .ok_or_else(|| "settings.json de Claude debe ser un objeto JSON.".to_string())?;
    let env_obj = obj
        .entry("env")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or_else(|| "El campo env de Claude debe ser un objeto JSON.".to_string())?;

    if env_obj
        .get("CLAUDE_CODE_MAX_CONTEXT_TOKENS")
        .and_then(Value::as_str)
        == Some(target.as_str())
    {
        return Ok(None);
    }
    env_obj.insert("CLAUDE_CODE_MAX_CONTEXT_TOKENS".into(), Value::String(target));
    serde_json::to_string_pretty(&root)
        .map(Some)
        .map_err(|err| format!("Error serializando settings.json de Claude: {err}"))
}

/// Actualiza `model.generationConfig.contextWindowSize` y los proveedores en `~/.qwen/settings.json`.
fn update_qwen_json(raw: &str, context_tokens: u64) -> Result<Option<String>, String> {
    let mut root: Value = serde_json::from_str(raw)
        .map_err(|err| format!("JSON inválido en settings.json de Qwen: {err}"))?;
    let mut changed = false;

    let obj = root
        .as_object_mut()
        .ok_or_else(|| "settings.json de Qwen debe ser un objeto JSON.".to_string())?;

    let model_obj = obj
        .entry("model")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or_else(|| "El campo model de Qwen debe ser un objeto JSON.".to_string())?;
    let gen_cfg = model_obj
        .entry("generationConfig")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or_else(|| "El campo generationConfig de Qwen debe ser un objeto JSON.".to_string())?;

    if gen_cfg.get("contextWindowSize").and_then(Value::as_u64) != Some(context_tokens) {
        gen_cfg.insert("contextWindowSize".into(), Value::from(context_tokens));
        changed = true;
    }

    if let Some(providers) = obj.get_mut("modelProviders").and_then(Value::as_object_mut) {
        for entries in providers.values_mut() {
            if let Some(arr) = entries.as_array_mut() {
                for item in arr {
                    if let Some(item_obj) = item.as_object_mut() {
                        let p_gen = item_obj
                            .entry("generationConfig")
                            .or_insert_with(|| Value::Object(Map::new()))
                            .as_object_mut();
                        if let Some(pg) = p_gen {
                            if pg.get("contextWindowSize").and_then(Value::as_u64)
                                != Some(context_tokens)
                            {
                                pg.insert("contextWindowSize".into(), Value::from(context_tokens));
                                changed = true;
                            }
                        }
                    }
                }
            }
        }
    }

    if !changed {
        return Ok(None);
    }
    serde_json::to_string_pretty(&root)
        .map(Some)
        .map_err(|err| format!("Error serializando settings.json de Qwen: {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_pi_models_context_window() {
        let input = r#"{
            "providers": {
                "basalt": {
                    "models": [
                        { "id": "m1", "contextWindow": 524288, "maxTokens": 16384 }
                    ]
                }
            }
        }"#;
        let out = update_pi_models(input, 65_536).unwrap().unwrap();
        let parsed: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            parsed["providers"]["basalt"]["models"][0]["contextWindow"],
            65_536
        );
        assert_eq!(
            parsed["providers"]["basalt"]["models"][0]["maxTokens"],
            16_384
        );
    }

    #[test]
    fn updates_hermes_yaml_preserving_structure() {
        let input = "model:\n  default: x\n  context_length: 524288\ncompression:\n  threshold_tokens: 300000\nauxiliary:\n  compression:\n    context_length: 524288\n";
        let out = update_hermes_yaml(input, 65_536).unwrap().unwrap();
        assert!(out.contains("  context_length: 65536\n"));
        assert!(out.contains("  threshold_tokens: 49152\n"));
        assert!(out.contains("    context_length: 65536\n"));
        assert!(out.contains("  default: x\n"));
    }

    #[test]
    fn updates_opencode_json_limit_context() {
        let input = r#"{
            "provider": {
                "basalt": {
                    "models": {
                        "m1": { "limit": { "context": 524288, "output": 16384 } }
                    }
                }
            }
        }"#;
        let out = update_opencode_json(input, 65_536).unwrap().unwrap();
        let parsed: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            parsed["provider"]["basalt"]["models"]["m1"]["limit"]["context"],
            65_536
        );
        assert_eq!(
            parsed["provider"]["basalt"]["models"]["m1"]["limit"]["output"],
            16_384
        );
    }

    #[test]
    fn updates_codex_toml_without_touching_sections() {
        let input = "model = \"x\"\nmodel_context_window = 524288\nmodel_auto_compact_token_limit = 400000\n\n[model_providers.basalt]\nname = \"Basalt\"\n";
        let out = update_codex_toml(input, 65_536).unwrap().unwrap();
        assert!(out.contains("model_context_window = 65536\n"));
        assert!(out.contains("model_auto_compact_token_limit = 49152\n"));
        assert!(out.contains("[model_providers.basalt]\n"));
    }

    #[test]
    fn updates_claude_and_qwen_settings() {
        let claude_in = r#"{ "env": { "CLAUDE_CODE_MAX_CONTEXT_TOKENS": "524288", "FOO": "bar" } }"#;
        let claude_out = update_claude_json(claude_in, 65_536).unwrap().unwrap();
        let cp: Value = serde_json::from_str(&claude_out).unwrap();
        assert_eq!(cp["env"]["CLAUDE_CODE_MAX_CONTEXT_TOKENS"], "65536");
        assert_eq!(cp["env"]["FOO"], "bar");

        let qwen_in = r#"{ "ui": { "autoModeAcknowledged": true } }"#;
        let qwen_out = update_qwen_json(qwen_in, 65_536).unwrap().unwrap();
        let qp: Value = serde_json::from_str(&qwen_out).unwrap();
        assert_eq!(qp["model"]["generationConfig"]["contextWindowSize"], 65_536);
        assert_eq!(qp["ui"]["autoModeAcknowledged"], true);
    }
}
