#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod catalog;
mod config;
mod detector;
mod runner;

use app::AgentHubApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Agent Hub — Lanzador de agentes locales")
            .with_inner_size([1060.0, 760.0])
            .with_min_inner_size([720.0, 480.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Agent Hub",
        options,
        Box::new(|cc| Ok(Box::new(AgentHubApp::new(cc)))),
    )
}
