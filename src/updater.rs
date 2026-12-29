use crate::catalog::{AgentSpec, VersionSource};
use crate::config::AppConfig;
use crate::http_cache::{
    CACHE_TTL_SECS, USER_AGENT, http_agent, load_json_cache, now_epoch_secs, save_json_cache,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering as AtomicOrdering};
use std::sync::{Mutex, OnceLock};

const SELF_REPO_SLUG: &str = "ivanheral/agent-hub";
const GITHUB_RATE_LIMIT_BACKOFF_SECS: u64 = 5 * 60;

static GITHUB_RATE_LIMITED_UNTIL: AtomicU64 = AtomicU64::new(0);
static CACHE_DIRTY: AtomicBool = AtomicBool::new(false);

/// Reinicia el backoff temporal de rate-limit de GitHub (útil en refresco manual).
pub fn reset_github_rate_limit() {
    GITHUB_RATE_LIMITED_UNTIL.store(0, AtomicOrdering::Relaxed);
}

/// Estado de actualización de un agente instalado respecto a la última versión publicada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateState {
    Checking,
    UpToDate { latest: String },
    Outdated { latest: String },
    Error(String),
    Unknown,
}

/// Versión semántica (`major.minor.patch[.build][-prerelease]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub build: u64,
    pub has_build: bool,
    pub prerelease: Option<String>,
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch, self.build)
            .cmp(&(other.major, other.minor, other.patch, other.build))
            .then_with(|| match (&self.prerelease, &other.prerelease) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => cmp_prerelease(a, b),
            })
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn cmp_prerelease(a: &str, b: &str) -> Ordering {
    let mut ia = a.split('.');
    let mut ib = b.split('.');
    loop {
        match (ia.next(), ib.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(pa), Some(pb)) => {
                if pa == pb {
                    continue;
                }
                match (pa.parse::<u64>(), pb.parse::<u64>()) {
                    (Ok(na), Ok(nb)) => return na.cmp(&nb),
                    (Ok(_), Err(_)) => return Ordering::Less,
                    (Err(_), Ok(_)) => return Ordering::Greater,
                    (Err(_), Err(_)) => return pa.cmp(pb),
                }
            }
        }
    }
}

/// Extrae el primer patrón tipo `v1.2.3`, `1.2.3.4` o `1.2.3-beta.1` de una salida de `--version` o tag.
pub fn parse_semver(raw: &str) -> Option<SemVer> {
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            // Evita empezar a mitad de una palabra/hash como "abc1.2"
            let valid_start = i == 0
                || !bytes[i - 1].is_ascii_alphanumeric()
                || matches!(bytes[i - 1], b'v' | b'V');
            if valid_start {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                    i += 1;
                }
                let candidate = raw[start..i].trim_end_matches('.');
                let parts: Vec<&str> = candidate.split('.').collect();
                if parts.len() >= 2
                    && parts.len() <= 4
                    && parts
                        .iter()
                        .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
                {
                    let major = parts[0].parse().ok()?;
                    let minor = parts[1].parse().ok()?;
                    let patch = parts.get(2).and_then(|p| p.parse().ok()).unwrap_or(0);
                    let has_build = parts.len() == 4;
                    let build = parts.get(3).and_then(|p| p.parse().ok()).unwrap_or(0);

                    let prerelease = if i < bytes.len() && bytes[i] == b'-' {
                        let pre_start = i + 1;
                        let mut pre_end = pre_start;
                        while pre_end < bytes.len()
                            && (bytes[pre_end].is_ascii_alphanumeric()
                                || matches!(bytes[pre_end], b'.' | b'-'))
                        {
                            pre_end += 1;
                        }
                        let pre = raw[pre_start..pre_end].trim_end_matches(['.', '-']);
                        if !pre.is_empty() && pre.bytes().any(|b| b.is_ascii_alphanumeric()) {
                            // Evita capturar separadores tipo `1.2.3-linux`? No, solo tags cortos de prerelease
                            // o cualquier sufijo semver estándar antes de whitespace.
                            let lower = pre.to_ascii_lowercase();
                            if lower.starts_with("alpha")
                                || lower.starts_with("beta")
                                || lower.starts_with("rc")
                                || lower.starts_with("pre")
                                || lower.starts_with("dev")
                                || lower.starts_with("nightly")
                                || lower.starts_with("canary")
                                || lower.starts_with("next")
                            {
                                Some(pre.to_string())
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    } else {
                        None
                    };

                    return Some(SemVer {
                        major,
                        minor,
                        patch,
                        build,
                        has_build,
                        prerelease,
                    });
                }
                continue;
            }
        }
        i += 1;
    }
    None
}

fn format_semver(v: &SemVer) -> String {
    let base = if v.has_build {
        format!("{}.{}.{}.{}", v.major, v.minor, v.patch, v.build)
    } else {
        format!("{}.{}.{}", v.major, v.minor, v.patch)
    };
    if let Some(pre) = &v.prerelease {
        format!("{base}-{pre}")
    } else {
        base
    }
}

fn github_token() -> Option<String> {
    std::env::var("GITHUB_TOKEN")
        .or_else(|_| std::env::var("GH_TOKEN"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

#[derive(Debug, Clone)]
enum FetchError {
    RateLimited,
    Http(u16),
    Network,
    InvalidJson,
}

impl FetchError {
    fn summary(&self) -> String {
        match self {
            Self::RateLimited => "rate-limit (403/429)".to_string(),
            Self::Http(code) => format!("HTTP {code}"),
            Self::Network => "network error".to_string(),
            Self::InvalidJson => "invalid response".to_string(),
        }
    }
}

fn fetch_json(url: &str, is_github: bool) -> Result<Value, FetchError> {
    if is_github {
        let until = GITHUB_RATE_LIMITED_UNTIL.load(AtomicOrdering::Relaxed);
        if until > now_epoch_secs() {
            return Err(FetchError::RateLimited);
        }
    }

    let mut req = http_agent()
        .get(url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/json");
    if is_github && let Some(token) = github_token() {
        req = req.set("Authorization", &format!("Bearer {token}"));
    }

    match req.call() {
        Ok(resp) => resp
            .into_json::<Value>()
            .map_err(|_| FetchError::InvalidJson),
        Err(ureq::Error::Status(code, _)) => {
            if code == 429 || (is_github && code == 403) {
                if is_github {
                    GITHUB_RATE_LIMITED_UNTIL.store(
                        now_epoch_secs() + GITHUB_RATE_LIMIT_BACKOFF_SECS,
                        AtomicOrdering::Relaxed,
                    );
                }
                Err(FetchError::RateLimited)
            } else {
                Err(FetchError::Http(code))
            }
        }
        Err(ureq::Error::Transport(_)) => Err(FetchError::Network),
    }
}

fn fetch_npm_latest(pkg: &str) -> Result<Option<String>, FetchError> {
    let encoded = pkg.replace('/', "%2F");
    let url = format!("https://registry.npmjs.org/{encoded}/latest");
    let json = fetch_json(&url, false)?;
    Ok(json
        .get("version")
        .and_then(Value::as_str)
        .map(ToString::to_string))
}

fn fetch_pypi_latest(pkg: &str) -> Result<Option<String>, FetchError> {
    let url = format!("https://pypi.org/pypi/{pkg}/json");
    let json = fetch_json(&url, false)?;
    Ok(json
        .get("info")
        .and_then(|info| info.get("version"))
        .and_then(Value::as_str)
        .map(ToString::to_string))
}

fn fetch_github_latest(slug: &str) -> Result<Option<String>, FetchError> {
    let url = format!("https://api.github.com/repos/{slug}/releases/latest");
    let json = fetch_json(&url, true)?;
    Ok(json
        .get("tag_name")
        .or_else(|| json.get("name"))
        .and_then(Value::as_str)
        .map(ToString::to_string))
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct CacheEntry {
    latest: String,
    checked_at: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct UpdateCache {
    entries: HashMap<String, CacheEntry>,
}

fn cache_path() -> Option<PathBuf> {
    AppConfig::config_dir().map(|d| d.join("update-cache.json"))
}

fn cache_store() -> &'static Mutex<UpdateCache> {
    static CACHE: OnceLock<Mutex<UpdateCache>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let path = cache_path();
        Mutex::new(load_json_cache(path.as_deref()))
    })
}

fn get_cached_latest(key: &str) -> Option<String> {
    let now = now_epoch_secs();
    let guard = cache_store().lock().ok()?;
    let entry = guard.entries.get(key)?;
    if now.saturating_sub(entry.checked_at) <= CACHE_TTL_SECS {
        Some(entry.latest.clone())
    } else {
        None
    }
}

fn put_cached_latest(key: &str, latest: &str) {
    let Ok(mut guard) = cache_store().lock() else {
        return;
    };
    guard.entries.insert(
        key.to_string(),
        CacheEntry {
            latest: latest.to_string(),
            checked_at: now_epoch_secs(),
        },
    );
    CACHE_DIRTY.store(true, AtomicOrdering::Release);
}

/// Vuelca en disco la caché de actualizaciones si hubo cambios desde el último guardado.
pub fn flush_update_cache() {
    if !CACHE_DIRTY.swap(false, AtomicOrdering::AcqRel) {
        return;
    }
    let Ok(guard) = cache_store().lock() else {
        return;
    };
    let path = cache_path();
    save_json_cache(path.as_deref(), &*guard);
}

/// Consulta la última versión publicada del agente, con caché TTL y fallback a GitHub Releases.
fn fetch_latest_version(
    spec: &AgentSpec,
    force_refresh: bool,
) -> Result<Option<String>, FetchError> {
    let cache_key = format!("agent:{}", spec.id);
    if !force_refresh && let Some(cached) = get_cached_latest(&cache_key) {
        return Ok(Some(cached));
    }

    let mut last_err = None;
    let primary = match &spec.version_source {
        Some(VersionSource::Npm(pkg)) => match fetch_npm_latest(pkg) {
            Ok(v) => v,
            Err(e) => {
                last_err = Some(e);
                None
            }
        },
        Some(VersionSource::PyPi(pkg)) => match fetch_pypi_latest(pkg) {
            Ok(v) => v,
            Err(e) => {
                last_err = Some(e);
                None
            }
        },
        Some(VersionSource::GitHub(slug)) => match fetch_github_latest(slug) {
            Ok(v) => v,
            Err(e) => {
                last_err = Some(e);
                None
            }
        },
        None => None,
    };

    if let Some(ver) = primary {
        put_cached_latest(&cache_key, &ver);
        return Ok(Some(ver));
    }

    if !matches!(spec.version_source, Some(VersionSource::GitHub(_)))
        && let Some(slug) = spec.github_slug()
    {
        match fetch_github_latest(slug) {
            Ok(Some(ver)) => {
                put_cached_latest(&cache_key, &ver);
                return Ok(Some(ver));
            }
            Ok(None) => {}
            Err(e) => last_err = Some(e),
        }
    }

    if let Some(err) = last_err {
        Err(err)
    } else {
        Ok(None)
    }
}

/// Compara la versión local detectada contra la última versión remota disponible.
pub fn check_update(
    spec: &AgentSpec,
    local_version: Option<&str>,
    force_refresh: bool,
) -> UpdateState {
    let Some(local_raw) = local_version else {
        return UpdateState::Unknown;
    };
    let Some(local_ver) = parse_semver(local_raw) else {
        return UpdateState::Unknown;
    };
    let remote_raw = match fetch_latest_version(spec, force_refresh) {
        Ok(Some(raw)) => raw,
        Ok(None) => return UpdateState::Unknown,
        Err(err) => return UpdateState::Error(err.summary()),
    };
    let Some(remote_ver) = parse_semver(&remote_raw) else {
        return UpdateState::Unknown;
    };

    let latest = format_semver(&remote_ver);
    if remote_ver > local_ver {
        UpdateState::Outdated { latest }
    } else {
        UpdateState::UpToDate { latest }
    }
}

/// Comprueba si hay una nueva release de Agent Hub en GitHub Releases.
pub fn check_self_update(force_refresh: bool) -> Option<String> {
    let cache_key = "self:agent-hub";
    let remote_raw = if !force_refresh {
        get_cached_latest(cache_key)
    } else {
        None
    }
    .or_else(|| {
        let ver = fetch_github_latest(SELF_REPO_SLUG).ok().flatten()?;
        put_cached_latest(cache_key, &ver);
        Some(ver)
    })?;

    let current = parse_semver(env!("CARGO_PKG_VERSION"))?;
    let latest = parse_semver(&remote_raw)?;
    if latest > current {
        Some(format_semver(&latest))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_real_world_version_strings() {
        assert_eq!(
            parse_semver("v1.2.3"),
            Some(SemVer {
                major: 1,
                minor: 2,
                patch: 3,
                build: 0,
                has_build: false,
                prerelease: None,
            })
        );
        assert_eq!(
            parse_semver("codex-cli 0.34.1"),
            Some(SemVer {
                major: 0,
                minor: 34,
                patch: 1,
                build: 0,
                has_build: false,
                prerelease: None,
            })
        );
        assert_eq!(
            parse_semver("1.2.3.4"),
            Some(SemVer {
                major: 1,
                minor: 2,
                patch: 3,
                build: 4,
                has_build: true,
                prerelease: None,
            })
        );
        assert_eq!(
            parse_semver("v2.0.0-beta.2"),
            Some(SemVer {
                major: 2,
                minor: 0,
                patch: 0,
                build: 0,
                has_build: false,
                prerelease: Some("beta.2".into()),
            })
        );
        assert_eq!(parse_semver("unknown build"), None);
    }

    #[test]
    fn compares_semver_and_prereleases_correctly() {
        assert!(parse_semver("0.10.0") > parse_semver("0.9.9"));
        assert!(parse_semver("1.2.0") == parse_semver("v1.2.0"));
        assert!(parse_semver("2.0.0") > parse_semver("1.99.99"));
        assert!(parse_semver("1.2.3.2") > parse_semver("1.2.3.1"));
        assert!(parse_semver("2.0.0-alpha.1") < parse_semver("2.0.0-beta.1"));
        assert!(parse_semver("2.0.0-rc.1") < parse_semver("2.0.0"));
        assert!(parse_semver("2.0.0-beta.2") < parse_semver("2.0.0-beta.10"));
    }
}
