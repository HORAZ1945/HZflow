use eframe::egui::{self, Color32, Rounding, Stroke, Visuals};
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
            Self::CleanDaylight => "روشن مینیمال",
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
                pill_bg: Color32::from_rgba_unmultiplied(12, 12, 16, 208),
            },
            Self::NeonPulse => ThemePalette {
                is_dark: true,
                bg: Color32::from_rgb(13, 10, 26),
                sidebar: Color32::from_rgb(18, 12, 36),
                card: Color32::from_rgb(27, 19, 52),
                card_hover: Color32::from_rgb(37, 26, 70),
                border: Color32::from_rgb(68, 44, 120),
                text: Color32::from_rgb(242, 237, 255),
                muted: Color32::from_rgb(168, 152, 210),
                accent: Color32::from_rgb(192, 38, 211),
                accent_glow: Color32::from_rgb(232, 121, 249),
                success: Color32::from_rgb(45, 212, 191),
                danger: Color32::from_rgb(251, 113, 133),
                warning: Color32::from_rgb(250, 204, 21),
                pill_bg: Color32::from_rgba_unmultiplied(17, 12, 34, 206),
            },
            Self::EmeraldStudio => ThemePalette {
                is_dark: true,
                bg: Color32::from_rgb(10, 18, 17),
                sidebar: Color32::from_rgb(13, 25, 23),
                card: Color32::from_rgb(19, 36, 33),
                card_hover: Color32::from_rgb(25, 48, 44),
                border: Color32::from_rgb(40, 74, 67),
                text: Color32::from_rgb(234, 248, 245),
                muted: Color32::from_rgb(142, 179, 170),
                accent: Color32::from_rgb(16, 185, 129),
                accent_glow: Color32::from_rgb(52, 211, 153),
                success: Color32::from_rgb(74, 222, 128),
                danger: Color32::from_rgb(248, 113, 113),
                warning: Color32::from_rgb(251, 191, 36),
                pill_bg: Color32::from_rgba_unmultiplied(12, 22, 20, 206),
            },
            Self::WarmAmber => ThemePalette {
                is_dark: true,
                bg: Color32::from_rgb(19, 15, 12),
                sidebar: Color32::from_rgb(27, 21, 17),
                card: Color32::from_rgb(38, 30, 24),
                card_hover: Color32::from_rgb(51, 40, 31),
                border: Color32::from_rgb(79, 61, 46),
                text: Color32::from_rgb(250, 243, 235),
                muted: Color32::from_rgb(186, 165, 144),
                accent: Color32::from_rgb(245, 158, 11),
                accent_glow: Color32::from_rgb(251, 191, 36),
                success: Color32::from_rgb(74, 222, 128),
                danger: Color32::from_rgb(248, 113, 113),
                warning: Color32::from_rgb(253, 224, 71),
                pill_bg: Color32::from_rgba_unmultiplied(24, 19, 15, 206),
            },
            Self::CleanDaylight => ThemePalette {
                is_dark: false,
                bg: Color32::from_rgb(245, 247, 252),
                sidebar: Color32::from_rgb(255, 255, 255),
                card: Color32::from_rgb(255, 255, 255),
                card_hover: Color32::from_rgb(238, 242, 250),
                border: Color32::from_rgb(218, 225, 237),
                text: Color32::from_rgb(17, 24, 39),
                muted: Color32::from_rgb(100, 116, 139),
                accent: Color32::from_rgb(79, 70, 229),
                accent_glow: Color32::from_rgb(99, 102, 241),
                success: Color32::from_rgb(16, 163, 114),
                danger: Color32::from_rgb(220, 38, 38),
                warning: Color32::from_rgb(217, 119, 6),
                pill_bg: Color32::from_rgba_unmultiplied(245, 247, 252, 214),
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
    pub fn surface_bg(&self, glass: bool) -> Color32 {
        if glass {
            let a = if self.is_dark { 108 } else { 138 };
            Color32::from_rgba_unmultiplied(self.bg.r(), self.bg.g(), self.bg.b(), a)
        } else {
            self.bg
        }
    }

    pub fn surface_sidebar(&self, glass: bool) -> Color32 {
        if glass {
            let a = if self.is_dark { 126 } else { 155 };
            Color32::from_rgba_unmultiplied(self.sidebar.r(), self.sidebar.g(), self.sidebar.b(), a)
        } else {
            self.sidebar
        }
    }

    pub fn surface_card(&self, glass: bool) -> Color32 {
        if glass {
            let a = if self.is_dark { 118 } else { 150 };
            Color32::from_rgba_unmultiplied(self.card.r(), self.card.g(), self.card.b(), a)
        } else {
            self.card
        }
    }

    pub fn surface_border(&self, glass: bool) -> Color32 {
        if glass {
            if self.is_dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, 36)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 160)
            }
        } else {
            self.border
        }
    }

    pub fn apply(&self, ctx: &egui::Context, glass: bool) {
        let mut visuals = if self.is_dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };

        let bg = self.surface_bg(glass);
        let sidebar = self.surface_sidebar(glass);
        let card = self.surface_card(glass);
        let border = self.surface_border(glass);

        visuals.override_text_color = Some(self.text);
        visuals.panel_fill = bg;
        visuals.window_fill = card;
        visuals.extreme_bg_color = sidebar;
        visuals.faint_bg_color = card;
        visuals.window_rounding = Rounding::same(12.0);
        visuals.menu_rounding = Rounding::same(8.0);

        visuals.widgets.noninteractive.bg_fill = card;
        visuals.widgets.noninteractive.weak_bg_fill = card;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.text);
        visuals.widgets.noninteractive.rounding = Rounding::same(8.0);

        visuals.widgets.inactive.bg_fill = card;
        visuals.widgets.inactive.weak_bg_fill = card;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, self.text);
        visuals.widgets.inactive.rounding = Rounding::same(8.0);

        let hover_fill = if glass {
            Color32::from_rgba_unmultiplied(
                self.card_hover.r(),
                self.card_hover.g(),
                self.card_hover.b(),
                if self.is_dark { 155 } else { 190 },
            )
        } else {
            self.card_hover
        };
        visuals.widgets.hovered.bg_fill = hover_fill;
        visuals.widgets.hovered.weak_bg_fill = hover_fill;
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
