use crate::config::AppConfig;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Duración de caché HTTP en segundos (15 minutos).
pub const CACHE_TTL_SECS: u64 = 15 * 60;

/// User-Agent compartido para peticiones a npm, PyPI, GitHub y MCP Registry.
pub const USER_AGENT: &str = concat!("agent-hub/", env!("CARGO_PKG_VERSION"));

/// Cliente HTTP reutilizable con pool TLS (`rustls`) y timeouts acotados.
pub fn http_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(5))
            .timeout_read(Duration::from_secs(8))
            .build()
    })
}

/// Marca de tiempo Unix actual en segundos.
pub fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Carga un archivo JSON de caché desde disco devolviendo `Default` si no existe o es inválido.
pub fn load_json_cache<T: DeserializeOwned + Default>(path: Option<&Path>) -> T {
    path.and_then(|p| fs::read_to_string(p).ok())
        .and_then(|raw| serde_json::from_str::<T>(&raw).ok())
        .unwrap_or_default()
}

/// Guarda un archivo JSON de caché de forma atómica (`tmp` + `sync_all` + `rename`).
pub fn save_json_cache<T: Serialize>(path: Option<&Path>, value: &T) {
    let Some(path) = path else {
        return;
    };
    if let Ok(raw) = serde_json::to_string_pretty(value) {
        let _ = AppConfig::write_atomic(path, raw.as_bytes());
    }
}
