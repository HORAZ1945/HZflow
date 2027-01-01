use crate::theme::ThemeId;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum UiLanguage {
    #[default]
    English,
    Persian,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ModelChoice {
    #[default]
    EnFa,
    Fa,
}

impl ModelChoice {
    pub fn filename(self) -> &'static str {
        match self {
            Self::EnFa => "en-fa.tzf",
            Self::Fa => "fa.tzf",
        }
    }

    pub fn label_en(self) -> &'static str {
        match self {
            Self::EnFa => "Persian + English (en-fa.tzf)",
            Self::Fa => "Persian Only (fa.tzf)",
        }
    }

    pub fn label_fa(self) -> &'static str {
        match self {
            Self::EnFa => "فارسی + انگلیسی (en-fa.tzf)",
            Self::Fa => "فقط فارسی (fa.tzf)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum HotkeyPreset {
    #[default]
    CtrlSpace,
    AltSpace,
    CtrlShiftSpace,
    F8,
    RightAlt,
}

impl HotkeyPreset {
    pub const ALL: &'static [HotkeyPreset] = &[
        HotkeyPreset::CtrlSpace,
        HotkeyPreset::AltSpace,
        HotkeyPreset::CtrlShiftSpace,
        HotkeyPreset::F8,
        HotkeyPreset::RightAlt,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::CtrlSpace => "Ctrl + Space",
            Self::AltSpace => "Alt + Space",
            Self::CtrlShiftSpace => "Ctrl + Shift + Space",
            Self::F8 => "F8",
            Self::RightAlt => "Right Alt",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum HotkeyMode {
    PushToTalk,
    Toggle,
    #[default]
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum OutputMode {
    AutoPaste,
    #[default]
    AutoPastePreserveClipboard,
    CopyOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum WidgetPosition {
    #[default]
    TopCenter,
    TopLeft,
    TopRight,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub ui_language: UiLanguage,
    pub theme: ThemeId,
    pub model: ModelChoice,
    pub recognition_lang: String,
    pub mic_device: Option<String>,
    pub mic_gain: f32,
    pub vad_threshold: f32,
    pub hotkey: HotkeyPreset,
    pub custom_hotkey: Option<String>,
    pub hotkey_mode: HotkeyMode,
    pub output_mode: OutputMode,
    pub widget_always_visible: bool,
    pub widget_position: WidgetPosition,
    pub widget_scale: f32,
    pub widget_opacity: f32,
    pub sound_cues: bool,
    pub launch_on_startup: bool,
    pub listener_enabled: bool,
    pub liquid_glass: bool,
    pub glass_prompt_seen: bool,
    pub glass_tint: f32,
    pub reduce_motion: bool,
    pub live_typing: bool,
    pub spell_fix: bool,
    pub dsp_enabled: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            ui_language: UiLanguage::English,
            theme: ThemeId::EmberNoir,
            model: ModelChoice::EnFa,
            recognition_lang: "auto".to_string(),
            mic_device: None,
            mic_gain: 1.0,
            vad_threshold: 0.45,
            hotkey: HotkeyPreset::CtrlSpace,
            custom_hotkey: None,
            hotkey_mode: HotkeyMode::Both,
            output_mode: OutputMode::AutoPastePreserveClipboard,
            widget_always_visible: true,
            widget_position: WidgetPosition::TopCenter,
            widget_scale: 1.0,
            widget_opacity: 0.92,
            sound_cues: true,
            launch_on_startup: false,
            listener_enabled: true,
            liquid_glass: true,
            glass_prompt_seen: false,
            glass_tint: 0.18,
            reduce_motion: false,
            live_typing: true,
            spell_fix: true,
            dsp_enabled: true,
        }
    }
}

impl AppConfig {
    pub fn active_hotkey_label(&self) -> String {
        self.custom_hotkey
            .clone()
            .unwrap_or_else(|| self.hotkey.label().to_string())
    }

    pub fn config_path() -> PathBuf {
        if let Some(proj) = ProjectDirs::from("com", "hzflow", "HZFlow") {
            proj.config_dir().join("config.json")
        } else {
            PathBuf::from("hzflow_config.json")
        }
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }
}
