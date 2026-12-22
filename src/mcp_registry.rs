use crate::config::AppConfig;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const CACHE_TTL_SECS: u64 = 15 * 60;
const USER_AGENT: &str = concat!("agent-hub/", env!("CARGO_PKG_VERSION"));
const MCP_REGISTRY_BASE: &str = "https://registry.modelcontextprotocol.io/v0.1/servers";
const NPM_SEARCH_BASE: &str = "https://registry.npmjs.org/-/v1/search";

/// Tipo de transporte soportado para un servidor MCP.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum McpTransport {
    #[default]
    Stdio,
    StreamableHttp,
    Sse,
}

impl McpTransport {
    pub fn label(self) -> &'static str {
        match self {
            Self::Stdio => "stdio",
            Self::StreamableHttp => "http",
            Self::Sse => "sse",
        }
    }

    pub fn is_remote(self) -> bool {
        !matches!(self, Self::Stdio)
    }
}

/// Configuración normalizada de un servidor MCP instalado o listo para instalar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpServerConfig {
    pub name: String,
    #[serde(default)]
    pub transport: McpTransport,
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

impl Default for McpServerConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            transport: McpTransport::Stdio,
            command: "npx".to_string(),
            args: Vec::new(),
            env: BTreeMap::new(),
            url: String::new(),
            headers: BTreeMap::new(),
            enabled: true,
        }
    }
}

impl McpServerConfig {
    /// Resumen legible en una sola línea del comando o URL del servidor.
    pub fn summary(&self) -> String {
        if self.transport.is_remote() {
            self.url.clone()
        } else if self.args.is_empty() {
            self.command.clone()
        } else {
            format!("{} {}", self.command, format_args_line(&self.args))
        }
    }
}

/// Origen de una entrada del buscador de MCPs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum McpSource {
    Curated,
    OfficialRegistry,
    Npm,
}

/// Variable de entorno o cabecera sugerida por el catálogo o el registry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpEnvField {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub is_secret: bool,
    #[serde(default)]
    pub is_required: bool,
    #[serde(default)]
    pub default_value: String,
}

/// Entrada descubrible desde el catálogo curado, el MCP Registry oficial o npm.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpCatalogEntry {
    pub id: String,
    #[serde(default)]
    pub registry_name: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub description_en: Option<String>,
    pub source: McpSource,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub repo_url: Option<String>,
    #[serde(default)]
    pub website_url: Option<String>,
    #[serde(default)]
    pub transport: McpTransport,
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub env_fields: Vec<McpEnvField>,
    #[serde(default)]
    pub header_fields: Vec<McpEnvField>,
}

impl McpCatalogEntry {
    pub fn localized_description(&self, is_es: bool) -> &str {
        if is_es {
            &self.description
        } else {
            self.description_en
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(&self.description)
        }
    }

    pub fn summary(&self) -> String {
        if self.transport.is_remote() {
            self.url.clone()
        } else if self.args.is_empty() {
            self.command.clone()
        } else {
            format!("{} {}", self.command, format_args_line(&self.args))
        }
    }

    pub fn to_server_config(&self) -> McpServerConfig {
        let mut env = BTreeMap::new();
        for field in &self.env_fields {
            env.insert(field.name.clone(), field.default_value.clone());
        }
        let mut headers = BTreeMap::new();
        for field in &self.header_fields {
            headers.insert(field.name.clone(), field.default_value.clone());
        }
        McpServerConfig {
            name: sanitize_mcp_id(&self.id),
            transport: self.transport,
            command: self.command.clone(),
            args: self.args.clone(),
            env,
            url: self.url.clone(),
            headers,
            enabled: true,
        }
    }
}

/// Resultado de una búsqueda remota de MCPs (puede traer avisos no fatales).
#[derive(Debug, Clone, Default)]
pub struct McpSearchResult {
    pub entries: Vec<McpCatalogEntry>,
    pub warnings: Vec<String>,
}

/// Determina si una clave de variable de entorno o cabecera debe ocultarse como secreto.
pub fn is_secret_key(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    [
        "TOKEN",
        "SECRET",
        "PASSWORD",
        "PASSWD",
        "API_KEY",
        "APIKEY",
        "KEY",
        "AUTH",
        "COOKIE",
        "BEARER",
        "CREDENTIAL",
        "PRIVATE",
    ]
    .iter()
    .any(|kw| upper.contains(kw))
}

/// Normaliza un identificador de servidor MCP para que sea seguro y legible en JSON, TOML y YAML.
pub fn sanitize_mcp_id(raw: &str) -> String {
    let tail = raw.rsplit('/').next().unwrap_or(raw);
    let mut out = String::with_capacity(tail.len());
    let mut last_dash = false;
    for ch in tail.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_alphanumeric() || lower == '_' {
            out.push(lower);
            last_dash = false;
        } else if (lower == '-' || lower == '.' || lower == ' ' || lower == ':') && !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches(['-', '_']);
    if trimmed.is_empty() {
        "mcp-server".to_string()
    } else {
        trimmed.chars().take(48).collect()
    }
}

/// Divide una cadena de argumentos de consola respetando comillas simples y dobles.
pub fn parse_args_line(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut chars = input.chars().peekable();
    let mut has_token = false;

    while let Some(ch) = chars.next() {
        match quote {
            Some(q) => {
                if ch == q {
                    quote = None;
                } else if ch == '\\' && q == '"' {
                    if let Some(&next) = chars.peek()
                        && (next == '"' || next == '\\')
                    {
                        current.push(chars.next().unwrap());
                    } else {
                        current.push(ch);
                    }
                } else {
                    current.push(ch);
                }
            }
            None => {
                if ch.is_whitespace() {
                    if has_token {
                        args.push(std::mem::take(&mut current));
                        has_token = false;
                    }
                } else if ch == '"' || ch == '\'' {
                    quote = Some(ch);
                    has_token = true;
                } else {
                    current.push(ch);
                    has_token = true;
                }
            }
        }
    }
    if has_token {
        args.push(current);
    }
    args
}

/// Formatea una lista de argumentos en una sola línea, entrecomillando los que tienen espacios.
pub fn format_args_line(args: &[String]) -> String {
    args.iter()
        .map(|arg| {
            if arg.is_empty() || arg.chars().any(|c| c.is_whitespace() || c == '"') {
                format!("\"{}\"", arg.replace('\\', "\\\\").replace('"', "\\\""))
            } else {
                arg.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Codifica una cadena para usarla de forma segura como parámetro en query string HTTP.
pub fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        let is_unreserved =
            byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~');
        if is_unreserved {
            out.push(byte as char);
        } else if byte == b' ' {
            out.push('+');
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn http_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(5))
            .timeout_read(Duration::from_secs(8))
            .build()
    })
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct RegistryCacheEntry {
    entries: Vec<McpCatalogEntry>,
    checked_at: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct RegistryCache {
    queries: BTreeMap<String, RegistryCacheEntry>,
}

fn cache_path() -> Option<PathBuf> {
    AppConfig::config_dir().map(|d| d.join("mcp-registry-cache.json"))
}

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn cache_store() -> &'static Mutex<RegistryCache> {
    static CACHE: OnceLock<Mutex<RegistryCache>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let loaded = cache_path()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|raw| serde_json::from_str::<RegistryCache>(&raw).ok())
            .unwrap_or_default();
        Mutex::new(loaded)
    })
}

fn get_cached(key: &str) -> Option<Vec<McpCatalogEntry>> {
    let now = now_epoch_secs();
    let guard = cache_store().lock().ok()?;
    let entry = guard.queries.get(key)?;
    if now.saturating_sub(entry.checked_at) <= CACHE_TTL_SECS {
        Some(entry.entries.clone())
    } else {
        None
    }
}

fn put_cached(key: &str, entries: &[McpCatalogEntry]) {
    let Ok(mut guard) = cache_store().lock() else {
        return;
    };
    guard.queries.insert(
        key.to_string(),
        RegistryCacheEntry {
            entries: entries.to_vec(),
            checked_at: now_epoch_secs(),
        },
    );
    // Mantiene el caché compacto.
    while guard.queries.len() > 40 {
        if let Some(first_key) = guard.queries.keys().next().cloned() {
            guard.queries.remove(&first_key);
        } else {
            break;
        }
    }
    if let Some(path) = cache_path()
        && let Ok(raw) = serde_json::to_string_pretty(&*guard)
    {
        let _ = AppConfig::write_atomic(&path, raw.as_bytes());
    }
}

fn fetch_json(url: &str) -> Result<Value, String> {
    let resp = http_agent()
        .get(url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/json")
        .call();
    match resp {
        Ok(r) => r
            .into_json::<Value>()
            .map_err(|err| format!("invalid JSON: {err}")),
        Err(ureq::Error::Status(code, _)) => Err(format!("HTTP {code}")),
        Err(ureq::Error::Transport(err)) => Err(err.to_string()),
    }
}

/// Busca servidores en el MCP Registry oficial y opcionalmente también en npm.
pub fn search_remote(query: &str, include_npm: bool, force_refresh: bool) -> McpSearchResult {
    let trimmed = query.trim();
    let mut entries = Vec::new();
    let mut warnings = Vec::new();
    let mut seen_keys = HashSet::new();

    match query_official_registry(trimmed, force_refresh) {
        Ok(items) => {
            for item in items {
                let dedup = dedup_key(&item);
                if seen_keys.insert(dedup) {
                    entries.push(item);
                }
            }
        }
        Err(err) => warnings.push(format!("MCP Registry: {err}")),
    }

    if include_npm {
        match query_npm_search(trimmed, force_refresh) {
            Ok(items) => {
                for item in items {
                    let dedup = dedup_key(&item);
                    if seen_keys.insert(dedup) {
                        entries.push(item);
                    }
                }
            }
            Err(err) => warnings.push(format!("npm: {err}")),
        }
    }

    McpSearchResult { entries, warnings }
}

fn dedup_key(entry: &McpCatalogEntry) -> String {
    if !entry.registry_name.is_empty() {
        entry.registry_name.to_ascii_lowercase()
    } else {
        format!(
            "{}:{}",
            entry.id.to_ascii_lowercase(),
            entry.summary().to_ascii_lowercase()
        )
    }
}

fn query_official_registry(
    query: &str,
    force_refresh: bool,
) -> Result<Vec<McpCatalogEntry>, String> {
    let cache_key = format!("reg:{}", query.to_ascii_lowercase());
    if !force_refresh && let Some(cached) = get_cached(&cache_key) {
        return Ok(cached);
    }
    let url = if query.is_empty() {
        format!("{MCP_REGISTRY_BASE}?limit=30&version=latest")
    } else {
        format!(
            "{MCP_REGISTRY_BASE}?search={}&limit=30&version=latest",
            percent_encode(query)
        )
    };
    let json = fetch_json(&url)?;
    let parsed = parse_registry_response(&json);
    put_cached(&cache_key, &parsed);
    Ok(parsed)
}

fn query_npm_search(query: &str, force_refresh: bool) -> Result<Vec<McpCatalogEntry>, String> {
    let effective = if query.is_empty() {
        "mcp server".to_string()
    } else if query.to_ascii_lowercase().contains("mcp") {
        query.to_string()
    } else {
        format!("{query} mcp")
    };
    let cache_key = format!("npm:{}", effective.to_ascii_lowercase());
    if !force_refresh && let Some(cached) = get_cached(&cache_key) {
        return Ok(cached);
    }
    let url = format!(
        "{NPM_SEARCH_BASE}?text={}&size=20",
        percent_encode(&effective)
    );
    let json = fetch_json(&url)?;
    let parsed = parse_npm_search_response(&json);
    put_cached(&cache_key, &parsed);
    Ok(parsed)
}

/// Parsea la respuesta `GET /v0.1/servers` del MCP Registry oficial.
pub fn parse_registry_response(json: &Value) -> Vec<McpCatalogEntry> {
    let Some(items) = json.get("servers").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut seen_names = HashSet::new();

    for item in items {
        let server = item.get("server").unwrap_or(item);
        let Some(reg_name) = server.get("name").and_then(Value::as_str) else {
            continue;
        };
        if reg_name.trim().is_empty() {
            continue;
        }
        // Si el registry devuelve varias versiones pese a `version=latest`, conserva solo la primera.
        if !seen_names.insert(reg_name.to_ascii_lowercase()) {
            continue;
        }

        let Some(entry) = map_registry_server(server, reg_name) else {
            continue;
        };
        out.push(entry);
    }

    out
}

fn map_registry_server(server: &Value, reg_name: &str) -> Option<McpCatalogEntry> {
    let id = sanitize_mcp_id(reg_name);
    let title = server
        .get("title")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| reg_name.rsplit('/').next().unwrap_or(reg_name).to_string());
    let description = server
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let version = server
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let repo_url = server
        .get("repository")
        .and_then(|r| r.get("url"))
        .and_then(Value::as_str)
        .filter(|s| s.starts_with("http"))
        .map(ToString::to_string);
    let website_url = server
        .get("websiteUrl")
        .and_then(Value::as_str)
        .filter(|s| s.starts_with("http"))
        .map(ToString::to_string);

    if let Some(packages) = server.get("packages").and_then(Value::as_array)
        && let Some(pkg) = pick_best_package(packages)
        && let Some((command, args, transport, env_fields)) = map_registry_package(pkg)
    {
        return Some(McpCatalogEntry {
            id,
            registry_name: reg_name.to_string(),
            title,
            description,
            description_en: None,
            source: McpSource::OfficialRegistry,
            version,
            repo_url,
            website_url,
            transport,
            command,
            args,
            url: String::new(),
            env_fields,
            header_fields: Vec::new(),
        });
    }

    if let Some(remotes) = server.get("remotes").and_then(Value::as_array)
        && let Some(remote) = remotes.first()
        && let Some(url) = remote
            .get("url")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
    {
        let rtype = remote
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("streamable-http")
            .to_ascii_lowercase();
        let transport = if rtype.contains("sse") {
            McpTransport::Sse
        } else {
            McpTransport::StreamableHttp
        };
        let header_fields = parse_key_value_inputs(remote.get("headers"));
        return Some(McpCatalogEntry {
            id,
            registry_name: reg_name.to_string(),
            title,
            description,
            description_en: None,
            source: McpSource::OfficialRegistry,
            version,
            repo_url,
            website_url,
            transport,
            command: String::new(),
            args: Vec::new(),
            url: url.trim().to_string(),
            env_fields: Vec::new(),
            header_fields,
        });
    }

    None
}

fn pick_best_package(packages: &[Value]) -> Option<&Value> {
    let rank = |pkg: &Value| -> u8 {
        let rt = pkg
            .get("registryType")
            .or_else(|| pkg.get("registry_type"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        match rt.as_str() {
            "npm" => 0,
            "pypi" => 1,
            "oci" | "docker" => 2,
            "cargo" => 3,
            "nuget" => 4,
            _ => 5,
        }
    };
    packages
        .iter()
        .filter(|p| {
            p.get("identifier")
                .and_then(Value::as_str)
                .is_some_and(|s| !s.trim().is_empty())
        })
        .min_by_key(|p| rank(p))
}

fn map_registry_package(
    pkg: &Value,
) -> Option<(String, Vec<String>, McpTransport, Vec<McpEnvField>)> {
    let reg_type = pkg
        .get("registryType")
        .or_else(|| pkg.get("registry_type"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    let identifier = pkg.get("identifier").and_then(Value::as_str)?.trim();
    if identifier.is_empty() {
        return None;
    }

    let hint = pkg
        .get("runtimeHint")
        .or_else(|| pkg.get("runtime_hint"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let (command, mut args) = match reg_type.as_str() {
        "npm" => {
            let cmd = hint.unwrap_or("npx").to_string();
            let mut a = Vec::new();
            if cmd == "npx" {
                a.push("-y".to_string());
            }
            a.extend(parse_registry_args(
                pkg.get("runtimeArguments")
                    .or_else(|| pkg.get("runtime_arguments")),
            ));
            a.push(identifier.to_string());
            (cmd, a)
        }
        "pypi" => {
            let cmd = hint.unwrap_or("uvx").to_string();
            let mut a = parse_registry_args(
                pkg.get("runtimeArguments")
                    .or_else(|| pkg.get("runtime_arguments")),
            );
            a.push(identifier.to_string());
            (cmd, a)
        }
        "oci" | "docker" => {
            let mut a = vec!["run".to_string(), "-i".to_string(), "--rm".to_string()];
            a.extend(parse_registry_args(
                pkg.get("runtimeArguments")
                    .or_else(|| pkg.get("runtime_arguments")),
            ));
            a.push(identifier.to_string());
            ("docker".to_string(), a)
        }
        "nuget" => {
            let mut a = parse_registry_args(
                pkg.get("runtimeArguments")
                    .or_else(|| pkg.get("runtime_arguments")),
            );
            a.push(identifier.to_string());
            (hint.unwrap_or("dnx").to_string(), a)
        }
        _ => {
            let cmd = hint.unwrap_or(identifier).to_string();
            let a = if hint.is_some() {
                vec![identifier.to_string()]
            } else {
                Vec::new()
            };
            (cmd, a)
        }
    };

    args.extend(parse_registry_args(
        pkg.get("packageArguments")
            .or_else(|| pkg.get("package_arguments")),
    ));

    let env_fields = parse_key_value_inputs(
        pkg.get("environmentVariables")
            .or_else(|| pkg.get("environment_variables")),
    );

    Some((command, args, McpTransport::Stdio, env_fields))
}

fn parse_registry_args(val: Option<&Value>) -> Vec<String> {
    let Some(arr) = val.and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in arr {
        if let Some(s) = item.as_str() {
            if !s.trim().is_empty() {
                out.push(s.to_string());
            }
            continue;
        }
        let arg_type = item
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("positional");
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let value = item
            .get("value")
            .or_else(|| item.get("default"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let hint = item
            .get("valueHint")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());

        if arg_type == "named" && !name.is_empty() {
            out.push(name.to_string());
            if let Some(v) = value {
                out.push(v.to_string());
            } else if let Some(h) = hint {
                out.push(format!("<{h}>"));
            }
        } else if let Some(v) = value {
            out.push(v.to_string());
        } else if let Some(h) = hint {
            out.push(format!("<{h}>"));
        }
    }
    out
}

fn parse_key_value_inputs(val: Option<&Value>) -> Vec<McpEnvField> {
    let Some(arr) = val.and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in arr {
        let Some(name) = item
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let description = item
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let is_secret = item
            .get("isSecret")
            .or_else(|| item.get("is_secret"))
            .and_then(Value::as_bool)
            .unwrap_or_else(|| is_secret_key(name));
        let is_required = item
            .get("isRequired")
            .or_else(|| item.get("is_required"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let default_value = item
            .get("default")
            .or_else(|| item.get("value"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        out.push(McpEnvField {
            name: name.to_string(),
            description,
            is_secret,
            is_required,
            default_value,
        });
    }
    out
}

/// Parsea la respuesta de búsqueda de `registry.npmjs.org/-/v1/search`.
pub fn parse_npm_search_response(json: &Value) -> Vec<McpCatalogEntry> {
    let Some(objects) = json.get("objects").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for obj in objects {
        let Some(pkg) = obj.get("package") else {
            continue;
        };
        let Some(pkg_name) = pkg
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let description = pkg
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let version = pkg
            .get("version")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let repo_url = pkg
            .get("links")
            .and_then(|l| l.get("repository"))
            .and_then(Value::as_str)
            .filter(|s| s.starts_with("http"))
            .map(ToString::to_string);
        let website_url = pkg
            .get("links")
            .and_then(|l| l.get("homepage").or_else(|| l.get("npm")))
            .and_then(Value::as_str)
            .filter(|s| s.starts_with("http"))
            .map(ToString::to_string);

        out.push(McpCatalogEntry {
            id: sanitize_mcp_id(pkg_name),
            registry_name: format!("npm:{pkg_name}"),
            title: pkg_name.to_string(),
            description,
            description_en: None,
            source: McpSource::Npm,
            version,
            repo_url,
            website_url,
            transport: McpTransport::Stdio,
            command: "npx".to_string(),
            args: vec!["-y".to_string(), pkg_name.to_string()],
            url: String::new(),
            env_fields: Vec::new(),
            header_fields: Vec::new(),
        });
    }
    out
}

fn env_field(name: &str, description: &str, is_secret: bool, is_required: bool) -> McpEnvField {
    McpEnvField {
        name: name.to_string(),
        description: description.to_string(),
        is_secret,
        is_required,
        default_value: String::new(),
    }
}

/// Catálogo local curado de servidores MCP populares (disponible al instante sin red).
pub fn curated_catalog() -> Vec<McpCatalogEntry> {
    vec![
        McpCatalogEntry {
            id: "filesystem".into(),
            registry_name: "curated/filesystem".into(),
            title: "Filesystem".into(),
            description: "Lectura, escritura y búsqueda segura en carpetas locales.".into(),
            description_en: Some("Safe read, write, and search access to local folders.".into()),
            source: McpSource::Curated,
            version: String::new(),
            repo_url: Some("https://github.com/modelcontextprotocol/servers".into()),
            website_url: None,
            transport: McpTransport::Stdio,
            command: "npx".into(),
            args: vec![
                "-y".into(),
                "@modelcontextprotocol/server-filesystem".into(),
                ".".into(),
            ],
            url: String::new(),
            env_fields: Vec::new(),
            header_fields: Vec::new(),
        },
        McpCatalogEntry {
            id: "github".into(),
            registry_name: "curated/github".into(),
            title: "GitHub".into(),
            description: "Repositorios, issues, PRs y búsqueda de código en GitHub.".into(),
            description_en: Some("Repositories, issues, PRs, and code search on GitHub.".into()),
            source: McpSource::Curated,
            version: String::new(),
            repo_url: Some("https://github.com/github/github-mcp-server".into()),
            website_url: None,
            transport: McpTransport::Stdio,
            command: "npx".into(),
            args: vec!["-y".into(), "@modelcontextprotocol/server-github".into()],
            url: String::new(),
            env_fields: vec![env_field(
                "GITHUB_PERSONAL_ACCESS_TOKEN",
                "GitHub Personal Access Token",
                true,
                true,
            )],
            header_fields: Vec::new(),
        },
        McpCatalogEntry {
            id: "context7".into(),
            registry_name: "curated/context7".into(),
            title: "Context7".into(),
            description: "Documentación actualizada de librerías y frameworks en tiempo real."
                .into(),
            description_en: Some("Up-to-date documentation for libraries and frameworks.".into()),
            source: McpSource::Curated,
            version: String::new(),
            repo_url: Some("https://github.com/upstash/context7".into()),
            website_url: Some("https://context7.com".into()),
            transport: McpTransport::Stdio,
            command: "npx".into(),
            args: vec!["-y".into(), "@upstash/context7-mcp@latest".into()],
            url: String::new(),
            env_fields: vec![env_field(
                "CONTEXT7_API_KEY",
                "Optional API key",
                true,
                false,
            )],
            header_fields: Vec::new(),
        },
        McpCatalogEntry {
            id: "playwright".into(),
            registry_name: "curated/playwright".into(),
            title: "Playwright".into(),
            description: "Automatización de navegador y pruebas web mediante Playwright.".into(),
            description_en: Some("Browser automation and web testing via Playwright.".into()),
            source: McpSource::Curated,
            version: String::new(),
            repo_url: Some("https://github.com/microsoft/playwright-mcp".into()),
            website_url: None,
            transport: McpTransport::Stdio,
            command: "npx".into(),
            args: vec!["-y".into(), "@playwright/mcp@latest".into()],
            url: String::new(),
            env_fields: Vec::new(),
            header_fields: Vec::new(),
        },
        McpCatalogEntry {
            id: "memory".into(),
            registry_name: "curated/memory".into(),
            title: "Memory".into(),
            description: "Memoria persistente en grafo de conocimiento entre sesiones.".into(),
            description_en: Some("Persistent knowledge-graph memory across sessions.".into()),
            source: McpSource::Curated,
            version: String::new(),
            repo_url: Some("https://github.com/modelcontextprotocol/servers".into()),
            website_url: None,
            transport: McpTransport::Stdio,
            command: "npx".into(),
            args: vec!["-y".into(), "@modelcontextprotocol/server-memory".into()],
            url: String::new(),
            env_fields: Vec::new(),
            header_fields: Vec::new(),
        },
        McpCatalogEntry {
            id: "sequential-thinking".into(),
            registry_name: "curated/sequential-thinking".into(),
            title: "Sequential Thinking".into(),
            description: "Razonamiento paso a paso estructurado y revisable.".into(),
            description_en: Some("Structured and revisable step-by-step reasoning.".into()),
            source: McpSource::Curated,
            version: String::new(),
            repo_url: Some("https://github.com/modelcontextprotocol/servers".into()),
            website_url: None,
            transport: McpTransport::Stdio,
            command: "npx".into(),
            args: vec![
                "-y".into(),
                "@modelcontextprotocol/server-sequential-thinking".into(),
            ],
            url: String::new(),
            env_fields: Vec::new(),
            header_fields: Vec::new(),
        },
        McpCatalogEntry {
            id: "fetch".into(),
            registry_name: "curated/fetch".into(),
            title: "Fetch".into(),
            description: "Descarga páginas web y las convierte a Markdown limpio (uvx).".into(),
            description_en: Some(
                "Fetches web pages and converts them to clean Markdown (uvx).".into(),
            ),
            source: McpSource::Curated,
            version: String::new(),
            repo_url: Some("https://github.com/modelcontextprotocol/servers".into()),
            website_url: None,
            transport: McpTransport::Stdio,
            command: "uvx".into(),
            args: vec!["mcp-server-fetch".into()],
            url: String::new(),
            env_fields: Vec::new(),
            header_fields: Vec::new(),
        },
        McpCatalogEntry {
            id: "sqlite".into(),
            registry_name: "curated/sqlite".into(),
            title: "SQLite".into(),
            description: "Consultas, inspección de esquemas y análisis sobre SQLite (uvx).".into(),
            description_en: Some(
                "Queries, schema inspection, and analytics on SQLite (uvx).".into(),
            ),
            source: McpSource::Curated,
            version: String::new(),
            repo_url: Some("https://github.com/modelcontextprotocol/servers".into()),
            website_url: None,
            transport: McpTransport::Stdio,
            command: "uvx".into(),
            args: vec![
                "mcp-server-sqlite".into(),
                "--db-path".into(),
                "./data.db".into(),
            ],
            url: String::new(),
            env_fields: Vec::new(),
            header_fields: Vec::new(),
        },
        McpCatalogEntry {
            id: "postgres".into(),
            registry_name: "curated/postgres".into(),
            title: "PostgreSQL".into(),
            description: "Acceso de solo lectura e inspección de esquemas PostgreSQL.".into(),
            description_en: Some("Read-only access and schema inspection for PostgreSQL.".into()),
            source: McpSource::Curated,
            version: String::new(),
            repo_url: Some("https://github.com/modelcontextprotocol/servers".into()),
            website_url: None,
            transport: McpTransport::Stdio,
            command: "npx".into(),
            args: vec![
                "-y".into(),
                "@modelcontextprotocol/server-postgres".into(),
                "postgresql://localhost/mydb".into(),
            ],
            url: String::new(),
            env_fields: Vec::new(),
            header_fields: Vec::new(),
        },
        McpCatalogEntry {
            id: "brave-search".into(),
            registry_name: "curated/brave-search".into(),
            title: "Brave Search".into(),
            description: "Búsqueda web y local mediante la API de Brave Search.".into(),
            description_en: Some("Web and local search via the Brave Search API.".into()),
            source: McpSource::Curated,
            version: String::new(),
            repo_url: Some("https://github.com/modelcontextprotocol/servers".into()),
            website_url: Some("https://brave.com/search/api/".into()),
            transport: McpTransport::Stdio,
            command: "npx".into(),
            args: vec![
                "-y".into(),
                "@modelcontextprotocol/server-brave-search".into(),
            ],
            url: String::new(),
            env_fields: vec![env_field(
                "BRAVE_API_KEY",
                "Brave Search API key",
                true,
                true,
            )],
            header_fields: Vec::new(),
        },
        McpCatalogEntry {
            id: "puppeteer".into(),
            registry_name: "curated/puppeteer".into(),
            title: "Puppeteer".into(),
            description: "Navegación, capturas y ejecución JS en Chrome headless.".into(),
            description_en: Some(
                "Navigation, screenshots, and JS execution in headless Chrome.".into(),
            ),
            source: McpSource::Curated,
            version: String::new(),
            repo_url: Some("https://github.com/modelcontextprotocol/servers".into()),
            website_url: None,
            transport: McpTransport::Stdio,
            command: "npx".into(),
            args: vec!["-y".into(), "@modelcontextprotocol/server-puppeteer".into()],
            url: String::new(),
            env_fields: Vec::new(),
            header_fields: Vec::new(),
        },
        McpCatalogEntry {
            id: "time".into(),
            registry_name: "curated/time".into(),
            title: "Time".into(),
            description: "Consulta y conversión precisa entre zonas horarias (uvx).".into(),
            description_en: Some("Accurate timezone lookup and conversion (uvx).".into()),
            source: McpSource::Curated,
            version: String::new(),
            repo_url: Some("https://github.com/modelcontextprotocol/servers".into()),
            website_url: None,
            transport: McpTransport::Stdio,
            command: "uvx".into(),
            args: vec!["mcp-server-time".into()],
            url: String::new(),
            env_fields: Vec::new(),
            header_fields: Vec::new(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_mcp_ids_from_registry_and_npm() {
        assert_eq!(sanitize_mcp_id("io.github.user/My.Server"), "my-server");
        assert_eq!(
            sanitize_mcp_id("@modelcontextprotocol/server-github"),
            "server-github"
        );
        assert_eq!(sanitize_mcp_id("///"), "mcp-server");
    }

    #[test]
    fn parses_and_formats_args_with_quotes() {
        let parsed = parse_args_line(r#"-y "@scope/pkg" "C:\My Folder\db.sqlite" --flag"#);
        assert_eq!(
            parsed,
            vec!["-y", "@scope/pkg", r"C:\My Folder\db.sqlite", "--flag"]
        );
        let formatted = format_args_line(&parsed);
        assert!(formatted.contains(r#""C:\\My Folder\\db.sqlite""#));
    }

    #[test]
    fn parses_official_registry_response() {
        let sample = serde_json::json!({
            "servers": [
                {
                    "server": {
                        "name": "io.github.demo/brave-mcp",
                        "title": "Brave MCP",
                        "description": "Search the web",
                        "version": "1.2.0",
                        "repository": { "url": "https://github.com/demo/brave-mcp" },
                        "packages": [
                            {
                                "registryType": "npm",
                                "identifier": "@demo/brave-mcp",
                                "environmentVariables": [
                                    { "name": "BRAVE_API_KEY", "isSecret": true, "isRequired": true, "description": "API key" }
                                ],
                                "packageArguments": [
                                    { "type": "named", "name": "--mode", "value": "compact" }
                                ]
                            }
                        ]
                    }
                },
                {
                    "server": {
                        "name": "com.example/remote-mcp",
                        "description": "Remote endpoint",
                        "version": "0.1.0",
                        "remotes": [
                            {
                                "type": "streamable-http",
                                "url": "https://mcp.example.com/mcp",
                                "headers": [
                                    { "name": "Authorization", "isSecret": true, "isRequired": true }
                                ]
                            }
                        ]
                    }
                }
            ],
            "metadata": { "count": 2 }
        });

        let entries = parse_registry_response(&sample);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].id, "brave-mcp");
        assert_eq!(entries[0].command, "npx");
        assert_eq!(
            entries[0].args,
            vec!["-y", "@demo/brave-mcp", "--mode", "compact"]
        );
        assert_eq!(entries[0].env_fields.len(), 1);
        assert!(entries[0].env_fields[0].is_secret);

        assert_eq!(entries[1].transport, McpTransport::StreamableHttp);
        assert_eq!(entries[1].url, "https://mcp.example.com/mcp");
        assert_eq!(entries[1].header_fields.len(), 1);
    }

    #[test]
    fn parses_npm_search_response() {
        let sample = serde_json::json!({
            "objects": [
                {
                    "package": {
                        "name": "@upstash/context7-mcp",
                        "version": "1.0.5",
                        "description": "Docs MCP",
                        "links": { "repository": "https://github.com/upstash/context7" }
                    }
                }
            ]
        });
        let entries = parse_npm_search_response(&sample);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].source, McpSource::Npm);
        assert_eq!(entries[0].args, vec!["-y", "@upstash/context7-mcp"]);
    }

    #[test]
    fn percent_encodes_query_strings() {
        assert_eq!(percent_encode("brave search@1/2"), "brave+search%401%2F2");
    }

    #[test]
    fn detects_secret_env_keys() {
        assert!(is_secret_key("GITHUB_PERSONAL_ACCESS_TOKEN"));
        assert!(is_secret_key("OPENAI_API_KEY"));
        assert!(is_secret_key("Authorization"));
        assert!(!is_secret_key("LOG_LEVEL"));
    }
}
