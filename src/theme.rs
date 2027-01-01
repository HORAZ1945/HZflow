use rust_glass::{Color, Theme};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeId {
    #[default]
    EmberNoir,
    ObsidianAura,
    NeonPulse,
    EmeraldStudio,
    WarmAmber,
    CleanDaylight,
}

impl ThemeId {
    pub const ALL: &'static [ThemeId] = &[
        ThemeId::EmberNoir,
        ThemeId::ObsidianAura,
        ThemeId::NeonPulse,
        ThemeId::EmeraldStudio,
        ThemeId::WarmAmber,
        ThemeId::CleanDaylight,
    ];

    pub fn name_en(self) -> &'static str {
        match self {
            Self::EmberNoir => "Orange & Black",
            Self::ObsidianAura => "Obsidian Aura",
            Self::NeonPulse => "Neon Pulse",
            Self::EmeraldStudio => "Emerald Studio",
            Self::WarmAmber => "Warm Amber",
            Self::CleanDaylight => "Clean Daylight",
        }
    }

    pub fn name_fa(self) -> &'static str {
        match self {
            Self::EmberNoir => "نارنجی و سیاه",
            Self::ObsidianAura => "آبسیدین",
            Self::NeonPulse => "نئون پالس",
            Self::EmeraldStudio => "زمرد",
            Self::WarmAmber => "کهربایی",
            Self::CleanDaylight => "روز روشن",
        }
    }

    pub fn is_dark(self) -> bool {
        !matches!(self, Self::CleanDaylight)
    }

    pub fn accent(self) -> Color {
        match self {
            Self::EmberNoir => Color::hex(0xFF6B00),
            Self::ObsidianAura => Color::hex(0x4F9CFF),
            Self::NeonPulse => Color::hex(0xA855F7),
            Self::EmeraldStudio => Color::hex(0x10B981),
            Self::WarmAmber => Color::hex(0xF59E0B),
            Self::CleanDaylight => Color::hex(0x0A84FF),
        }
    }

    pub fn apply_to(self, theme: &mut Theme, liquid_glass: bool, glass_tint: f32, reduce_motion: bool) {
        theme.dark = self.is_dark();
        theme.accent = self.accent();
        theme.glass_tint = glass_tint.clamp(0.05, 0.90);
        theme.reduce_transparency = !liquid_glass;
        theme.reduce_motion = reduce_motion;
        theme.adaptive = liquid_glass;
    }

    /// Generates a rich multi-orb mesh gradient wallpaper so rust-glass optical
    /// bevels bend genuine, vivid light instead of flat gray.
    pub fn build_wallpaper_rgba(self, w: u32, h: u32) -> Vec<u8> {
        let (base, orbs): ([f32; 3], [([f32; 2], f32, [f32; 3]); 4]) = match self {
            Self::EmberNoir => (
                [0.020, 0.016, 0.016],
                [
                    ([0.18, 0.28], 0.60, [1.00, 0.42, 0.00]),
                    ([0.84, 0.30], 0.50, [0.80, 0.24, 0.02]),
                    ([0.70, 0.84], 0.52, [1.00, 0.55, 0.10]),
                    ([0.24, 0.84], 0.46, [0.40, 0.14, 0.02]),
                ],
            ),
            Self::ObsidianAura => (
                [0.02, 0.03, 0.067],
                [
                    ([0.14, 0.30], 0.60, [0.12, 0.44, 0.98]),
                    ([0.84, 0.26], 0.54, [0.46, 0.16, 0.90]),
                    ([0.70, 0.86], 0.58, [0.04, 0.62, 0.78]),
                    ([0.26, 0.84], 0.50, [0.08, 0.28, 0.68]),
                ],
            ),
            Self::NeonPulse => (
                [0.04, 0.02, 0.07],
                [
                    ([0.20, 0.20], 0.56, [0.68, 0.16, 0.92]),
                    ([0.80, 0.26], 0.52, [0.95, 0.20, 0.55]),
                    ([0.66, 0.82], 0.54, [0.12, 0.62, 0.96]),
                    ([0.22, 0.80], 0.45, [0.36, 0.10, 0.78]),
                ],
            ),
            Self::EmeraldStudio => (
                [0.02, 0.06, 0.05],
                [
                    ([0.18, 0.24], 0.56, [0.04, 0.62, 0.44]),
                    ([0.82, 0.20], 0.52, [0.08, 0.50, 0.76]),
                    ([0.72, 0.84], 0.52, [0.14, 0.72, 0.48]),
                    ([0.26, 0.82], 0.48, [0.02, 0.34, 0.38]),
                ],
            ),
            Self::WarmAmber => (
                [0.06, 0.04, 0.03],
                [
                    ([0.20, 0.22], 0.58, [0.88, 0.42, 0.08]),
                    ([0.82, 0.24], 0.50, [0.82, 0.18, 0.30]),
                    ([0.72, 0.82], 0.52, [0.92, 0.62, 0.14]),
                    ([0.22, 0.82], 0.46, [0.54, 0.22, 0.14]),
                ],
            ),
            Self::CleanDaylight => (
                [0.91, 0.94, 0.98],
                [
                    ([0.18, 0.18], 0.60, [0.58, 0.78, 1.00]),
                    ([0.84, 0.22], 0.56, [0.76, 0.64, 0.99]),
                    ([0.76, 0.84], 0.54, [0.50, 0.90, 0.86]),
                    ([0.22, 0.82], 0.50, [0.98, 0.78, 0.72]),
                ],
            ),
        };

        let mut buf = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            let ny = y as f32 / h.max(1) as f32;
            for x in 0..w {
                let nx = x as f32 / w.max(1) as f32;
                let mut r = base[0];
                let mut g = base[1];
                let mut b = base[2];

                for ([ox, oy], rad, [cr, cg, cb]) in orbs {
                    let dx = nx - ox;
                    let dy = (ny - oy) * (h as f32 / w.max(1) as f32);
                    let dist = (dx * dx + dy * dy).sqrt() / rad;
                    if dist < 1.0 {
                        let wgt = 1.0 - dist * dist;
                        let wgt = wgt * wgt * if self.is_dark() { 0.52 } else { 0.46 };
                        r = r * (1.0 - wgt) + cr * wgt;
                        g = g * (1.0 - wgt) + cg * wgt;
                        b = b * (1.0 - wgt) + cb * wgt;
                    }
                }

                // Vivid diagonal refraction ribbons + soft top-edge fade so the window blends seamlessly into the titlebar
                let diag = (nx * 0.90 + ny * 0.60) * std::f32::consts::PI * 3.0;
                let ribbon = (diag.sin() * 0.5 + 0.5).powi(3) * if self.is_dark() { 0.14 } else { 0.08 };
                let top_blend = (ny * 4.5).clamp(0.0, 1.0);
                r = (r + ribbon * top_blend).clamp(0.0, 1.0);
                g = (g + ribbon * 1.12 * top_blend).clamp(0.0, 1.0);
                b = (b + ribbon * 1.28 * top_blend).clamp(0.0, 1.0);
                if self.is_dark() {
                    let edge = (1.0 - (ny * 6.0).clamp(0.0, 1.0)) * 0.65;
                    r = r * (1.0 - edge) + 0.02 * edge;
                    g = g * (1.0 - edge) + 0.031 * edge;
                    b = b * (1.0 - edge) + 0.067 * edge;
                }

                let idx = ((y * w + x) * 4) as usize;
                buf[idx] = (r * 255.0) as u8;
                buf[idx + 1] = (g * 255.0) as u8;
                buf[idx + 2] = (b * 255.0) as u8;
                buf[idx + 3] = 255;
            }
        }
        buf
    }
}
