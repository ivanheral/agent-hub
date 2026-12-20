use crate::catalog::{AgentSpec, VersionSource};
use serde_json::Value;
use std::time::Duration;

/// Estado de actualización de un agente instalado respecto a la última versión publicada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateState {
    Checking,
    UpToDate { latest: String },
    Outdated { latest: String },
    Unknown,
}

/// Versión semántica simplificada (`major.minor.patch`) para comparar cadenas reales.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

/// Extrae el primer patrón tipo `v1.2.3` o `1.2` de una salida de `--version` o tag.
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
                    && parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
                {
                    let major = parts[0].parse().ok()?;
                    let minor = parts[1].parse().ok()?;
                    let patch = parts.get(2).and_then(|p| p.parse().ok()).unwrap_or(0);
                    return Some(SemVer {
                        major,
                        minor,
                        patch,
                    });
                }
                continue;
            }
        }
        i += 1;
    }
    None
}

fn format_semver(v: SemVer) -> String {
    format!("{}.{}.{}", v.major, v.minor, v.patch)
}

fn fetch_json(url: &str) -> Option<Value> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(4))
        .timeout_read(Duration::from_secs(5))
        .build();

    let resp = agent
        .get(url)
        .set("User-Agent", "agent-hub/0.1")
        .set("Accept", "application/json")
        .call()
        .ok()?;
    resp.into_json::<Value>().ok()
}

fn fetch_npm_latest(pkg: &str) -> Option<String> {
    let encoded = pkg.replace('/', "%2F");
    let url = format!("https://registry.npmjs.org/{encoded}/latest");
    let json = fetch_json(&url)?;
    json.get("version")?.as_str().map(ToString::to_string)
}

fn fetch_pypi_latest(pkg: &str) -> Option<String> {
    let url = format!("https://pypi.org/pypi/{pkg}/json");
    let json = fetch_json(&url)?;
    json.get("info")?
        .get("version")?
        .as_str()
        .map(ToString::to_string)
}

fn fetch_github_latest(slug: &str) -> Option<String> {
    let url = format!("https://api.github.com/repos/{slug}/releases/latest");
    let json = fetch_json(&url)?;
    json.get("tag_name")
        .or_else(|| json.get("name"))
        .and_then(|v| v.as_str())
        .map(ToString::to_string)
}

/// Consulta la última versión publicada del agente, con fallback a GitHub Releases.
pub fn fetch_latest_version(spec: &AgentSpec) -> Option<String> {
    let primary = match &spec.version_source {
        Some(VersionSource::Npm(pkg)) => fetch_npm_latest(pkg),
        Some(VersionSource::PyPi(pkg)) => fetch_pypi_latest(pkg),
        Some(VersionSource::GitHub(slug)) => fetch_github_latest(slug),
        None => None,
    };

    if primary.is_some() {
        return primary;
    }

    if !matches!(spec.version_source, Some(VersionSource::GitHub(_))) {
        if let Some(slug) = spec.github_slug() {
            return fetch_github_latest(slug);
        }
    }

    None
}

/// Compara la versión local detectada contra la última versión remota disponible.
pub fn check_update(spec: &AgentSpec, local_version: Option<&str>) -> UpdateState {
    let Some(local_raw) = local_version else {
        return UpdateState::Unknown;
    };
    let Some(local_ver) = parse_semver(local_raw) else {
        return UpdateState::Unknown;
    };
    let Some(remote_raw) = fetch_latest_version(spec) else {
        return UpdateState::Unknown;
    };
    let Some(remote_ver) = parse_semver(&remote_raw) else {
        return UpdateState::Unknown;
    };

    let latest = format_semver(remote_ver);
    if remote_ver > local_ver {
        UpdateState::Outdated { latest }
    } else {
        UpdateState::UpToDate { latest }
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
                patch: 3
            })
        );
        assert_eq!(
            parse_semver("codex-cli 0.34.1"),
            Some(SemVer {
                major: 0,
                minor: 34,
                patch: 1
            })
        );
        assert_eq!(
            parse_semver("aider 0.82.0\n"),
            Some(SemVer {
                major: 0,
                minor: 82,
                patch: 0
            })
        );
        assert_eq!(
            parse_semver("2.1"),
            Some(SemVer {
                major: 2,
                minor: 1,
                patch: 0
            })
        );
        assert_eq!(parse_semver("unknown build"), None);
    }

    #[test]
    fn compares_semver_correctly() {
        assert!(parse_semver("0.10.0") > parse_semver("0.9.9"));
        assert!(parse_semver("1.2.0") == parse_semver("v1.2.0"));
        assert!(parse_semver("2.0.0") > parse_semver("1.99.99"));
    }
}
