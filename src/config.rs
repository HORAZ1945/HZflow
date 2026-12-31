use crate::theme::ThemeId;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UiLanguage {
    English,
    Persian,
}

impl Default for UiLanguage {
    fn default() -> Self {
        Self::English
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModelChoice {
    EnFa,
    Fa,
}

impl Default for ModelChoice {
    fn default() -> Self {
        Self::EnFa
    }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HotkeyPreset {
    CtrlSpace,
    AltSpace,
    CtrlShiftSpace,
    F8,
    RightAlt,
}

impl Default for HotkeyPreset {
    fn default() -> Self {
        Self::CtrlSpace
    }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HotkeyMode {
    PushToTalk,
    Toggle,
    Both,
}

impl Default for HotkeyMode {
    fn default() -> Self {
        Self::Both
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutputMode {
    AutoPaste,
    AutoPastePreserveClipboard,
    CopyOnly,
}

impl Default for OutputMode {
    fn default() -> Self {
        Self::AutoPastePreserveClipboard
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WidgetPosition {
    TopCenter,
    TopLeft,
    TopRight,
}

impl Default for WidgetPosition {
    fn default() -> Self {
        Self::TopCenter
    }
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
    pub hotkey_mode: HotkeyMode,
    pub output_mode: OutputMode,
    pub widget_always_visible: bool,
    pub widget_position: WidgetPosition,
    pub widget_scale: f32,
    pub widget_opacity: f32,
    pub sound_cues: bool,
    pub launch_on_startup: bool,
    pub listener_enabled: bool,
    /// Liquid Glass starts OFF by default until the user accepts the centered first-run prompt.
    pub liquid_glass_enabled: bool,
    pub liquid_glass_prompt_seen: bool,
    /// Stream recognized words live while holding the hotkey.
    pub live_typing: bool,
    /// Lightweight speech clarity DSP filter (80 Hz high-pass + auto clarity boost).
    pub audio_dsp_enabled: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            ui_language: UiLanguage::English,
            theme: ThemeId::MidnightObsidian,
            model: ModelChoice::EnFa,
            recognition_lang: "auto".to_string(),
            mic_device: None,
            mic_gain: 1.0,
            vad_threshold: 0.45,
            hotkey: HotkeyPreset::CtrlSpace,
            hotkey_mode: HotkeyMode::Both,
            output_mode: OutputMode::AutoPastePreserveClipboard,
            widget_always_visible: true,
            widget_position: WidgetPosition::TopCenter,
            widget_scale: 1.0,
            widget_opacity: 0.94,
            sound_cues: true,
            launch_on_startup: false,
            listener_enabled: true,
            liquid_glass_enabled: false,
            liquid_glass_prompt_seen: false,
            live_typing: true,
            audio_dsp_enabled: true,
        }
    }
}

impl AppConfig {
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
