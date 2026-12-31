use egui::{Color32, Rounding, Stroke, Visuals};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeId {
    MidnightObsidian,
    NeonPulse,
    EmeraldStudio,
    WarmAmber,
    CleanDaylight,
}

impl Default for ThemeId {
    fn default() -> Self {
        Self::MidnightObsidian
    }
}

impl ThemeId {
    pub const ALL: &'static [ThemeId] = &[
        ThemeId::MidnightObsidian,
        ThemeId::NeonPulse,
        ThemeId::EmeraldStudio,
        ThemeId::WarmAmber,
        ThemeId::CleanDaylight,
    ];

    pub fn name_en(self) -> &'static str {
        match self {
            Self::MidnightObsidian => "Hex Obsidian",
            Self::NeonPulse => "Neon Pulse",
            Self::EmeraldStudio => "Emerald Studio",
            Self::WarmAmber => "Warm Amber",
            Self::CleanDaylight => "Clean Daylight",
        }
    }

    pub fn name_fa(self) -> &'static str {
        match self {
            Self::MidnightObsidian => "تیره ابسیدین (Hex)",
            Self::NeonPulse => "نئون سایبری",
            Self::EmeraldStudio => "استودیو زمردی",
            Self::WarmAmber => "کهربایی گرم",
            Self::CleanDaylight => "روز روشن",
        }
    }

    pub fn palette(self) -> ThemePalette {
        match self {
            Self::MidnightObsidian => ThemePalette {
                is_dark: true,
                bg: Color32::from_rgb(12, 12, 14),
                sidebar: Color32::from_rgb(8, 8, 10),
                card: Color32::from_rgb(20, 20, 24),
                card_hover: Color32::from_rgb(29, 29, 35),
                border: Color32::from_rgb(39, 39, 46),
                text: Color32::from_rgb(244, 244, 246),
                muted: Color32::from_rgb(142, 142, 154),
                accent: Color32::from_rgb(228, 228, 236),
                accent_glow: Color32::from_rgb(255, 255, 255),
                success: Color32::from_rgb(52, 211, 153),
                danger: Color32::from_rgb(248, 113, 113),
                warning: Color32::from_rgb(251, 191, 36),
                pill_bg: Color32::from_rgba_unmultiplied(12, 12, 16, 214),
            },
            Self::NeonPulse => ThemePalette {
                is_dark: true,
                bg: Color32::from_rgb(12, 10, 24),
                sidebar: Color32::from_rgb(19, 14, 38),
                card: Color32::from_rgb(27, 20, 52),
                card_hover: Color32::from_rgb(38, 28, 70),
                border: Color32::from_rgb(66, 48, 112),
                text: Color32::from_rgb(242, 238, 255),
                muted: Color32::from_rgb(168, 152, 210),
                accent: Color32::from_rgb(217, 70, 239),
                accent_glow: Color32::from_rgb(34, 211, 238),
                success: Color32::from_rgb(45, 212, 191),
                danger: Color32::from_rgb(251, 113, 133),
                warning: Color32::from_rgb(250, 204, 21),
                pill_bg: Color32::from_rgba_unmultiplied(17, 12, 34, 216),
            },
            Self::EmeraldStudio => ThemePalette {
                is_dark: true,
                bg: Color32::from_rgb(10, 18, 17),
                sidebar: Color32::from_rgb(14, 26, 24),
                card: Color32::from_rgb(20, 36, 33),
                card_hover: Color32::from_rgb(27, 48, 44),
                border: Color32::from_rgb(40, 74, 67),
                text: Color32::from_rgb(232, 248, 243),
                muted: Color32::from_rgb(138, 178, 168),
                accent: Color32::from_rgb(16, 185, 129),
                accent_glow: Color32::from_rgb(52, 211, 153),
                success: Color32::from_rgb(74, 222, 128),
                danger: Color32::from_rgb(248, 113, 113),
                warning: Color32::from_rgb(251, 191, 36),
                pill_bg: Color32::from_rgba_unmultiplied(12, 22, 20, 216),
            },
            Self::WarmAmber => ThemePalette {
                is_dark: true,
                bg: Color32::from_rgb(20, 16, 13),
                sidebar: Color32::from_rgb(28, 22, 18),
                card: Color32::from_rgb(38, 30, 24),
                card_hover: Color32::from_rgb(50, 39, 31),
                border: Color32::from_rgb(76, 58, 44),
                text: Color32::from_rgb(250, 242, 232),
                muted: Color32::from_rgb(186, 164, 142),
                accent: Color32::from_rgb(245, 158, 11),
                accent_glow: Color32::from_rgb(251, 191, 36),
                success: Color32::from_rgb(74, 222, 128),
                danger: Color32::from_rgb(248, 113, 113),
                warning: Color32::from_rgb(253, 224, 71),
                pill_bg: Color32::from_rgba_unmultiplied(24, 19, 15, 216),
            },
            Self::CleanDaylight => ThemePalette {
                is_dark: false,
                bg: Color32::from_rgb(245, 247, 251),
                sidebar: Color32::from_rgb(255, 255, 255),
                card: Color32::from_rgb(255, 255, 255),
                card_hover: Color32::from_rgb(239, 243, 250),
                border: Color32::from_rgb(218, 225, 238),
                text: Color32::from_rgb(20, 26, 40),
                muted: Color32::from_rgb(96, 109, 135),
                accent: Color32::from_rgb(37, 99, 235),
                accent_glow: Color32::from_rgb(59, 130, 246),
                success: Color32::from_rgb(16, 163, 114),
                danger: Color32::from_rgb(220, 38, 38),
                warning: Color32::from_rgb(217, 119, 6),
                pill_bg: Color32::from_rgba_unmultiplied(245, 247, 252, 224),
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub bg: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub card_hover: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_glow: Color32,
    pub success: Color32,
    pub danger: Color32,
    pub warning: Color32,
    pub pill_bg: Color32,
}

impl ThemePalette {
    pub fn apply(&self, ctx: &egui::Context) {
        let mut visuals = if self.is_dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };

        visuals.panel_fill = self.bg;
        visuals.window_fill = self.card;
        visuals.extreme_bg_color = self.sidebar;
        visuals.faint_bg_color = self.card;
        visuals.window_rounding = Rounding::same(12.0);
        visuals.menu_rounding = Rounding::same(8.0);

        visuals.widgets.noninteractive.bg_fill = self.card;
        visuals.widgets.noninteractive.weak_bg_fill = self.card;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.text);
        visuals.widgets.noninteractive.rounding = Rounding::same(8.0);

        visuals.widgets.inactive.bg_fill = self.card;
        visuals.widgets.inactive.weak_bg_fill = self.card;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, self.border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, self.text);
        visuals.widgets.inactive.rounding = Rounding::same(8.0);

        visuals.widgets.hovered.bg_fill = self.card_hover;
        visuals.widgets.hovered.weak_bg_fill = self.card_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, self.accent);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, self.text);
        visuals.widgets.hovered.rounding = Rounding::same(8.0);

        let active_fg = if self.is_dark && self.accent.r() > 200 && self.accent.g() > 200 {
            Color32::from_rgb(12, 12, 14)
        } else {
            Color32::WHITE
        };

        visuals.widgets.active.bg_fill = self.accent;
        visuals.widgets.active.weak_bg_fill = self.accent;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0, self.accent_glow);
        visuals.widgets.active.fg_stroke = Stroke::new(1.2, active_fg);
        visuals.widgets.active.rounding = Rounding::same(8.0);

        visuals.selection.bg_fill = self.accent;
        visuals.selection.stroke = Stroke::new(1.0, active_fg);

        ctx.set_visuals(visuals);
    }
}
