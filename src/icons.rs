use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use std::collections::HashMap;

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

/// Caché de texturas de logotipos cargadas en GPU.
#[derive(Default)]
pub struct LogoCache {
    textures: HashMap<String, TextureHandle>,
}

impl LogoCache {
    pub fn get(&mut self, ctx: &egui::Context, id: &str) -> Option<&TextureHandle> {
        if !self.textures.contains_key(id) {
            let bytes = logo_bytes(id)?;
            let image = image::load_from_memory(bytes).ok()?.to_rgba8();
            let size = [image.width() as usize, image.height() as usize];
            let color_image = ColorImage::from_rgba_unmultiplied(size, image.as_raw());
            let texture = ctx.load_texture(
                format!("logo_{id}"),
                color_image,
                TextureOptions::LINEAR,
            );
            self.textures.insert(id.to_string(), texture);
        }
        self.textures.get(id)
    }
}
