use crate::config::AppConfig;
use crate::i18n::{Language, Strings};
use serde_json::{Map, Value};
use std::fs;
use std::path::Path;

/// Resultado de sincronizar el contexto con el archivo de configuración propio del agente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncReport {
    pub file_name: String,
    pub clamped_output: bool,
    pub created_backup: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct UpdateResult {
    content: String,
    clamped_output: bool,
}

/// Calcula el umbral de compactación proporcional (75% de la ventana elegida).
fn compact_threshold(context_tokens: u64) -> u64 {
    ((context_tokens as f64) * 0.75).round() as u64
}

/// Resuelve la ruta de configuración de OpenCode priorizando `.json` y cayendo a `.jsonc`.
pub(crate) fn opencode_config_path(home: &Path) -> std::path::PathBuf {
    let dir = home.join(".config").join("opencode");
    let json = dir.join("opencode.json");
    let jsonc = dir.join("opencode.jsonc");
    if !json.is_file() && jsonc.is_file() {
        jsonc
    } else {
        json
    }
}

/// Sincroniza el límite de contexto elegido en el slider con el archivo de configuración
/// propio del agente (cuando existe), evitando que queden impuestos valores fijos previos.
pub fn sync_agent_context(
    agent_id: &str,
    context_tokens: u64,
    lang: Language,
) -> Result<Option<SyncReport>, String> {
    let Some(home) = dirs::home_dir() else {
        return Ok(None);
    };

    match agent_id {
        "pi" => {
            let path = home.join(".pi").join("agent").join("models.json");
            sync_if_exists(&path, lang, |raw| {
                update_pi_models(raw, context_tokens, lang)
            })
        }
        "hermes" => {
            let path = home.join(".hermes").join("config.yaml");
            sync_if_exists(&path, lang, |raw| update_hermes_yaml(raw, context_tokens))
        }
        "opencode" => {
            let path = opencode_config_path(&home);
            sync_if_exists(&path, lang, |raw| {
                update_opencode_json(raw, context_tokens, lang)
            })
        }
        "codex" => {
            let path = home.join(".codex").join("config.toml");
            sync_if_exists(&path, lang, |raw| update_codex_toml(raw, context_tokens))
        }
        "claude" => {
            let path = home.join(".claude").join("settings.json");
            sync_if_exists(&path, lang, |raw| {
                update_claude_json(raw, context_tokens, lang)
            })
        }
        "qwen" => {
            let path = home.join(".qwen").join("settings.json");
            sync_if_exists(&path, lang, |raw| {
                update_qwen_json(raw, context_tokens, lang)
            })
        }
        _ => Ok(None),
    }
}

pub(crate) fn ensure_first_time_backup(path: &Path) -> bool {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config");
    let backup_path = path.with_file_name(format!("{file_name}.agent-hub.bak"));
    if backup_path.exists() {
        return false;
    }
    fs::copy(path, backup_path).is_ok()
}

fn sync_if_exists<F>(path: &Path, lang: Language, updater: F) -> Result<Option<SyncReport>, String>
where
    F: FnOnce(&str) -> Result<Option<UpdateResult>, String>,
{
    let s = Strings::new(lang);
    if !path.is_file() {
        return Ok(None);
    }
    let raw = fs::read_to_string(path)
        .map_err(|err| s.err_read_file(&path.display().to_string(), &err.to_string()))?;
    let Some(updated) = updater(&raw)? else {
        return Ok(None);
    };
    let created_backup = ensure_first_time_backup(path);
    AppConfig::write_atomic(path, updated.content.as_bytes())
        .map_err(|err| s.err_write_file(&err))?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    Ok(Some(SyncReport {
        file_name,
        clamped_output: updated.clamped_output,
        created_backup,
    }))
}

/// Elimina comentarios `//`, `/* ... */` y comas finales (JSONC) respetando cadenas entre comillas y UTF-8.
pub fn strip_jsonc(raw: &str) -> String {
    let mut chars = raw.chars().peekable();
    let mut out = String::with_capacity(raw.len());
    let mut in_string = false;
    let mut escaped = false;

    while let Some(c) = chars.next() {
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }

        if c == '"' {
            in_string = true;
            out.push('"');
            continue;
        }

        if c == '/' {
            if let Some(&'/') = chars.peek() {
                chars.next();
                for next in chars.by_ref() {
                    if next == '\n' {
                        out.push('\n');
                        break;
                    }
                }
                continue;
            }
            if let Some(&'*') = chars.peek() {
                chars.next();
                let mut prev = '\0';
                for next in chars.by_ref() {
                    if next == '\n' {
                        out.push('\n');
                    }
                    if prev == '*' && next == '/' {
                        break;
                    }
                    prev = next;
                }
                continue;
            }
        }

        out.push(c);
    }

    // Elimina comas finales antes de `}` o `]` fuera de cadenas.
    let mut cleaned = String::with_capacity(out.len());
    let chars: Vec<char> = out.chars().collect();
    in_string = false;
    escaped = false;
    for idx in 0..chars.len() {
        let c = chars[idx];
        if in_string {
            cleaned.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        if c == '"' {
            in_string = true;
            cleaned.push(c);
            continue;
        }
        if c == ',' {
            let mut look = idx + 1;
            while look < chars.len() && chars[look].is_whitespace() {
                look += 1;
            }
            if look < chars.len() && matches!(chars[look], '}' | ']') {
                continue;
            }
        }
        cleaned.push(c);
    }

    cleaned
}

pub(crate) fn parse_json_or_jsonc(raw: &str, label: &str, lang: Language) -> Result<Value, String> {
    if let Ok(v) = serde_json::from_str::<Value>(raw) {
        return Ok(v);
    }
    let stripped = strip_jsonc(raw);
    serde_json::from_str::<Value>(&stripped)
        .map_err(|err| Strings::new(lang).err_invalid_json(label, &err.to_string()))
}

/// Actualiza `providers.*.models[].contextWindow` en `~/.pi/agent/models.json`.
fn update_pi_models(
    raw: &str,
    context_tokens: u64,
    lang: Language,
) -> Result<Option<UpdateResult>, String> {
    let mut root = parse_json_or_jsonc(raw, "models.json (Pi)", lang)?;
    let mut changed = false;
    let mut clamped_output = false;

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
                        if clamp_json_u64(obj, "maxTokens", context_tokens) {
                            changed = true;
                            clamped_output = true;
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
        .map(|content| {
            Some(UpdateResult {
                content,
                clamped_output,
            })
        })
        .map_err(|err| Strings::new(lang).err_invalid_json("models.json (Pi)", &err.to_string()))
}

/// Separa un posible comentario YAML inline (` # ...`) respetando comillas.
pub(crate) fn split_yaml_comment(value: &str) -> (&str, &str) {
    let bytes = value.as_bytes();
    let mut in_single = false;
    let mut in_double = false;
    for i in 0..bytes.len() {
        match bytes[i] {
            b'\'' if !in_double => in_single = !in_single,
            b'"' if !in_single => in_double = !in_double,
            b'#' if !in_single && !in_double && (i == 0 || bytes[i - 1].is_ascii_whitespace()) => {
                let before = value[..i].trim_end();
                let sep_start = before.len();
                return (before, &value[sep_start..]);
            }
            _ => {}
        }
    }
    (value.trim_end(), "")
}

/// Actualiza `context_length` (en `model:` o `auxiliary.*:`) y `threshold_tokens` (en `compression:`)
/// en `~/.hermes/config.yaml`, respetando secciones y preservando comentarios inline.
fn update_hermes_yaml(raw: &str, context_tokens: u64) -> Result<Option<UpdateResult>, String> {
    let threshold = compact_threshold(context_tokens);
    let mut changed = false;
    let mut out_lines = Vec::new();
    let newline = if raw.contains("\r\n") { "\r\n" } else { "\n" };

    // Pila de (indentación, nombre_de_sección)
    let mut sections: Vec<(usize, String)> = Vec::new();

    for line in raw.lines() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            out_lines.push(line.to_string());
            continue;
        }

        let indent_len = line.len() - trimmed.len();
        let indent = &line[..indent_len];

        // Desapila secciones que terminaron por menor o igual indentación.
        while let Some((sec_indent, _)) = sections.last() {
            if indent_len <= *sec_indent {
                sections.pop();
            } else {
                break;
            }
        }

        let top_section = sections.first().map(|(_, name)| name.as_str());
        let parent_section = sections.last().map(|(_, name)| name.as_str());

        if let Some(rest) = trimmed.strip_prefix("context_length:") {
            let allow = matches!(top_section, Some("model" | "auxiliary"))
                || parent_section == Some("compression");
            if allow {
                let (val_part, comment_part) = split_yaml_comment(rest);
                if val_part.trim() != context_tokens.to_string() {
                    changed = true;
                }
                out_lines.push(format!(
                    "{indent}context_length: {context_tokens}{comment_part}"
                ));
                continue;
            }
        } else if let Some(rest) = trimmed.strip_prefix("threshold_tokens:") {
            let allow = parent_section == Some("compression");
            if allow {
                let (val_part, comment_part) = split_yaml_comment(rest);
                if val_part.trim() != threshold.to_string() {
                    changed = true;
                }
                out_lines.push(format!(
                    "{indent}threshold_tokens: {threshold}{comment_part}"
                ));
                continue;
            }
        }

        // Detecta cabecera de sección YAML simple (`clave:` sin valor o seguida solo de comentario).
        if let Some((key, after_colon)) = trimmed.split_once(':') {
            let clean_key = key.trim();
            let (val_part, _) = split_yaml_comment(after_colon);
            if !clean_key.is_empty() && !clean_key.contains(' ') && val_part.trim().is_empty() {
                sections.push((indent_len, clean_key.to_string()));
            }
        }

        out_lines.push(line.to_string());
    }

    if !changed {
        return Ok(None);
    }
    let mut result = out_lines.join(newline);
    if raw.ends_with('\n') {
        result.push_str(newline);
    }
    Ok(Some(UpdateResult {
        content: result,
        clamped_output: false,
    }))
}

/// Actualiza `provider.*.models.*.limit.context` en `~/.config/opencode/opencode.json`.
fn update_opencode_json(
    raw: &str,
    context_tokens: u64,
    lang: Language,
) -> Result<Option<UpdateResult>, String> {
    let mut root = parse_json_or_jsonc(raw, "opencode.json", lang)?;
    let mut changed = false;
    let mut clamped_output = false;

    if let Some(providers) = root.get_mut("provider").and_then(Value::as_object_mut) {
        for provider in providers.values_mut() {
            if let Some(models) = provider.get_mut("models").and_then(Value::as_object_mut) {
                for model in models.values_mut() {
                    if let Some(limit) = model.get_mut("limit").and_then(Value::as_object_mut) {
                        if limit.get("context").and_then(Value::as_u64) != Some(context_tokens) {
                            limit.insert("context".into(), Value::from(context_tokens));
                            changed = true;
                        }
                        if clamp_json_u64(limit, "output", context_tokens) {
                            changed = true;
                            clamped_output = true;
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
        .map(|content| {
            Some(UpdateResult {
                content,
                clamped_output,
            })
        })
        .map_err(|err| Strings::new(lang).err_invalid_json("opencode.json", &err.to_string()))
}

/// Actualiza `model_context_window` y `model_auto_compact_token_limit` en `~/.codex/config.toml`
/// preservando secciones, proveedores y comentarios existentes.
fn update_codex_toml(raw: &str, context_tokens: u64) -> Result<Option<UpdateResult>, String> {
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
                ensure_codex_keys(
                    &mut out_lines,
                    &mut found_window,
                    &mut found_compact,
                    context_tokens,
                    compact,
                    &mut changed,
                );
            }
            in_table = true;
            out_lines.push(line.to_string());
            continue;
        }

        if !in_table
            && let Some(updated) = upsert_codex_key(
                trimmed,
                context_tokens,
                compact,
                &mut found_window,
                &mut found_compact,
                &mut changed,
            )
        {
            out_lines.push(updated);
            continue;
        }

        out_lines.push(line.to_string());
    }

    if !in_table {
        ensure_codex_keys(
            &mut out_lines,
            &mut found_window,
            &mut found_compact,
            context_tokens,
            compact,
            &mut changed,
        );
    }

    if !changed {
        return Ok(None);
    }
    let mut result = out_lines.join(newline);
    if raw.ends_with('\n') {
        result.push_str(newline);
    }
    Ok(Some(UpdateResult {
        content: result,
        clamped_output: false,
    }))
}

/// Actualiza `env.CLAUDE_CODE_MAX_CONTEXT_TOKENS` en `~/.claude/settings.json`.
fn update_claude_json(
    raw: &str,
    context_tokens: u64,
    lang: Language,
) -> Result<Option<UpdateResult>, String> {
    let mut root = parse_json_or_jsonc(raw, "settings.json (Claude)", lang)?;
    let target = context_tokens.to_string();

    let obj = root.as_object_mut().ok_or_else(|| {
        Strings::new(lang).err_invalid_json("settings.json (Claude)", "expected object")
    })?;
    let env_obj = obj
        .entry("env")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or_else(|| {
            Strings::new(lang).err_invalid_json("settings.json (Claude)", "env must be object")
        })?;

    if env_obj
        .get("CLAUDE_CODE_MAX_CONTEXT_TOKENS")
        .and_then(Value::as_str)
        == Some(target.as_str())
    {
        return Ok(None);
    }
    env_obj.insert(
        "CLAUDE_CODE_MAX_CONTEXT_TOKENS".into(),
        Value::String(target),
    );
    serde_json::to_string_pretty(&root)
        .map(|content| {
            Some(UpdateResult {
                content,
                clamped_output: false,
            })
        })
        .map_err(|err| {
            Strings::new(lang).err_invalid_json("settings.json (Claude)", &err.to_string())
        })
}

/// Actualiza `model.generationConfig.contextWindowSize` y los proveedores en `~/.qwen/settings.json`.
fn update_qwen_json(
    raw: &str,
    context_tokens: u64,
    lang: Language,
) -> Result<Option<UpdateResult>, String> {
    let mut root = parse_json_or_jsonc(raw, "settings.json (Qwen)", lang)?;
    let mut changed = false;

    let obj = root.as_object_mut().ok_or_else(|| {
        Strings::new(lang).err_invalid_json("settings.json (Qwen)", "expected object")
    })?;

    let model_obj = obj
        .entry("model")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or_else(|| {
            Strings::new(lang).err_invalid_json("settings.json (Qwen)", "model must be object")
        })?;
    let gen_cfg = model_obj
        .entry("generationConfig")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or_else(|| {
            Strings::new(lang)
                .err_invalid_json("settings.json (Qwen)", "generationConfig must be object")
        })?;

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
                        if let Some(pg) = p_gen
                            && pg.get("contextWindowSize").and_then(Value::as_u64)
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

    if !changed {
        return Ok(None);
    }
    serde_json::to_string_pretty(&root)
        .map(|content| {
            Some(UpdateResult {
                content,
                clamped_output: false,
            })
        })
        .map_err(|err| {
            Strings::new(lang).err_invalid_json("settings.json (Qwen)", &err.to_string())
        })
}

fn clamp_json_u64(obj: &mut Map<String, Value>, key: &str, max: u64) -> bool {
    if let Some(val) = obj.get(key).and_then(Value::as_u64)
        && val > max
    {
        obj.insert(key.into(), Value::from(max));
        return true;
    }
    false
}

fn upsert_codex_key(
    trimmed: &str,
    context_tokens: u64,
    compact: u64,
    found_window: &mut bool,
    found_compact: &mut bool,
    changed: &mut bool,
) -> Option<String> {
    for (key, value, flag) in [
        ("model_context_window", context_tokens, found_window),
        ("model_auto_compact_token_limit", compact, found_compact),
    ] {
        if let Some(rest) = trimmed.strip_prefix(key)
            && rest.trim_start().starts_with('=')
        {
            let expected = format!("{key} = {value}");
            if trimmed != expected {
                *changed = true;
            }
            *flag = true;
            return Some(expected);
        }
    }
    None
}

fn ensure_codex_keys(
    out_lines: &mut Vec<String>,
    found_window: &mut bool,
    found_compact: &mut bool,
    context_tokens: u64,
    compact: u64,
    changed: &mut bool,
) {
    for (key, value, flag) in [
        ("model_context_window", context_tokens, found_window),
        ("model_auto_compact_token_limit", compact, found_compact),
    ] {
        if !*flag {
            out_lines.push(format!("{key} = {value}"));
            *flag = true;
            *changed = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_jsonc_comments_and_trailing_commas() {
        let input = r#"{
            // comentario de linea con áéíóú
            "url": "https://example.com//keep",
            "label": "Configuración española 🚀",
            /* bloque
               multilinea */
            "provider": {
                "local": { "limit": { "context": 32768, }, },
            },
        }"#;
        let cleaned = strip_jsonc(input);
        let parsed: Value = serde_json::from_str(&cleaned).unwrap();
        assert_eq!(parsed["url"], "https://example.com//keep");
        assert_eq!(parsed["label"], "Configuración española 🚀");
        assert_eq!(parsed["provider"]["local"]["limit"]["context"], 32768);
    }

    #[test]
    fn updates_pi_models_context_window_and_reports_clamping() {
        let input = r#"{
            "providers": {
                "basalt": {
                    "models": [
                        { "id": "m1", "contextWindow": 524288, "maxTokens": 16384 }
                    ]
                }
            }
        }"#;
        let out = update_pi_models(input, 8_192, Language::Es)
            .unwrap()
            .unwrap();
        assert!(out.clamped_output);
        let parsed: Value = serde_json::from_str(&out.content).unwrap();
        assert_eq!(
            parsed["providers"]["basalt"]["models"][0]["contextWindow"],
            8_192
        );
        assert_eq!(
            parsed["providers"]["basalt"]["models"][0]["maxTokens"],
            8_192
        );
    }

    #[test]
    fn updates_hermes_yaml_respecting_sections_and_inline_comments() {
        let input = "model:\n  default: x\n  context_length: 524288 # principal\ncompression:\n  threshold_tokens: 300000 # umbral\nauxiliary:\n  compression:\n    context_length: 524288\ncustom_tool:\n  context_length: 12345\n  threshold_tokens: 999\n";
        let out = update_hermes_yaml(input, 65_536).unwrap().unwrap();
        assert!(
            out.content
                .contains("  context_length: 65536 # principal\n")
        );
        assert!(out.content.contains("  threshold_tokens: 49152 # umbral\n"));
        assert!(out.content.contains("    context_length: 65536\n"));
        // No debe tocar secciones no relacionadas.
        assert!(out.content.contains("  context_length: 12345\n"));
        assert!(out.content.contains("  threshold_tokens: 999\n"));
    }

    #[test]
    fn updates_opencode_jsonc_limit_context() {
        let input = r#"{
            // OpenCode config
            "provider": {
                "basalt": {
                    "models": {
                        "m1": { "limit": { "context": 524288, "output": 16384, } }
                    }
                }
            }
        }"#;
        let out = update_opencode_json(input, 65_536, Language::En)
            .unwrap()
            .unwrap();
        assert!(!out.clamped_output);
        let parsed: Value = serde_json::from_str(&out.content).unwrap();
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
        assert!(out.content.contains("model_context_window = 65536\n"));
        assert!(
            out.content
                .contains("model_auto_compact_token_limit = 49152\n")
        );
        assert!(out.content.contains("[model_providers.basalt]\n"));
    }

    #[test]
    fn updates_claude_and_qwen_settings() {
        let claude_in =
            r#"{ "env": { "CLAUDE_CODE_MAX_CONTEXT_TOKENS": "524288", "FOO": "bar" } }"#;
        let claude_out = update_claude_json(claude_in, 65_536, Language::Es)
            .unwrap()
            .unwrap();
        let cp: Value = serde_json::from_str(&claude_out.content).unwrap();
        assert_eq!(cp["env"]["CLAUDE_CODE_MAX_CONTEXT_TOKENS"], "65536");
        assert_eq!(cp["env"]["FOO"], "bar");

        let qwen_in = r#"{ "ui": { "autoModeAcknowledged": true } }"#;
        let qwen_out = update_qwen_json(qwen_in, 65_536, Language::Es)
            .unwrap()
            .unwrap();
        let qp: Value = serde_json::from_str(&qwen_out.content).unwrap();
        assert_eq!(qp["model"]["generationConfig"]["contextWindowSize"], 65_536);
        assert_eq!(qp["ui"]["autoModeAcknowledged"], true);
    }
}
