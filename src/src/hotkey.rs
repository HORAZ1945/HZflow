use crate::config::HotkeyPreset;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

pub enum HotkeySignal {
    Pressed,
    Released,
}

pub struct HotkeyListener {
    manager: Option<GlobalHotKeyManager>,
    active: Option<HotKey>,
    is_held: bool,
}

impl HotkeyListener {
    pub fn new(preset: HotkeyPreset, custom_label: Option<&str>) -> Self {
        let manager = GlobalHotKeyManager::new().ok();
        let mut listener = Self {
            manager,
            active: None,
            is_held: false,
        };
        if let Some(lbl) = custom_label {
            if listener.register_label(lbl).is_err() {
                let _ = listener.register(preset);
            }
        } else {
            let _ = listener.register(preset);
        }
        listener
    }

    pub fn register(&mut self, preset: HotkeyPreset) -> Result<(), String> {
        self.register_hotkey(build_hotkey(preset), preset.label())
    }

    pub fn register_label(&mut self, label: &str) -> Result<(), String> {
        let hk = parse_hotkey_label(label)
            .ok_or_else(|| format!("Unsupported shortcut: {label}"))?;
        self.register_hotkey(hk, label)
    }

    fn register_hotkey(&mut self, hk: HotKey, label: &str) -> Result<(), String> {
        let Some(manager) = self.manager.as_mut() else {
            return Err("Global hotkey manager unavailable".to_string());
        };

        if let Some(old) = self.active.take() {
            let _ = manager.unregister(old);
        }

        manager
            .register(hk)
            .map_err(|e| format!("Failed to register {label}: {e}"))?;
        self.active = Some(hk);
        self.is_held = false;
        Ok(())
    }

    /// Polls global hotkey events while suppressing OS auto-repeat `Pressed` events
    /// for any held shortcut (Ctrl+Space, Ctrl+S, Ctrl+D, Ctrl+A, Ctrl+K, etc.).
    pub fn poll(&mut self) -> Option<HotkeySignal> {
        let active_id = self.active?.id();
        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if event.id != active_id {
                continue;
            }
            match event.state {
                HotKeyState::Pressed => {
                    if !self.is_held {
                        self.is_held = true;
                        return Some(HotkeySignal::Pressed);
                    }
                    // Ignore repeated OS Pressed events while physically held
                }
                HotKeyState::Released => {
                    if self.is_held {
                        self.is_held = false;
                        return Some(HotkeySignal::Released);
                    }
                }
            }
        }
        None
    }
}

fn build_hotkey(preset: HotkeyPreset) -> HotKey {
    match preset {
        HotkeyPreset::CtrlSpace => HotKey::new(Some(Modifiers::CONTROL), Code::Space),
        HotkeyPreset::AltSpace => HotKey::new(Some(Modifiers::ALT), Code::Space),
        HotkeyPreset::CtrlShiftSpace => {
            HotKey::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::Space)
        }
        HotkeyPreset::F8 => HotKey::new(None, Code::F8),
        HotkeyPreset::RightAlt => HotKey::new(None, Code::AltRight),
    }
}

pub fn parse_hotkey_label(label: &str) -> Option<HotKey> {
    let mut mods = Modifiers::empty();
    let mut code: Option<Code> = None;

    for raw in label.split('+') {
        let part = raw.trim().to_ascii_lowercase();
        match part.as_str() {
            "ctrl" | "control" => mods |= Modifiers::CONTROL,
            "alt" => mods |= Modifiers::ALT,
            "shift" => mods |= Modifiers::SHIFT,
            "win" | "super" | "meta" | "cmd" => mods |= Modifiers::SUPER,
            "right alt" | "ralt" => code = Some(Code::AltRight),
            "right ctrl" | "rctrl" => code = Some(Code::ControlRight),
            "space" => code = Some(Code::Space),
            "enter" | "return" => code = Some(Code::Enter),
            "tab" => code = Some(Code::Tab),
            "escape" | "esc" => code = Some(Code::Escape),
            "backspace" => code = Some(Code::Backspace),
            "insert" => code = Some(Code::Insert),
            "delete" | "del" => code = Some(Code::Delete),
            "home" => code = Some(Code::Home),
            "end" => code = Some(Code::End),
            "pageup" => code = Some(Code::PageUp),
            "pagedown" => code = Some(Code::PageDown),
            "f1" => code = Some(Code::F1),
            "f2" => code = Some(Code::F2),
            "f3" => code = Some(Code::F3),
            "f4" => code = Some(Code::F4),
            "f5" => code = Some(Code::F5),
            "f6" => code = Some(Code::F6),
            "f7" => code = Some(Code::F7),
            "f8" => code = Some(Code::F8),
            "f9" => code = Some(Code::F9),
            "f10" => code = Some(Code::F10),
            "f11" => code = Some(Code::F11),
            "f12" => code = Some(Code::F12),
            "a" => code = Some(Code::KeyA),
            "b" => code = Some(Code::KeyB),
            "c" => code = Some(Code::KeyC),
            "d" => code = Some(Code::KeyD),
            "e" => code = Some(Code::KeyE),
            "f" => code = Some(Code::KeyF),
            "g" => code = Some(Code::KeyG),
            "h" => code = Some(Code::KeyH),
            "i" => code = Some(Code::KeyI),
            "j" => code = Some(Code::KeyJ),
            "k" => code = Some(Code::KeyK),
            "l" => code = Some(Code::KeyL),
            "m" => code = Some(Code::KeyM),
            "n" => code = Some(Code::KeyN),
            "o" => code = Some(Code::KeyO),
            "p" => code = Some(Code::KeyP),
            "q" => code = Some(Code::KeyQ),
            "r" => code = Some(Code::KeyR),
            "s" => code = Some(Code::KeyS),
            "t" => code = Some(Code::KeyT),
            "u" => code = Some(Code::KeyU),
            "v" => code = Some(Code::KeyV),
            "w" => code = Some(Code::KeyW),
            "x" => code = Some(Code::KeyX),
            "y" => code = Some(Code::KeyY),
            "z" => code = Some(Code::KeyZ),
            "0" => code = Some(Code::Digit0),
            "1" => code = Some(Code::Digit1),
            "2" => code = Some(Code::Digit2),
            "3" => code = Some(Code::Digit3),
            "4" => code = Some(Code::Digit4),
            "5" => code = Some(Code::Digit5),
            "6" => code = Some(Code::Digit6),
            "7" => code = Some(Code::Digit7),
            "8" => code = Some(Code::Digit8),
            "9" => code = Some(Code::Digit9),
            _ => {}
        }
    }

    let c = code?;
    let opt_mods = if mods.is_empty() { None } else { Some(mods) };
    Some(HotKey::new(opt_mods, c))
}
