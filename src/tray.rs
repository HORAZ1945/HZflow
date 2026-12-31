use crate::widget::build_app_icon_rgba;
use crossbeam_channel::{Receiver, unbounded};
use std::thread;
use std::time::Duration;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub enum TrayAction {
    OpenWindow,
    ToggleListener,
    Quit,
}

#[cfg(target_os = "windows")]
fn restore_main_window() {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::null;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow,
    };

    let title: Vec<u16> = OsStr::new("HZFlow — Liquid Glass Voice Studio")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let hwnd = FindWindowW(null(), title.as_ptr());
        if !hwnd.is_null() {
            ShowWindow(hwnd, SW_SHOW);
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn restore_main_window() {}

pub struct SystemTray {
    _tray: Option<TrayIcon>,
    rx: Receiver<TrayAction>,
}

impl SystemTray {
    pub fn new() -> Self {
        let menu = Menu::new();
        let item_open = MenuItem::new("Open HZFlow", true, None);
        let item_toggle = MenuItem::new("Pause / Resume Listener", true, None);
        let item_quit = MenuItem::new("Quit HZFlow", true, None);

        let id_open: MenuId = item_open.id().clone();
        let id_toggle: MenuId = item_toggle.id().clone();
        let id_quit: MenuId = item_quit.id().clone();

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

        let (tx, rx) = unbounded::<TrayAction>();

        // Dedicated background thread so tray Open / Double-Click / Quit work IMMEDIATELY
        // even when the rust-glass/wgpu main window is hidden and App::update() is asleep!
        thread::spawn(move || {
            loop {
                while let Ok(event) = MenuEvent::receiver().try_recv() {
                    if event.id == id_open {
                        restore_main_window();
                        let _ = tx.send(TrayAction::OpenWindow);
                    } else if event.id == id_toggle {
                        let _ = tx.send(TrayAction::ToggleListener);
                    } else if event.id == id_quit {
                        std::process::exit(0);
                    }
                }

                while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
                    match ev {
                        TrayIconEvent::DoubleClick { .. } => {
                            restore_main_window();
                            let _ = tx.send(TrayAction::OpenWindow);
                        }
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } => {
                            restore_main_window();
                            let _ = tx.send(TrayAction::OpenWindow);
                        }
                        _ => {}
                    }
                }

                thread::sleep(Duration::from_millis(30));
            }
        });

        Self { _tray: tray, rx }
    }

    pub fn poll(&self) -> Option<TrayAction> {
        self.rx.try_recv().ok()
    }
}
