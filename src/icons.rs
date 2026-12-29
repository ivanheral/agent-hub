use crate::config::AppConfig;
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Devuelve los bytes PNG embebidos para cada agente del catálogo integrado.
fn logo_bytes(id: &str) -> Option<&'static [u8]> {
    match id {
        "pi" => Some(include_bytes!("../assets/logos/pi.png")),
        "hermes" => Some(include_bytes!("../assets/logos/hermes.png")),
        "opencode" => Some(include_bytes!("../assets/logos/opencode.png")),
        "aider" => Some(include_bytes!("../assets/logos/aider.png")),
        "goose" => Some(include_bytes!("../assets/logos/goose.png")),
        "crush" => Some(include_bytes!("../assets/logos/crush.png")),
        "codex" => Some(include_bytes!("../assets/logos/codex.png")),
        "gemini" => Some(include_bytes!("../assets/logos/gemini.png")),
        "claude" => Some(include_bytes!("../assets/logos/claude.png")),
        "qwen" => Some(include_bytes!("../assets/logos/qwen.png")),
        "vibe" => Some(include_bytes!("../assets/logos/vibe.png")),
        "kimi" => Some(include_bytes!("../assets/logos/kimi.png")),
        "openclaw" => Some(include_bytes!("../assets/logos/openclaw.png")),
        "zeroclaw" => Some(include_bytes!("../assets/logos/zeroclaw.png")),
        "nanoclaw" => Some(include_bytes!("../assets/logos/nanoclaw.png")),
        "nanobot" => Some(include_bytes!("../assets/logos/nanobot.png")),
        "interpreter" => Some(include_bytes!("../assets/logos/interpreter.png")),
        _ => None,
    }
}

fn resolve_custom_icon_path(raw: &str) -> PathBuf {
    let candidate = Path::new(raw);
    if candidate.is_absolute() {
        return candidate.to_path_buf();
    }
    AppConfig::config_dir()
        .map(|d| d.join(candidate))
        .unwrap_or_else(|| candidate.to_path_buf())
}

/// Caché de texturas de logotipos cargadas en GPU (embebidos y personalizados desde `agents.json`).
#[derive(Default)]
pub struct LogoCache {
    textures: HashMap<String, TextureHandle>,
    missing: HashSet<String>,
}

impl LogoCache {
    pub fn clear(&mut self) {
        self.textures.clear();
        self.missing.clear();
    }

    pub fn get(
        &mut self,
        ctx: &egui::Context,
        id: &str,
        custom_icon: Option<&str>,
    ) -> Option<&TextureHandle> {
        let key = if let Some(path) = custom_icon.filter(|s| !s.trim().is_empty()) {
            format!("{id}::{path}")
        } else {
            id.to_string()
        };

        if self.missing.contains(&key) {
            return None;
        }

        if !self.textures.contains_key(&key) {
            let bytes = if let Some(raw_path) = custom_icon.filter(|s| !s.trim().is_empty()) {
                let path = resolve_custom_icon_path(raw_path);
                fs::read(path)
                    .ok()
                    .or_else(|| logo_bytes(id).map(|b| b.to_vec()))
            } else {
                logo_bytes(id).map(|b| b.to_vec())
            };

            let Some(bytes) = bytes else {
                self.missing.insert(key);
                return None;
            };

            let Ok(img) = image::load_from_memory(&bytes) else {
                self.missing.insert(key);
                return None;
            };
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let color_image = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            let texture =
                ctx.load_texture(format!("logo_{key}"), color_image, TextureOptions::LINEAR);
            self.textures.insert(key.clone(), texture);
        }

        self.textures.get(&key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_builtin_agents_have_embedded_logos() {
        for agent in crate::catalog::builtin_catalog() {
            assert!(
                logo_bytes(&agent.id).is_some(),
                "Falta logotipo embebido en icons.rs para el agente '{}'",
                agent.id
            );
        }
    }
}
