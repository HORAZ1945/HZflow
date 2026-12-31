#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod config;
mod engine;
mod glass;
mod hotkey;
mod i18n;
mod injector;
mod rtl;
mod theme;
mod tray;
mod widget;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let icon_rgba = widget::build_app_icon_rgba(64);
    let icon_data = egui::IconData {
        rgba: icon_rgba,
        width: 64,
        height: 64,
    };

    // Borderless + transparent viewport so our custom Liquid Glass titlebar (–, □, ×)
    // and full window surface seamlessly share Windows Acrylic / Blur vibrancy.
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("HZFlow — Offline Voice Studio")
            .with_inner_size([960.0, 660.0])
            .with_min_inner_size([780.0, 540.0])
            .with_transparent(true)
            .with_decorations(false)
            .with_icon(std::sync::Arc::new(icon_data)),
        ..Default::default()
    };

    eframe::run_native(
        "HZFlow",
        options,
        Box::new(|cc| Ok(Box::new(app::HZFlowApp::new(cc)))),
    )
}
