#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod catalog;
mod config;
mod detector;
mod icons;
mod runner;
mod ui_icons;
mod updater;

use app::AgentHubApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Agent Hub")
            .with_inner_size([1180.0, 720.0])
            .with_min_inner_size([740.0, 480.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Agent Hub",
        options,
        Box::new(|cc| Ok(Box::new(AgentHubApp::new(cc)))),
    )
}
