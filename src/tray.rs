use crate::build_app_icon_rgba;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

pub enum TrayAction {
    ShowWindow,
    ToggleListener,
    Quit,
}

pub struct SystemTray {
    _tray: Option<TrayIcon>,
    show_id: Option<tray_icon::menu::MenuId>,
    toggle_id: Option<tray_icon::menu::MenuId>,
    quit_id: Option<tray_icon::menu::MenuId>,
}

impl SystemTray {
    pub fn new() -> Self {
        let menu = Menu::new();
        let show_item = MenuItem::new("Open HZFlow", true, None);
        let toggle_item = MenuItem::new("Pause / Resume Listener", true, None);
        let sep = PredefinedMenuItem::separator();
        let quit_item = MenuItem::new("Quit HZFlow", true, None);

        let show_id = show_item.id().clone();
        let toggle_id = toggle_item.id().clone();
        let quit_id = quit_item.id().clone();

        let _ = menu.append(&show_item);
        let _ = menu.append(&toggle_item);
        let _ = menu.append(&sep);
        let _ = menu.append(&quit_item);

        let icon_rgba = build_app_icon_rgba(32);
        let tray = Icon::from_rgba(icon_rgba, 32, 32).ok().and_then(|icon| {
            TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_tooltip("HZFlow — Offline Voice Studio (Ctrl+Space)")
                .with_icon(icon)
                .build()
                .ok()
        });

        Self {
            _tray: tray,
            show_id: Some(show_id),
            toggle_id: Some(toggle_id),
            quit_id: Some(quit_id),
        }
    }

    pub fn poll(&self) -> Option<TrayAction> {
        let event = MenuEvent::receiver().try_recv().ok()?;
        if self.show_id.as_ref() == Some(&event.id) {
            Some(TrayAction::ShowWindow)
        } else if self.toggle_id.as_ref() == Some(&event.id) {
            Some(TrayAction::ToggleListener)
        } else if self.quit_id.as_ref() == Some(&event.id) {
            Some(TrayAction::Quit)
        } else {
            None
        }
    }
}
