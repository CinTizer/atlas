#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod agent;
mod app;
mod backend;
mod dev;
mod icons;
mod mail;
mod markdown;
mod model;
mod theme;
mod views;
mod widgets;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Atlas — AI Agent")
            .with_inner_size([1240.0, 800.0])
            .with_min_inner_size([920.0, 620.0]),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };

    eframe::run_native(
        "Atlas",
        options,
        Box::new(|cc| {
            theme::setup(&cc.egui_ctx);
            Ok(Box::new(app::AtlasApp::new()))
        }),
    )
}
