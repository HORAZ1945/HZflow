use crate::widget::build_app_icon_rgba;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub enum TrayAction {
    OpenWindow,
    ToggleListener,
    Quit,
}

pub struct SystemTray {
    _tray: Option<TrayIcon>,
    id_open: MenuId,
    id_toggle: MenuId,
    id_quit: MenuId,
}

impl SystemTray {
    pub fn new() -> Self {
        let menu = Menu::new();
        let item_open = MenuItem::new("Open HZFlow", true, None);
        let item_toggle = MenuItem::new("Pause / Resume Listener", true, None);
        let item_quit = MenuItem::new("Quit HZFlow", true, None);

        let id_open = item_open.id().clone();
        let id_toggle = item_toggle.id().clone();
        let id_quit = item_quit.id().clone();

        let _ = menu.append(&item_open);
        let _ = menu.append(&item_toggle);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&item_quit);

        let icon_rgba = build_app_icon_rgba(32);
        let tray = Icon::from_rgba(icon_rgba, 32, 32).ok().and_then(|icon| {
            TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_tooltip("HZFlow — Offline Voice Studio")
                .with_icon(icon)
                .build()
                .ok()
        });

        Self {
            _tray: tray,
            id_open,
            id_toggle,
            id_quit,
        }
    }

    pub fn poll(&self) -> Option<TrayAction> {
        if let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == self.id_open {
                return Some(TrayAction::OpenWindow);
            }
            if event.id == self.id_toggle {
                return Some(TrayAction::ToggleListener);
            }
            if event.id == self.id_quit {
                return Some(TrayAction::Quit);
            }
        }

        if let Ok(TrayIconEvent::DoubleClick { .. }) = TrayIconEvent::receiver().try_recv() {
            return Some(TrayAction::OpenWindow);
        }

        None
    }
}
