#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod config;
mod engine;
mod glass_win;
mod hotkey;
mod i18n;
mod injector;
mod spell;
mod theme;
mod tray;
mod widget;

use rust_glass::{Color, Options, WindowIcon, run};

pub const WINDOW_TITLE: &str = "HZFlow — Liquid Glass Voice Studio";

fn main() -> Result<(), String> {
    let icon_rgba = widget::build_app_icon_rgba(64);
    let options = Options {
        title: WINDOW_TITLE.to_string(),
        size: (1060.0, 720.0),
        min_size: Some((860.0, 580.0)),
        vsync: true,
        low_power: true,
        visible: true,
        icon: Some(WindowIcon {
            width: 64,
            height: 64,
            rgba: icon_rgba,
        }),
        title_bar_follows_theme: true,
        title_bar_colors: Some([Color::hex(0xE6EEF8), Color::hex(0x050811)]),
    };

    run(options, app::HZFlowApp::new())
}
