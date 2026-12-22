use crate::config::AppConfig;
use crate::context_sync::{ensure_first_time_backup, parse_json_or_jsonc};
use crate::i18n::{Language, Strings};
use crate::mcp_registry::{McpServerConfig, McpTransport};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;

/// Agentes del catálogo con configuración de MCP en archivo soportada por Agent Hub.
pub const MCP_SUPPORTED_AGENT_IDS: &[&str] = &[
    "claude", "codex", "gemini", "qwen", "opencode", "pi", "hermes", "goose", "crush", "kimi",
    "vibe", "nanobot",
];

/// Resultado de inspeccionar los MCPs configurados para un agente.
#[derive(Debug, Clone)]
pub struct AgentMcpReport {
    pub agent_id: String,
    pub config_path: PathBuf,
    pub exists: bool,
    pub servers: Vec<McpServerConfig>,
    pub error: Option<String>,
}

pub fn supports_mcp(agent_id: &str) -> bool {
    MCP_SUPPORTED_AGENT_IDS.contains(&agent_id)
}

#[derive(Debug, Clone, Copy)]
enum McpFormat {
    /// `{ "mcpServers": { "<id>": { "type": "stdio|http|sse", "command", "args", "env" | "url", "headers" } } }`
    ClaudeJson,
    /// `{ "mcpServers": { "<id>": { "command", "args", "env" | "httpUrl"|"url", "headers" } } }`
    GeminiJson,
    /// `{ "mcpServers": { "<id>": { "command", "args", "env" | "url", "headers" } } }`
    StandardJson,
    /// `{ "mcpServers": { "<id>": { "transport": "stdio|http|sse", ... } } }`
    KimiJson,
    /// `{ "tools": { "mcpServers": { "<id>": { ... } } } }`
    NanobotJson,
    /// `{ "mcp": { "<id>": ... } }` o `{ "mcp": { "servers": { "<id>": ... } } }`
    OpenCodeJson,
    /// `{ "mcp": { "<id>": { "type": "stdio|http|sse", ... } } }`
    CrushJson,
    /// `[mcp_servers.<id>]`
    CodexToml,
    /// `[[mcp_servers]]` con `name = "<id>"`
    VibeToml,
    /// `mcp_servers:` en YAML
    HermesYaml,
    /// `extensions:` en YAML
    GooseYaml,
}

fn agent_format(agent_id: &str) -> Option<McpFormat> {
    match agent_id {
        "claude" => Some(McpFormat::ClaudeJson),
        "codex" => Some(McpFormat::CodexToml),
        "gemini" | "qwen" => Some(McpFormat::GeminiJson),
        "opencode" => Some(McpFormat::OpenCodeJson),
        "pi" => Some(McpFormat::StandardJson),
        "hermes" => Some(McpFormat::HermesYaml),
        "goose" => Some(McpFormat::GooseYaml),
        "crush" => Some(McpFormat::CrushJson),
        "kimi" => Some(McpFormat::KimiJson),
        "vibe" => Some(McpFormat::VibeToml),
        "nanobot" => Some(McpFormat::NanobotJson),
        _ => None,
    }
}

/// Devuelve la ruta de configuración MCP principal para un agente compatible.
pub fn mcp_config_path(agent_id: &str) -> Option<PathBuf> {
    let home = dirs::home_dir()?;
    let path = match agent_id {
        "claude" => home.join(".claude.json"),
        "codex" => home.join(".codex").join("config.toml"),
        "gemini" => home.join(".gemini").join("settings.json"),
        "qwen" => home.join(".qwen").join("settings.json"),
        "opencode" => {
            let dir = home.join(".config").join("opencode");
            let json = dir.join("opencode.json");
            let jsonc = dir.join("opencode.jsonc");
            if !json.is_file() && jsonc.is_file() {
                jsonc
            } else {
                json
            }
        }
        "pi" => home.join(".pi").join("agent").join("mcp.json"),
        "hermes" => home.join(".hermes").join("config.yaml"),
        "goose" => resolve_goose_config_path(&home),
        "crush" => home.join(".config").join("crush").join("crush.json"),
        "kimi" => home.join(".kimi-code").join("mcp.json"),
        "vibe" => home.join(".vibe").join("config.toml"),
        "nanobot" => home.join(".nanobot").join("config.json"),
        _ => return None,
    };
    Some(path)
}

fn resolve_goose_config_path(home: &Path) -> PathBuf {
    let unix_path = home.join(".config").join("goose").join("config.yaml");
    #[cfg(windows)]
    {
        if let Some(appdata) = dirs::config_dir() {
            let win_path = appdata
                .join("Block")
                .join("goose")
                .join("config")
                .join("config.yaml");
            if win_path.is_file() || !unix_path.is_file() {
                return win_path;
            }
        }
    }
    unix_path
}

/// Escanea en paralelo los archivos MCP de todos los agentes indicados.
pub fn scan_all_mcps(agent_ids: &[String], lang: Language) -> Vec<AgentMcpReport> {
    let targets: Vec<String> = agent_ids
        .iter()
        .filter(|id| supports_mcp(id))
        .cloned()
        .collect();
    if targets.is_empty() {
        return Vec::new();
    }
    thread::scope(|scope| {
        let handles: Vec<_> = targets
            .iter()
            .map(|id| scope.spawn(move || read_agent_mcps(id, lang)))
            .collect();
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    })
}

/// Lee los servidores MCP configurados en el archivo propio de un agente.
pub fn read_agent_mcps(agent_id: &str, lang: Language) -> AgentMcpReport {
    let (Some(format), Some(path)) = (agent_format(agent_id), mcp_config_path(agent_id)) else {
        return AgentMcpReport {
            agent_id: agent_id.to_string(),
            config_path: PathBuf::new(),
            exists: false,
            servers: Vec::new(),
            error: Some("unsupported agent".to_string()),
        };
    };

    if !path.is_file() {
        return AgentMcpReport {
            agent_id: agent_id.to_string(),
            config_path: path,
            exists: false,
            servers: Vec::new(),
            error: None,
        };
    }

    let raw = match fs::read_to_string(&path) {
        Ok(r) => r,
        Err(err) => {
            return AgentMcpReport {
                agent_id: agent_id.to_string(),
                config_path: path,
                exists: true,
                servers: Vec::new(),
                error: Some(err.to_string()),
            };
        }
    };

    let label = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(agent_id);
    match parse_mcps_for_format(format, &raw, label, lang) {
        Ok(servers) => AgentMcpReport {
            agent_id: agent_id.to_string(),
            config_path: path,
            exists: true,
            servers,
            error: None,
        },
        Err(err) => AgentMcpReport {
            agent_id: agent_id.to_string(),
            config_path: path,
            exists: true,
            servers: Vec::new(),
            error: Some(err),
        },
    }
}

/// Inserta o actualiza un servidor MCP en el archivo de configuración del agente.
pub fn upsert_agent_mcp(
    agent_id: &str,
    server: &McpServerConfig,
    lang: Language,
) -> Result<PathBuf, String> {
    let s = Strings::new(lang);
    let (Some(format), Some(path)) = (agent_format(agent_id), mcp_config_path(agent_id)) else {
        return Err(format!("Unsupported MCP agent: {agent_id}"));
    };
    let existing = if path.is_file() {
        fs::read_to_string(&path)
            .map_err(|err| s.err_read_file(&path.display().to_string(), &err.to_string()))?
    } else {
        String::new()
    };
    let label = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(agent_id);
    let updated = upsert_mcps_for_format(format, &existing, server, label, lang)?;
    if path.is_file() {
        let _ = ensure_first_time_backup(&path);
    }
    AppConfig::write_atomic(&path, updated.as_bytes()).map_err(|err| s.err_write_file(&err))?;
    Ok(path)
}

/// Elimina un servidor MCP del archivo de configuración del agente.
pub fn remove_agent_mcp(agent_id: &str, server_name: &str, lang: Language) -> Result<bool, String> {
    let s = Strings::new(lang);
    let (Some(format), Some(path)) = (agent_format(agent_id), mcp_config_path(agent_id)) else {
        return Err(format!("Unsupported MCP agent: {agent_id}"));
    };
    if !path.is_file() {
        return Ok(false);
    }
    let existing = fs::read_to_string(&path)
        .map_err(|err| s.err_read_file(&path.display().to_string(), &err.to_string()))?;
    let label = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(agent_id);
    let Some(updated) = remove_mcps_for_format(format, &existing, server_name, label, lang)? else {
        return Ok(false);
    };
    let _ = ensure_first_time_backup(&path);
    AppConfig::write_atomic(&path, updated.as_bytes()).map_err(|err| s.err_write_file(&err))?;
    Ok(true)
}

fn parse_mcps_for_format(
    format: McpFormat,
    raw: &str,
    label: &str,
    lang: Language,
) -> Result<Vec<McpServerConfig>, String> {
    if raw.trim().is_empty() {
        return Ok(Vec::new());
    }
    match format {
        McpFormat::ClaudeJson
        | McpFormat::GeminiJson
        | McpFormat::StandardJson
        | McpFormat::KimiJson
        | McpFormat::NanobotJson
        | McpFormat::OpenCodeJson
        | McpFormat::CrushJson => parse_json_mcps(format, raw, label, lang),
        McpFormat::CodexToml => Ok(parse_codex_toml_mcps(raw)),
        McpFormat::VibeToml => Ok(parse_vibe_toml_mcps(raw)),
        McpFormat::HermesYaml => Ok(parse_yaml_mcps(raw, "mcp_servers", false)),
        McpFormat::GooseYaml => Ok(parse_yaml_mcps(raw, "extensions", true)),
    }
}

fn upsert_mcps_for_format(
    format: McpFormat,
    raw: &str,
    server: &McpServerConfig,
    label: &str,
    lang: Language,
) -> Result<String, String> {
    match format {
        McpFormat::ClaudeJson
        | McpFormat::GeminiJson
        | McpFormat::StandardJson
        | McpFormat::KimiJson
        | McpFormat::NanobotJson
        | McpFormat::OpenCodeJson
        | McpFormat::CrushJson => upsert_json_mcp(format, raw, server, label, lang),
        McpFormat::CodexToml => Ok(upsert_codex_toml_mcp(raw, server)),
        McpFormat::VibeToml => Ok(upsert_vibe_toml_mcp(raw, server)),
        McpFormat::HermesYaml => Ok(upsert_yaml_mcp(raw, "mcp_servers", server, false)),
        McpFormat::GooseYaml => Ok(upsert_yaml_mcp(raw, "extensions", server, true)),
    }
}

fn remove_mcps_for_format(
    format: McpFormat,
    raw: &str,
    name: &str,
    label: &str,
    lang: Language,
) -> Result<Option<String>, String> {
    match format {
        McpFormat::ClaudeJson
        | McpFormat::GeminiJson
        | McpFormat::StandardJson
        | McpFormat::KimiJson
        | McpFormat::NanobotJson
        | McpFormat::OpenCodeJson
        | McpFormat::CrushJson => remove_json_mcp(format, raw, name, label, lang),
        McpFormat::CodexToml => Ok(remove_codex_toml_mcp(raw, name)),
        McpFormat::VibeToml => Ok(remove_vibe_toml_mcp(raw, name)),
        McpFormat::HermesYaml => Ok(remove_yaml_mcp(raw, "mcp_servers", name)),
        McpFormat::GooseYaml => Ok(remove_yaml_mcp(raw, "extensions", name)),
    }
}

// ============================================================================
// Adaptadores JSON / JSONC
// ============================================================================

fn parse_json_root_or_empty(raw: &str, label: &str, lang: Language) -> Result<Value, String> {
    if raw.trim().is_empty() {
        return Ok(Value::Object(Map::new()));
    }
    let val = parse_json_or_jsonc(raw, label, lang)?;
    if val.is_object() {
        Ok(val)
    } else {
        Err(Strings::new(lang).err_invalid_json(label, "expected object"))
    }
}

fn json_servers_map_ref(format: McpFormat, root: &Value) -> Option<&Map<String, Value>> {
    match format {
        McpFormat::NanobotJson => root
            .get("tools")
            .and_then(|t| t.get("mcpServers"))
            .and_then(Value::as_object),
        McpFormat::OpenCodeJson => {
            let mcp = root.get("mcp").and_then(Value::as_object)?;
            if let Some(servers) = mcp.get("servers").and_then(Value::as_object) {
                Some(servers)
            } else {
                Some(mcp)
            }
        }
        McpFormat::CrushJson => root.get("mcp").and_then(Value::as_object),
        _ => root.get("mcpServers").and_then(Value::as_object),
    }
}

fn json_servers_map_mut<'a>(
    format: McpFormat,
    root: &'a mut Value,
    label: &str,
    lang: Language,
) -> Result<(&'a mut Map<String, Value>, bool), String> {
    let obj = root
        .as_object_mut()
        .ok_or_else(|| Strings::new(lang).err_invalid_json(label, "expected object"))?;
    match format {
        McpFormat::NanobotJson => {
            let tools = obj
                .entry("tools")
                .or_insert_with(|| Value::Object(Map::new()))
                .as_object_mut()
                .ok_or_else(|| {
                    Strings::new(lang).err_invalid_json(label, "tools must be object")
                })?;
            let map = tools
                .entry("mcpServers")
                .or_insert_with(|| Value::Object(Map::new()))
                .as_object_mut()
                .ok_or_else(|| {
                    Strings::new(lang).err_invalid_json(label, "tools.mcpServers must be object")
                })?;
            Ok((map, false))
        }
        McpFormat::OpenCodeJson => {
            let mcp = obj
                .entry("mcp")
                .or_insert_with(|| Value::Object(Map::new()))
                .as_object_mut()
                .ok_or_else(|| Strings::new(lang).err_invalid_json(label, "mcp must be object"))?;
            let is_v2 = mcp.get("servers").is_some_and(Value::is_object);
            if is_v2 {
                let servers = mcp
                    .get_mut("servers")
                    .and_then(Value::as_object_mut)
                    .ok_or_else(|| {
                        Strings::new(lang).err_invalid_json(label, "mcp.servers must be object")
                    })?;
                Ok((servers, true))
            } else {
                Ok((mcp, false))
            }
        }
        McpFormat::CrushJson => {
            let map = obj
                .entry("mcp")
                .or_insert_with(|| Value::Object(Map::new()))
                .as_object_mut()
                .ok_or_else(|| Strings::new(lang).err_invalid_json(label, "mcp must be object"))?;
            Ok((map, false))
        }
        _ => {
            let map = obj
                .entry("mcpServers")
                .or_insert_with(|| Value::Object(Map::new()))
                .as_object_mut()
                .ok_or_else(|| {
                    Strings::new(lang).err_invalid_json(label, "mcpServers must be object")
                })?;
            Ok((map, false))
        }
    }
}

fn json_to_string_map(val: Option<&Value>) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Some(obj) = val.and_then(Value::as_object) {
        for (k, v) in obj {
            let s = match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            map.insert(k.clone(), s);
        }
    }
    map
}

fn json_to_string_vec(val: Option<&Value>) -> Vec<String> {
    val.and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|v| match v {
                    Value::String(s) => Some(s.clone()),
                    Value::Number(n) => Some(n.to_string()),
                    Value::Bool(b) => Some(b.to_string()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn string_map_to_json(map: &BTreeMap<String, String>) -> Value {
    let mut out = Map::new();
    for (k, v) in map {
        if !k.trim().is_empty() {
            out.insert(k.clone(), Value::String(v.clone()));
        }
    }
    Value::Object(out)
}

fn parse_json_mcps(
    format: McpFormat,
    raw: &str,
    label: &str,
    lang: Language,
) -> Result<Vec<McpServerConfig>, String> {
    let root = parse_json_root_or_empty(raw, label, lang)?;
    let Some(map) = json_servers_map_ref(format, &root) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for (name, entry) in map {
        let Some(obj) = entry.as_object() else {
            continue;
        };
        if matches!(format, McpFormat::OpenCodeJson)
            && !(obj.contains_key("command") || obj.contains_key("url") || obj.contains_key("type"))
        {
            continue;
        }
        let server = match format {
            McpFormat::OpenCodeJson => {
                let raw_type = obj.get("type").and_then(Value::as_str).unwrap_or("");
                let enabled = if let Some(d) = obj.get("disabled").and_then(Value::as_bool) {
                    !d
                } else {
                    obj.get("enabled").and_then(Value::as_bool).unwrap_or(true)
                };
                if raw_type == "remote" || obj.contains_key("url") {
                    McpServerConfig {
                        name: name.clone(),
                        transport: McpTransport::StreamableHttp,
                        command: String::new(),
                        args: Vec::new(),
                        env: BTreeMap::new(),
                        url: obj
                            .get("url")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                        headers: json_to_string_map(obj.get("headers")),
                        enabled,
                    }
                } else {
                    let parts = match obj.get("command") {
                        Some(Value::Array(_)) => json_to_string_vec(obj.get("command")),
                        Some(Value::String(s)) => {
                            let mut v = vec![s.clone()];
                            v.extend(json_to_string_vec(obj.get("args")));
                            v
                        }
                        _ => Vec::new(),
                    };
                    let (command, args) = if let Some((first, rest)) = parts.split_first() {
                        (first.clone(), rest.to_vec())
                    } else {
                        (String::new(), Vec::new())
                    };
                    let env = json_to_string_map(obj.get("environment").or_else(|| obj.get("env")));
                    McpServerConfig {
                        name: name.clone(),
                        transport: McpTransport::Stdio,
                        command,
                        args,
                        env,
                        url: String::new(),
                        headers: BTreeMap::new(),
                        enabled,
                    }
                }
            }
            _ => {
                let http_url = obj.get("httpUrl").and_then(Value::as_str);
                let url = obj.get("url").and_then(Value::as_str);
                let raw_type = obj
                    .get("type")
                    .or_else(|| obj.get("transport"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let is_remote = http_url.is_some()
                    || url.is_some()
                    || raw_type.contains("http")
                    || raw_type.contains("sse");
                let transport = if !is_remote {
                    McpTransport::Stdio
                } else if raw_type.contains("sse")
                    || (http_url.is_none()
                        && matches!(format, McpFormat::GeminiJson)
                        && url.is_some())
                {
                    McpTransport::Sse
                } else {
                    McpTransport::StreamableHttp
                };
                McpServerConfig {
                    name: name.clone(),
                    transport,
                    command: obj
                        .get("command")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    args: json_to_string_vec(obj.get("args")),
                    env: json_to_string_map(obj.get("env")),
                    url: http_url.or(url).unwrap_or("").to_string(),
                    headers: json_to_string_map(obj.get("headers")),
                    enabled: obj.get("enabled").and_then(Value::as_bool).unwrap_or(true),
                }
            }
        };
        out.push(server);
    }
    out.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
    });
    Ok(out)
}

fn build_json_entry(format: McpFormat, server: &McpServerConfig, opencode_v2: bool) -> Value {
    let mut obj = Map::new();
    match format {
        McpFormat::OpenCodeJson => {
            if server.transport.is_remote() {
                obj.insert("type".into(), Value::String("remote".into()));
                obj.insert("url".into(), Value::String(server.url.clone()));
                if !server.headers.is_empty() {
                    obj.insert("headers".into(), string_map_to_json(&server.headers));
                }
            } else {
                let mut cmd_arr = vec![Value::String(server.command.clone())];
                cmd_arr.extend(server.args.iter().cloned().map(Value::String));
                obj.insert("type".into(), Value::String("local".into()));
                obj.insert("command".into(), Value::Array(cmd_arr));
                if !server.env.is_empty() {
                    obj.insert("environment".into(), string_map_to_json(&server.env));
                }
            }
            if opencode_v2 {
                obj.insert("disabled".into(), Value::Bool(!server.enabled));
            } else {
                obj.insert("enabled".into(), Value::Bool(server.enabled));
            }
        }
        McpFormat::ClaudeJson | McpFormat::CrushJson => {
            let t = match server.transport {
                McpTransport::Stdio => "stdio",
                McpTransport::StreamableHttp => "http",
                McpTransport::Sse => "sse",
            };
            obj.insert("type".into(), Value::String(t.into()));
            fill_standard_json_fields(&mut obj, server, false);
        }
        McpFormat::KimiJson => {
            let t = match server.transport {
                McpTransport::Stdio => "stdio",
                McpTransport::StreamableHttp => "http",
                McpTransport::Sse => "sse",
            };
            obj.insert("transport".into(), Value::String(t.into()));
            fill_standard_json_fields(&mut obj, server, false);
        }
        McpFormat::GeminiJson => {
            fill_standard_json_fields(&mut obj, server, true);
        }
        _ => {
            fill_standard_json_fields(&mut obj, server, false);
        }
    }
    Value::Object(obj)
}

fn fill_standard_json_fields(
    obj: &mut Map<String, Value>,
    server: &McpServerConfig,
    use_http_url_for_streamable: bool,
) {
    if server.transport.is_remote() {
        let key = if use_http_url_for_streamable && server.transport == McpTransport::StreamableHttp
        {
            "httpUrl"
        } else {
            "url"
        };
        obj.insert(key.into(), Value::String(server.url.clone()));
        if !server.headers.is_empty() {
            obj.insert("headers".into(), string_map_to_json(&server.headers));
        }
    } else {
        obj.insert("command".into(), Value::String(server.command.clone()));
        obj.insert(
            "args".into(),
            Value::Array(server.args.iter().cloned().map(Value::String).collect()),
        );
        if !server.env.is_empty() {
            obj.insert("env".into(), string_map_to_json(&server.env));
        }
    }
}

fn upsert_json_mcp(
    format: McpFormat,
    raw: &str,
    server: &McpServerConfig,
    label: &str,
    lang: Language,
) -> Result<String, String> {
    let mut root = parse_json_root_or_empty(raw, label, lang)?;
    let (map, opencode_v2) = json_servers_map_mut(format, &mut root, label, lang)?;
    map.insert(
        server.name.clone(),
        build_json_entry(format, server, opencode_v2),
    );
    serde_json::to_string_pretty(&root)
        .map(|mut s| {
            s.push('\n');
            s
        })
        .map_err(|err| Strings::new(lang).err_invalid_json(label, &err.to_string()))
}

fn remove_json_mcp(
    format: McpFormat,
    raw: &str,
    name: &str,
    label: &str,
    lang: Language,
) -> Result<Option<String>, String> {
    let mut root = parse_json_root_or_empty(raw, label, lang)?;
    let (map, _) = json_servers_map_mut(format, &mut root, label, lang)?;
    if map.remove(name).is_none() {
        return Ok(None);
    }
    serde_json::to_string_pretty(&root)
        .map(|mut s| {
            s.push('\n');
            Some(s)
        })
        .map_err(|err| Strings::new(lang).err_invalid_json(label, &err.to_string()))
}

// ============================================================================
// Helpers TOML (preservan comentarios y secciones no relacionadas)
// ============================================================================

fn strip_toml_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut in_double = false;
    let mut in_single = false;
    let mut escaped = false;
    for i in 0..bytes.len() {
        let b = bytes[i];
        if in_double {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_double = false;
            }
        } else if in_single {
            if b == b'\'' {
                in_single = false;
            }
        } else {
            match b {
                b'"' => in_double = true,
                b'\'' => in_single = true,
                b'#' => return &line[..i],
                _ => {}
            }
        }
    }
    line
}

fn parse_toml_header(trimmed: &str) -> Option<(bool, Vec<String>)> {
    let (is_array, inner) = if let Some(rest) = trimmed
        .strip_prefix("[[")
        .and_then(|s| s.strip_suffix("]]"))
    {
        (true, rest.trim())
    } else {
        let rest = trimmed
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))?;
        (false, rest.trim())
    };
    if inner.is_empty() {
        return None;
    }

    let mut parts = Vec::new();
    let mut chars = inner.chars().peekable();
    while chars.peek().is_some() {
        while chars.peek().is_some_and(|c| c.is_whitespace()) {
            chars.next();
        }
        let seg = match chars.peek() {
            Some('"') => {
                chars.next();
                let mut s = String::new();
                while let Some(c) = chars.next() {
                    if c == '"' {
                        break;
                    }
                    if c == '\\' {
                        if let Some(esc) = chars.next() {
                            s.push(esc);
                        }
                    } else {
                        s.push(c);
                    }
                }
                s
            }
            Some('\'') => {
                chars.next();
                let mut s = String::new();
                for c in chars.by_ref() {
                    if c == '\'' {
                        break;
                    }
                    s.push(c);
                }
                s
            }
            Some(_) => {
                let mut s = String::new();
                while let Some(&c) = chars.peek() {
                    if c == '.' {
                        break;
                    }
                    s.push(chars.next().unwrap());
                }
                s.trim().to_string()
            }
            None => break,
        };
        if !seg.is_empty() {
            parts.push(seg);
        }
        while chars.peek().is_some_and(|c| c.is_whitespace()) {
            chars.next();
        }
        if chars.peek() == Some(&'.') {
            chars.next();
        }
    }
    (!parts.is_empty()).then_some((is_array, parts))
}

fn parse_toml_key_value(line: &str) -> Option<(String, String)> {
    let clean = strip_toml_comment(line).trim();
    if clean.is_empty() {
        return None;
    }
    let bytes = clean.as_bytes();
    let mut in_double = false;
    let mut in_single = false;
    let mut escaped = false;
    let mut eq_idx = None;
    for (i, &b) in bytes.iter().enumerate() {
        if in_double {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_double = false;
            }
        } else if in_single {
            if b == b'\'' {
                in_single = false;
            }
        } else if b == b'"' {
            in_double = true;
        } else if b == b'\'' {
            in_single = true;
        } else if b == b'=' {
            eq_idx = Some(i);
            break;
        }
    }
    let idx = eq_idx?;
    let raw_key = clean[..idx].trim();
    let key = unquote_toml_string(raw_key);
    let val = clean[idx + 1..].trim().to_string();
    (!key.is_empty()).then_some((key, val))
}

fn unquote_toml_string(raw: &str) -> String {
    let s = raw.trim();
    if let Some(inner) = s.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('\\') => out.push('\\'),
                    Some('"') => out.push('"'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => out.push('\\'),
                }
            } else {
                out.push(c);
            }
        }
        return out;
    }
    if let Some(inner) = s.strip_prefix('\'').and_then(|x| x.strip_suffix('\'')) {
        return inner.to_string();
    }
    s.to_string()
}

fn parse_toml_string_array(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    let inner = trimmed
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(trimmed);
    split_top_level(inner, ',')
        .into_iter()
        .filter(|s| !s.trim().is_empty())
        .map(|s| unquote_toml_string(&s))
        .collect()
}

fn parse_toml_inline_table(raw: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let trimmed = raw.trim();
    let Some(inner) = trimmed.strip_prefix('{').and_then(|s| s.strip_suffix('}')) else {
        return map;
    };
    for pair in split_top_level(inner, ',') {
        if let Some((k, v)) = parse_toml_key_value(&pair) {
            map.insert(k, unquote_toml_string(&v));
        }
    }
    map
}

fn split_top_level(input: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_double = false;
    let mut in_single = false;
    let mut escaped = false;
    let mut depth = 0i32;

    for ch in input.chars() {
        if in_double {
            cur.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_double = false;
            }
            continue;
        }
        if in_single {
            cur.push(ch);
            if ch == '\'' {
                in_single = false;
            }
            continue;
        }
        match ch {
            '"' => {
                in_double = true;
                cur.push(ch);
            }
            '\'' => {
                in_single = true;
                cur.push(ch);
            }
            '[' | '{' => {
                depth += 1;
                cur.push(ch);
            }
            ']' | '}' => {
                depth = (depth - 1).max(0);
                cur.push(ch);
            }
            c if c == sep && depth == 0 => {
                out.push(std::mem::take(&mut cur));
            }
            _ => cur.push(ch),
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

fn format_toml_key(key: &str) -> String {
    if !key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        key.to_string()
    } else {
        format_toml_string(key)
    }
}

fn format_toml_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

fn collect_toml_kv_lines(lines: &[&str]) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let stripped = strip_toml_comment(lines[i]).trim();
        if stripped.is_empty() {
            i += 1;
            continue;
        }
        if let Some((key, mut val)) = parse_toml_key_value(stripped) {
            // Reúne arrays multilínea `[ ... ]` o inline tables `{ ... }`.
            while (val.starts_with('[') && !val.ends_with(']'))
                || (val.starts_with('{') && !val.ends_with('}'))
            {
                i += 1;
                if i >= lines.len() {
                    break;
                }
                let next_part = strip_toml_comment(lines[i]).trim();
                if !next_part.is_empty() {
                    val.push(' ');
                    val.push_str(next_part);
                }
            }
            pairs.push((key, val));
        }
        i += 1;
    }
    pairs
}

// ---------- Codex TOML (`[mcp_servers.<id>]`) ----------

fn parse_codex_toml_mcps(raw: &str) -> Vec<McpServerConfig> {
    let mut servers: BTreeMap<String, McpServerConfig> = BTreeMap::new();
    let mut current_target: Option<(String, Option<String>)> = None;
    let mut block_lines: Vec<&str> = Vec::new();

    let flush = |target: &Option<(String, Option<String>)>,
                 buf: &mut Vec<&str>,
                 servers: &mut BTreeMap<String, McpServerConfig>| {
        let Some((name, sub)) = target else {
            buf.clear();
            return;
        };
        let kvs = collect_toml_kv_lines(buf);
        buf.clear();
        let entry = servers
            .entry(name.clone())
            .or_insert_with(|| McpServerConfig {
                name: name.clone(),
                command: String::new(),
                ..McpServerConfig::default()
            });
        match sub.as_deref() {
            None => apply_codex_kvs(entry, &kvs),
            Some("env") => {
                for (k, v) in kvs {
                    entry.env.insert(k, unquote_toml_string(&v));
                }
            }
            Some("http_headers") | Some("headers") => {
                for (k, v) in kvs {
                    entry.headers.insert(k, unquote_toml_string(&v));
                }
            }
            _ => {}
        }
    };

    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some((is_array, parts)) = parse_toml_header(trimmed) {
            flush(&current_target, &mut block_lines, &mut servers);
            if !is_array && parts.len() >= 2 && parts[0] == "mcp_servers" {
                current_target = Some((parts[1].clone(), parts.get(2).cloned()));
            } else {
                current_target = None;
            }
            continue;
        }
        if current_target.is_some() {
            block_lines.push(line);
        }
    }
    flush(&current_target, &mut block_lines, &mut servers);
    servers.into_values().collect()
}

fn apply_codex_kvs(entry: &mut McpServerConfig, kvs: &[(String, String)]) {
    for (k, v) in kvs {
        match k.as_str() {
            "command" => entry.command = unquote_toml_string(v),
            "args" => entry.args = parse_toml_string_array(v),
            "url" => {
                entry.url = unquote_toml_string(v);
                entry.transport = McpTransport::StreamableHttp;
            }
            "enabled" => entry.enabled = v.trim() != "false",
            "env" => {
                for (ek, ev) in parse_toml_inline_table(v) {
                    entry.env.insert(ek, ev);
                }
            }
            "http_headers" | "headers" => {
                for (hk, hv) in parse_toml_inline_table(v) {
                    entry.headers.insert(hk, hv);
                }
            }
            _ => {}
        }
    }
}

fn format_codex_block(server: &McpServerConfig, newline: &str) -> String {
    let key = format_toml_key(&server.name);
    let mut lines = vec![format!("[mcp_servers.{key}]")];
    if server.transport.is_remote() {
        lines.push(format!("url = {}", format_toml_string(&server.url)));
        if !server.enabled {
            lines.push("enabled = false".to_string());
        }
        if !server.headers.is_empty() {
            lines.push(String::new());
            lines.push(format!("[mcp_servers.{key}.http_headers]"));
            for (k, v) in &server.headers {
                lines.push(format!(
                    "{} = {}",
                    format_toml_key(k),
                    format_toml_string(v)
                ));
            }
        }
    } else {
        lines.push(format!("command = {}", format_toml_string(&server.command)));
        let args_str = server
            .args
            .iter()
            .map(|a| format_toml_string(a))
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!("args = [{args_str}]"));
        if !server.enabled {
            lines.push("enabled = false".to_string());
        }
        if !server.env.is_empty() {
            lines.push(String::new());
            lines.push(format!("[mcp_servers.{key}.env]"));
            for (k, v) in &server.env {
                lines.push(format!(
                    "{} = {}",
                    format_toml_key(k),
                    format_toml_string(v)
                ));
            }
        }
    }
    lines.join(newline)
}

fn upsert_codex_toml_mcp(raw: &str, server: &McpServerConfig) -> String {
    let newline = if raw.contains("\r\n") { "\r\n" } else { "\n" };
    let base = remove_codex_toml_mcp(raw, &server.name).unwrap_or_else(|| raw.to_string());
    let mut out = base.trim_end().to_string();
    if !out.is_empty() {
        out.push_str(newline);
        out.push_str(newline);
    }
    out.push_str(&format_codex_block(server, newline));
    out.push_str(newline);
    out
}

fn remove_codex_toml_mcp(raw: &str, name: &str) -> Option<String> {
    let newline = if raw.contains("\r\n") { "\r\n" } else { "\n" };
    let mut kept: Vec<&str> = Vec::new();
    let mut skipping = false;
    let mut removed = false;

    for line in raw.lines() {
        if let Some((is_array, parts)) = parse_toml_header(line.trim()) {
            let matches_target =
                !is_array && parts.len() >= 2 && parts[0] == "mcp_servers" && parts[1] == name;
            if matches_target {
                skipping = true;
                removed = true;
                continue;
            }
            skipping = false;
        }
        if !skipping {
            kept.push(line);
        }
    }
    if !removed {
        return None;
    }
    let cleaned = collapse_blank_lines(&kept, newline);
    Some(cleaned)
}

// ---------- Mistral Vibe TOML (`[[mcp_servers]]`) ----------

fn parse_vibe_toml_mcps(raw: &str) -> Vec<McpServerConfig> {
    let mut out = Vec::new();
    let mut current: Option<McpServerConfig> = None;
    let mut current_sub: Option<String> = None;
    let mut buf: Vec<&str> = Vec::new();

    let flush =
        |current: &mut Option<McpServerConfig>, sub: &Option<String>, buf: &mut Vec<&str>| {
            let Some(server) = current.as_mut() else {
                buf.clear();
                return;
            };
            let kvs = collect_toml_kv_lines(buf);
            buf.clear();
            match sub.as_deref() {
                None => {
                    for (k, v) in kvs {
                        match k.as_str() {
                            "name" => server.name = unquote_toml_string(&v),
                            "transport" => {
                                let tv = unquote_toml_string(&v).to_ascii_lowercase();
                                server.transport = if tv.contains("sse") {
                                    McpTransport::Sse
                                } else if tv.contains("http") {
                                    McpTransport::StreamableHttp
                                } else {
                                    McpTransport::Stdio
                                };
                            }
                            "command" => server.command = unquote_toml_string(&v),
                            "args" => server.args = parse_toml_string_array(&v),
                            "url" => server.url = unquote_toml_string(&v),
                            "env" => {
                                for (ek, ev) in parse_toml_inline_table(&v) {
                                    server.env.insert(ek, ev);
                                }
                            }
                            "headers" => {
                                for (hk, hv) in parse_toml_inline_table(&v) {
                                    server.headers.insert(hk, hv);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                Some("env") => {
                    for (k, v) in kvs {
                        server.env.insert(k, unquote_toml_string(&v));
                    }
                }
                Some("headers") => {
                    for (k, v) in kvs {
                        server.headers.insert(k, unquote_toml_string(&v));
                    }
                }
                _ => {}
            }
        };

    for line in raw.lines() {
        if let Some((is_array, parts)) = parse_toml_header(line.trim()) {
            flush(&mut current, &current_sub, &mut buf);
            if is_array && parts.len() == 1 && parts[0] == "mcp_servers" {
                if let Some(done) = current.take()
                    && !done.name.is_empty()
                {
                    out.push(done);
                }
                current = Some(McpServerConfig {
                    command: String::new(),
                    ..McpServerConfig::default()
                });
                current_sub = None;
            } else if !is_array
                && parts.len() >= 2
                && parts[0] == "mcp_servers"
                && current.is_some()
            {
                current_sub = Some(parts[1].clone());
            } else {
                if let Some(done) = current.take()
                    && !done.name.is_empty()
                {
                    out.push(done);
                }
                current_sub = None;
            }
            continue;
        }
        if current.is_some() {
            buf.push(line);
        }
    }
    flush(&mut current, &current_sub, &mut buf);
    if let Some(done) = current
        && !done.name.is_empty()
    {
        out.push(done);
    }
    out
}

fn format_vibe_block(server: &McpServerConfig, newline: &str) -> String {
    let mut lines = vec![
        "[[mcp_servers]]".to_string(),
        format!("name = {}", format_toml_string(&server.name)),
    ];
    let transport = match server.transport {
        McpTransport::Stdio => "stdio",
        McpTransport::StreamableHttp => "streamable-http",
        McpTransport::Sse => "sse",
    };
    lines.push(format!("transport = {}", format_toml_string(transport)));
    if server.transport.is_remote() {
        lines.push(format!("url = {}", format_toml_string(&server.url)));
        if !server.headers.is_empty() {
            lines.push(String::new());
            lines.push("[mcp_servers.headers]".to_string());
            for (k, v) in &server.headers {
                lines.push(format!(
                    "{} = {}",
                    format_toml_key(k),
                    format_toml_string(v)
                ));
            }
        }
    } else {
        lines.push(format!("command = {}", format_toml_string(&server.command)));
        let args_str = server
            .args
            .iter()
            .map(|a| format_toml_string(a))
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!("args = [{args_str}]"));
        if !server.env.is_empty() {
            lines.push(String::new());
            lines.push("[mcp_servers.env]".to_string());
            for (k, v) in &server.env {
                lines.push(format!(
                    "{} = {}",
                    format_toml_key(k),
                    format_toml_string(v)
                ));
            }
        }
    }
    lines.join(newline)
}

fn upsert_vibe_toml_mcp(raw: &str, server: &McpServerConfig) -> String {
    let newline = if raw.contains("\r\n") { "\r\n" } else { "\n" };
    let base = remove_vibe_toml_mcp(raw, &server.name).unwrap_or_else(|| raw.to_string());
    let mut out = base.trim_end().to_string();
    if !out.is_empty() {
        out.push_str(newline);
        out.push_str(newline);
    }
    out.push_str(&format_vibe_block(server, newline));
    out.push_str(newline);
    out
}

fn remove_vibe_toml_mcp(raw: &str, name: &str) -> Option<String> {
    let newline = if raw.contains("\r\n") { "\r\n" } else { "\n" };
    let lines: Vec<&str> = raw.lines().collect();
    let mut kept: Vec<&str> = Vec::new();
    let mut removed = false;
    let mut i = 0;

    while i < lines.len() {
        if let Some((true, parts)) = parse_toml_header(lines[i].trim())
            && parts.len() == 1
            && parts[0] == "mcp_servers"
        {
            let start = i;
            i += 1;
            let mut block_name = None;
            while i < lines.len() {
                if let Some((is_arr, p)) = parse_toml_header(lines[i].trim()) {
                    if !is_arr && p.len() >= 2 && p[0] == "mcp_servers" {
                        i += 1;
                        continue;
                    }
                    break;
                }
                if block_name.is_none()
                    && let Some((k, v)) = parse_toml_key_value(lines[i])
                    && k == "name"
                {
                    block_name = Some(unquote_toml_string(&v));
                }
                i += 1;
            }
            if block_name.as_deref() == Some(name) {
                removed = true;
            } else {
                kept.extend_from_slice(&lines[start..i]);
            }
            continue;
        }
        kept.push(lines[i]);
        i += 1;
    }

    if !removed {
        return None;
    }
    Some(collapse_blank_lines(&kept, newline))
}

fn collapse_blank_lines(lines: &[&str], newline: &str) -> String {
    let mut out = Vec::new();
    let mut prev_blank = false;
    for &line in lines {
        let is_blank = line.trim().is_empty();
        if is_blank && prev_blank {
            continue;
        }
        out.push(line);
        prev_blank = is_blank;
    }
    while out.first().is_some_and(|l| l.trim().is_empty()) {
        out.remove(0);
    }
    while out.last().is_some_and(|l| l.trim().is_empty()) {
        out.pop();
    }
    if out.is_empty() {
        String::new()
    } else {
        let mut s = out.join(newline);
        s.push_str(newline);
        s
    }
}

// ============================================================================
// Adaptadores YAML (Hermes `mcp_servers:` y Goose `extensions:`)
// ============================================================================

fn yaml_section_range(lines: &[&str], section: &str) -> Option<(usize, usize)> {
    let prefix = format!("{section}:");
    let mut start = None;
    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        if indent == 0 {
            if let Some(s) = start {
                return Some((s, idx));
            }
            if let Some(rest) = trimmed.strip_prefix(&prefix) {
                let val = strip_yaml_inline_comment(rest).trim();
                if val.is_empty() || matches!(val, "{}" | "[]" | "null" | "~") {
                    start = Some(idx);
                }
            }
        }
    }
    start.map(|s| (s, lines.len()))
}

fn strip_yaml_inline_comment(value: &str) -> &str {
    let bytes = value.as_bytes();
    let mut in_single = false;
    let mut in_double = false;
    for i in 0..bytes.len() {
        match bytes[i] {
            b'\'' if !in_double => in_single = !in_single,
            b'"' if !in_single => in_double = !in_double,
            b'#' if !in_single && !in_double && (i == 0 || bytes[i - 1].is_ascii_whitespace()) => {
                return value[..i].trim_end();
            }
            _ => {}
        }
    }
    value.trim_end()
}

fn unquote_yaml(raw: &str) -> String {
    let s = strip_yaml_inline_comment(raw).trim();
    if let Some(inner) = s.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
        return unquote_toml_string(&format!("\"{inner}\""));
    }
    if let Some(inner) = s.strip_prefix('\'').and_then(|x| x.strip_suffix('\'')) {
        return inner.replace("''", "'");
    }
    s.to_string()
}

fn format_yaml_scalar(value: &str) -> String {
    format_toml_string(value)
}

fn parse_yaml_inline_list(raw: &str) -> Vec<String> {
    let clean = strip_yaml_inline_comment(raw).trim();
    let Some(inner) = clean.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
        return Vec::new();
    };
    split_top_level(inner, ',')
        .into_iter()
        .filter(|s| !s.trim().is_empty())
        .map(|s| unquote_yaml(&s))
        .collect()
}

fn split_yaml_entries<'a>(section_body: &'a [&'a str]) -> Vec<(String, &'a [&'a str])> {
    let child_indent = section_body
        .iter()
        .find_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                return None;
            }
            let ind = line.len() - line.trim_start().len();
            (ind > 0).then_some(ind)
        })
        .unwrap_or(2);

    let mut entries: Vec<(String, usize, usize)> = Vec::new();
    let mut cur_name: Option<String> = None;
    let mut cur_start = 0;

    for (idx, line) in section_body.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let ind = line.len() - line.trim_start().len();
        if ind == child_indent
            && let Some((k, _)) = trimmed.split_once(':')
        {
            if let Some(name) = cur_name.take() {
                entries.push((name, cur_start, idx));
            }
            cur_name = Some(unquote_yaml(k.trim()));
            cur_start = idx;
        }
    }
    if let Some(name) = cur_name {
        entries.push((name, cur_start, section_body.len()));
    }
    entries
        .into_iter()
        .map(|(n, s, e)| (n, &section_body[s..e]))
        .collect()
}

fn parse_yaml_mcps(raw: &str, section: &str, is_goose: bool) -> Vec<McpServerConfig> {
    let lines: Vec<&str> = raw.lines().collect();
    let Some((start, end)) = yaml_section_range(&lines, section) else {
        return Vec::new();
    };
    let entries = split_yaml_entries(&lines[start + 1..end]);
    let mut out = Vec::new();

    for (name, block) in entries {
        let mut server = McpServerConfig {
            name,
            command: String::new(),
            ..McpServerConfig::default()
        };
        let mut raw_type = String::new();
        let mut field_indent = None;
        let mut mode = "";

        for &line in block.iter().skip(1) {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let ind = line.len() - line.trim_start().len();
            if field_indent.is_none() {
                field_indent = Some(ind);
            }
            let fi = field_indent.unwrap_or(4);
            if ind <= fi {
                mode = "";
                if let Some((k, v_raw)) = trimmed.split_once(':') {
                    let key = unquote_yaml(k.trim());
                    let val = strip_yaml_inline_comment(v_raw).trim();
                    match key.as_str() {
                        "command" | "cmd" => server.command = unquote_yaml(val),
                        "url" | "uri" => server.url = unquote_yaml(val),
                        "type" => raw_type = unquote_yaml(val).to_ascii_lowercase(),
                        "enabled" => server.enabled = !val.eq_ignore_ascii_case("false"),
                        "args" => {
                            if val.starts_with('[') {
                                server.args = parse_yaml_inline_list(val);
                            } else {
                                mode = "args";
                            }
                        }
                        "env" | "envs" if val.is_empty() => {
                            mode = "env";
                        }
                        "headers" if val.is_empty() => {
                            mode = "headers";
                        }
                        _ => {}
                    }
                }
            } else {
                match mode {
                    "args" => {
                        if let Some(item) = trimmed.strip_prefix('-') {
                            server.args.push(unquote_yaml(item.trim()));
                        }
                    }
                    "env" => {
                        if let Some((k, v)) = trimmed.split_once(':') {
                            server.env.insert(unquote_yaml(k.trim()), unquote_yaml(v));
                        }
                    }
                    "headers" => {
                        if let Some((k, v)) = trimmed.split_once(':') {
                            server
                                .headers
                                .insert(unquote_yaml(k.trim()), unquote_yaml(v));
                        }
                    }
                    _ => {}
                }
            }
        }

        if is_goose {
            let is_mcp_ext = matches!(
                raw_type.as_str(),
                "stdio" | "sse" | "streamable_http" | "http"
            ) || !server.command.is_empty()
                || !server.url.is_empty();
            if !is_mcp_ext {
                continue;
            }
        }

        server.transport =
            if !server.url.is_empty() || raw_type.contains("http") || raw_type.contains("sse") {
                if raw_type.contains("sse") {
                    McpTransport::Sse
                } else {
                    McpTransport::StreamableHttp
                }
            } else {
                McpTransport::Stdio
            };

        out.push(server);
    }

    out.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
    });
    out
}

fn format_yaml_entry(server: &McpServerConfig, is_goose: bool, newline: &str) -> String {
    let key = if server
        .name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        server.name.clone()
    } else {
        format_yaml_scalar(&server.name)
    };
    let mut lines = vec![format!("  {key}:")];
    if is_goose {
        lines.push(format!("    name: {}", format_yaml_scalar(&server.name)));
        let ext_type = match server.transport {
            McpTransport::Stdio => "stdio",
            McpTransport::StreamableHttp => "streamable_http",
            McpTransport::Sse => "sse",
        };
        lines.push(format!("    type: {ext_type}"));
        lines.push(format!("    enabled: {}", server.enabled));
        if server.transport.is_remote() {
            lines.push(format!("    uri: {}", format_yaml_scalar(&server.url)));
            if !server.headers.is_empty() {
                lines.push("    headers:".to_string());
                for (k, v) in &server.headers {
                    lines.push(format!("      {k}: {}", format_yaml_scalar(v)));
                }
            }
        } else {
            lines.push(format!("    cmd: {}", format_yaml_scalar(&server.command)));
            if server.args.is_empty() {
                lines.push("    args: []".to_string());
            } else {
                lines.push("    args:".to_string());
                for arg in &server.args {
                    lines.push(format!("      - {}", format_yaml_scalar(arg)));
                }
            }
            if !server.env.is_empty() {
                lines.push("    envs:".to_string());
                for (k, v) in &server.env {
                    lines.push(format!("      {k}: {}", format_yaml_scalar(v)));
                }
            }
        }
        lines.push("    timeout: 300".to_string());
    } else {
        if server.transport.is_remote() {
            lines.push(format!("    url: {}", format_yaml_scalar(&server.url)));
            if !server.headers.is_empty() {
                lines.push("    headers:".to_string());
                for (k, v) in &server.headers {
                    lines.push(format!("      {k}: {}", format_yaml_scalar(v)));
                }
            }
        } else {
            lines.push(format!(
                "    command: {}",
                format_yaml_scalar(&server.command)
            ));
            if server.args.is_empty() {
                lines.push("    args: []".to_string());
            } else {
                lines.push("    args:".to_string());
                for arg in &server.args {
                    lines.push(format!("      - {}", format_yaml_scalar(arg)));
                }
            }
            if !server.env.is_empty() {
                lines.push("    env:".to_string());
                for (k, v) in &server.env {
                    lines.push(format!("      {k}: {}", format_yaml_scalar(v)));
                }
            }
        }
        if !server.enabled {
            lines.push("    enabled: false".to_string());
        }
    }
    lines.join(newline)
}

fn upsert_yaml_mcp(raw: &str, section: &str, server: &McpServerConfig, is_goose: bool) -> String {
    let newline = if raw.contains("\r\n") { "\r\n" } else { "\n" };
    let entry_block = format_yaml_entry(server, is_goose, newline);
    let lines: Vec<&str> = raw.lines().collect();

    let Some((sec_start, sec_end)) = yaml_section_range(&lines, section) else {
        let mut out = raw.trim_end().to_string();
        if !out.is_empty() {
            out.push_str(newline);
            out.push_str(newline);
        }
        out.push_str(&format!("{section}:{newline}{entry_block}{newline}"));
        return out;
    };

    let body = &lines[sec_start + 1..sec_end];
    let entries = split_yaml_entries(body);
    let mut new_body = Vec::new();
    let mut replaced = false;

    for (name, block) in entries {
        if name == server.name {
            new_body.push(entry_block.clone());
            replaced = true;
        } else {
            let trimmed_block = block
                .iter()
                .copied()
                .rev()
                .skip_while(|l| l.trim().is_empty())
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>();
            new_body.push(trimmed_block.join(newline));
        }
    }
    if !replaced {
        new_body.push(entry_block);
    }

    let mut out_parts: Vec<String> = Vec::new();
    for line in &lines[..sec_start] {
        out_parts.push((*line).to_string());
    }
    out_parts.push(format!("{section}:"));
    for part in new_body {
        out_parts.push(part);
    }
    for line in &lines[sec_end..] {
        out_parts.push((*line).to_string());
    }
    let mut result = out_parts.join(newline);
    result.push_str(newline);
    result
}

fn remove_yaml_mcp(raw: &str, section: &str, name: &str) -> Option<String> {
    let newline = if raw.contains("\r\n") { "\r\n" } else { "\n" };
    let lines: Vec<&str> = raw.lines().collect();
    let (sec_start, sec_end) = yaml_section_range(&lines, section)?;
    let body = &lines[sec_start + 1..sec_end];
    let entries = split_yaml_entries(body);
    let mut kept_entries = Vec::new();
    let mut removed = false;

    for (entry_name, block) in entries {
        if entry_name == name {
            removed = true;
        } else {
            let trimmed_block = block
                .iter()
                .copied()
                .rev()
                .skip_while(|l| l.trim().is_empty())
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>();
            kept_entries.push(trimmed_block.join(newline));
        }
    }

    if !removed {
        return None;
    }

    let mut out_parts: Vec<String> = Vec::new();
    for line in &lines[..sec_start] {
        out_parts.push((*line).to_string());
    }
    if kept_entries.is_empty() {
        out_parts.push(format!("{section}: {{}}"));
    } else {
        out_parts.push(format!("{section}:"));
        out_parts.extend(kept_entries);
    }
    for line in &lines[sec_end..] {
        out_parts.push((*line).to_string());
    }
    let mut result = out_parts.join(newline);
    result.push_str(newline);
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_stdio(name: &str) -> McpServerConfig {
        let mut env = BTreeMap::new();
        env.insert("API_TOKEN".to_string(), "secret123".to_string());
        McpServerConfig {
            name: name.to_string(),
            transport: McpTransport::Stdio,
            command: "npx".to_string(),
            args: vec!["-y".to_string(), "@demo/mcp".to_string()],
            env,
            url: String::new(),
            headers: BTreeMap::new(),
            enabled: true,
        }
    }

    fn sample_remote(name: &str) -> McpServerConfig {
        let mut headers = BTreeMap::new();
        headers.insert("Authorization".to_string(), "Bearer xyz".to_string());
        McpServerConfig {
            name: name.to_string(),
            transport: McpTransport::StreamableHttp,
            command: String::new(),
            args: Vec::new(),
            env: BTreeMap::new(),
            url: "https://mcp.example.com/mcp".to_string(),
            headers,
            enabled: true,
        }
    }

    #[test]
    fn supports_all_twelve_mcp_agents() {
        assert_eq!(MCP_SUPPORTED_AGENT_IDS.len(), 12);
        for &id in MCP_SUPPORTED_AGENT_IDS {
            assert!(supports_mcp(id), "missing support for {id}");
            assert!(mcp_config_path(id).is_some(), "missing path for {id}");
        }
    }

    #[test]
    fn roundtrips_json_formats_including_opencode_and_nanobot() {
        let s = sample_stdio("demo-mcp");
        let r = sample_remote("remote-mcp");

        for fmt in [
            McpFormat::ClaudeJson,
            McpFormat::GeminiJson,
            McpFormat::StandardJson,
            McpFormat::KimiJson,
            McpFormat::NanobotJson,
            McpFormat::OpenCodeJson,
            McpFormat::CrushJson,
        ] {
            let after_add = upsert_mcps_for_format(fmt, "", &s, "test.json", Language::Es).unwrap();
            let after_add2 =
                upsert_mcps_for_format(fmt, &after_add, &r, "test.json", Language::Es).unwrap();
            let list = parse_mcps_for_format(fmt, &after_add2, "test.json", Language::Es).unwrap();
            assert_eq!(list.len(), 2, "format {fmt:?}");
            assert_eq!(list[0].name, "demo-mcp");
            assert_eq!(list[0].command, "npx");
            assert_eq!(list[0].args, vec!["-y", "@demo/mcp"]);
            assert_eq!(list[1].name, "remote-mcp");
            assert_eq!(list[1].url, "https://mcp.example.com/mcp");

            let after_rm =
                remove_mcps_for_format(fmt, &after_add2, "demo-mcp", "test.json", Language::Es)
                    .unwrap()
                    .unwrap();
            let list2 = parse_mcps_for_format(fmt, &after_rm, "test.json", Language::Es).unwrap();
            assert_eq!(list2.len(), 1);
            assert_eq!(list2[0].name, "remote-mcp");
        }
    }

    #[test]
    fn opencode_preserves_jsonc_and_detects_v2_servers_key() {
        let raw = r#"{
            // comentario opencode
            "mcp": {
                "servers": {
                    "old": { "type": "local", "command": ["uvx", "mcp-fetch"], "disabled": false, }
                }
            }
        }"#;
        let updated = upsert_mcps_for_format(
            McpFormat::OpenCodeJson,
            raw,
            &sample_stdio("new"),
            "oc",
            Language::En,
        )
        .unwrap();
        let parsed: Value = serde_json::from_str(&updated).unwrap();
        assert!(parsed["mcp"]["servers"]["new"].is_object());
        assert_eq!(parsed["mcp"]["servers"]["new"]["command"][0], "npx");
        assert_eq!(parsed["mcp"]["servers"]["new"]["disabled"], false);
    }

    #[test]
    fn roundtrips_codex_toml_preserving_comments_and_sections() {
        let raw = "# Comentario principal\nmodel = \"gpt-5\"\n\n[model_providers.local]\nname = \"Local\"\n\n[mcp_servers.existing]\ncommand = \"node\"\nargs = [\"server.js\"]\nenv = { FOO = \"bar\" }\n";
        let added = upsert_codex_toml_mcp(raw, &sample_stdio("my-tool"));
        assert!(added.contains("# Comentario principal"));
        assert!(added.contains("[model_providers.local]"));
        let list = parse_codex_toml_mcps(&added);
        assert_eq!(list.len(), 2);
        let my = list.iter().find(|x| x.name == "my-tool").unwrap();
        assert_eq!(
            my.env.get("API_TOKEN").map(String::as_str),
            Some("secret123")
        );
        let ex = list.iter().find(|x| x.name == "existing").unwrap();
        assert_eq!(ex.env.get("FOO").map(String::as_str), Some("bar"));

        let removed = remove_codex_toml_mcp(&added, "my-tool").unwrap();
        assert!(removed.contains("[mcp_servers.existing]"));
        assert!(!removed.contains("[mcp_servers.my-tool]"));
    }

    #[test]
    fn roundtrips_vibe_toml_array_of_tables() {
        let raw = "active_model = \"devstral\"\n\n[[mcp_servers]]\nname = \"first\"\ntransport = \"stdio\"\ncommand = \"uvx\"\nargs = [\"mcp-time\"]\n";
        let added = upsert_vibe_toml_mcp(raw, &sample_remote("docs"));
        let list = parse_vibe_toml_mcps(&added);
        assert_eq!(list.len(), 2);
        assert!(list.iter().any(|x| x.name == "first"));
        assert!(
            list.iter()
                .any(|x| x.name == "docs" && x.transport == McpTransport::StreamableHttp)
        );
        let removed = remove_vibe_toml_mcp(&added, "first").unwrap();
        assert!(removed.contains("active_model = \"devstral\""));
        let list2 = parse_vibe_toml_mcps(&removed);
        assert_eq!(list2.len(), 1);
        assert_eq!(list2[0].name, "docs");
    }

    #[test]
    fn roundtrips_hermes_and_goose_yaml_preserving_other_sections() {
        let hermes_raw =
            "model:\n  default: qwen # comentario\ncompression:\n  threshold_tokens: 49152\n";
        let h_added = upsert_yaml_mcp(hermes_raw, "mcp_servers", &sample_stdio("fetch"), false);
        assert!(h_added.contains("  default: qwen # comentario"));
        let h_list = parse_yaml_mcps(&h_added, "mcp_servers", false);
        assert_eq!(h_list.len(), 1);
        assert_eq!(
            h_list[0].env.get("API_TOKEN").map(String::as_str),
            Some("secret123")
        );
        let h_rm = remove_yaml_mcp(&h_added, "mcp_servers", "fetch").unwrap();
        assert!(h_rm.contains("mcp_servers: {}"));

        let goose_raw = "extensions:\n  developer:\n    type: builtin\n    enabled: true\n";
        let g_added = upsert_yaml_mcp(goose_raw, "extensions", &sample_stdio("github"), true);
        let g_list = parse_yaml_mcps(&g_added, "extensions", true);
        assert_eq!(g_list.len(), 1);
        assert_eq!(g_list[0].name, "github");
        let g_rm = remove_yaml_mcp(&g_added, "extensions", "github").unwrap();
        assert!(g_rm.contains("developer:"));
        assert!(parse_yaml_mcps(&g_rm, "extensions", true).is_empty());
    }
}
