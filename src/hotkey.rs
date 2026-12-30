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
}

impl HotkeyListener {
    pub fn new(preset: HotkeyPreset) -> Self {
        let manager = GlobalHotKeyManager::new().ok();
        let mut listener = Self {
            manager,
            active: None,
        };
        let _ = listener.register(preset);
        listener
    }

    pub fn register(&mut self, preset: HotkeyPreset) -> Result<(), String> {
        let Some(manager) = self.manager.as_mut() else {
            return Err("Global hotkey manager unavailable".to_string());
        };

        if let Some(old) = self.active.take() {
            let _ = manager.unregister(old);
        }

        let hk = build_hotkey(preset);
        manager
            .register(hk)
            .map_err(|e| format!("Failed to register {}: {e}", preset.label()))?;
        self.active = Some(hk);
        Ok(())
    }

    pub fn poll(&self) -> Option<HotkeySignal> {
        let active_id = self.active?.id();
        let event = GlobalHotKeyEvent::receiver().try_recv().ok()?;
        if event.id != active_id {
            return None;
        }
        match event.state {
            HotKeyState::Pressed => Some(HotkeySignal::Pressed),
            HotKeyState::Released => Some(HotkeySignal::Released),
        }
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
