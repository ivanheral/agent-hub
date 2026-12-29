#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod catalog;
mod config;
mod context_sync;
mod detector;
mod http_cache;
mod i18n;
mod icons;
mod mcp_registry;
mod mcp_sync;
mod mcp_ui;
mod runner;
mod theme;
mod ui_icons;
mod updater;

use app::AgentHubApp;
use config::AppConfig;
use eframe::egui;

fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/icon.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let (cfg, cfg_warn) = AppConfig::load();
    let initial_size = cfg
        .window_size
        .map(|[w, h]| [w.clamp(820.0, 2400.0), h.clamp(520.0, 1600.0)])
        .unwrap_or([1040.0, 780.0]);

    let title = "Agent Hub";

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(title)
        .with_inner_size(initial_size)
        .with_min_inner_size([820.0, 520.0]);

    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        title,
        options,
        Box::new(move |cc| Ok(Box::new(AgentHubApp::new(cc, cfg, cfg_warn)))),
    )
}
