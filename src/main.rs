mod app;
mod audio;
mod config;
mod engine;
mod hotkey;
mod i18n;
mod injector;
mod theme;
mod widget;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("HZFlow — Offline Voice Studio")
            .with_inner_size([960.0, 660.0])
            .with_min_inner_size([780.0, 540.0])
            .with_transparent(false)
            .with_decorations(true),
        ..Default::default()
    };

    eframe::run_native(
        "HZFlow",
        options,
        Box::new(|cc| Ok(Box::new(app::HZFlowApp::new(cc)))),
    )
}
