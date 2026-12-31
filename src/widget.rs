use crate::config::WidgetPosition;
use crate::glass::paint_glass_overlay;
use crate::theme::ThemePalette;
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, Context, FontId, Painter, Pos2, Rect, Rounding, Stroke,
    ViewportBuilder, ViewportId,
};
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppState {
    Idle,
    Listening,
    Processing,
    Done,
}

#[derive(Debug, Clone)]
pub struct WidgetParams {
    pub state: AppState,
    pub audio_level: f32,
    pub time: f64,
    pub position: WidgetPosition,
    pub scale: f32,
    pub opacity: f32,
    pub always_visible: bool,
    pub hotkey_label: &'static str,
    pub glass_enabled: bool,
}

#[cfg(target_os = "windows")]
fn monitor_logical_width(ctx: &Context) -> f32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN};
    let phys_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let ppp = ctx.pixels_per_point().max(0.5);
    if phys_w > 0 {
        (phys_w as f32) / ppp
    } else {
        1920.0 / ppp
    }
}

#[cfg(not(target_os = "windows"))]
fn monitor_logical_width(_ctx: &Context) -> f32 {
    1440.0
}

pub fn show_floating_ear_widget(ctx: &Context, palette: &ThemePalette, params: &WidgetParams) {
    let should_show = params.always_visible
        || matches!(
            params.state,
            AppState::Listening | AppState::Processing | AppState::Done
        );
    if !should_show {
        return;
    }

    let scale = params.scale.clamp(0.75, 1.5);
    let inner_w = if params.state == AppState::Listening {
        220.0 * scale
    } else {
        192.0 * scale
    };
    let inner_h = 44.0 * scale;
    // Generous transparent padding around the capsule so rounded corners & glow never clip
    let pad = 10.0 * scale;
    let width = inner_w + pad * 2.0;
    let height = inner_h + pad * 2.0;

    let screen_w = monitor_logical_width(ctx);
    let x = match params.position {
        WidgetPosition::TopCenter => ((screen_w - width) * 0.5).max(0.0),
        WidgetPosition::TopLeft => 18.0,
        WidgetPosition::TopRight => (screen_w - width - 18.0).max(18.0),
    };
    let y = 6.0;

    let vp_id = ViewportId::from_hash_of("hzflow_floating_dot_scope_pill");
    let builder = ViewportBuilder::default()
        .with_title("HZFlow Dot Scope")
        .with_inner_size([width, height])
        .with_position([x, y])
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_mouse_passthrough(true)
        .with_resizable(false)
        .with_taskbar(false);

    ctx.show_viewport_immediate(vp_id, builder, |vctx, _class| {
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(Color32::TRANSPARENT))
            .show(vctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
                let pill_rect = rect.shrink(pad);
                draw_wave_pill(ui.painter(), pill_rect, palette, params, scale);
            });
    });
}

/// Generates a crisp monochrome-on-obsidian Hz waveform RGBA icon (window, taskbar, tray).
pub fn build_app_icon_rgba(size: u32) -> Vec<u8> {
    let mut buf = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;
    let half = s * 0.5;
    let r = s * 0.44;

    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5 - half;
            let fy = y as f32 + 0.5 - half;
            let corner = s * 0.24;
            let qx = fx.abs() - (r - corner);
            let qy = fy.abs() - (r - corner);
            let dist = (qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0)) - corner;

            let idx = ((y * size + x) * 4) as usize;
            if dist <= 0.0 {
                let grad = (1.0 - (y as f32 / s)) * 18.0;
                let mut cr = 14.0 + grad;
                let mut cg = 14.0 + grad;
                let mut cb = 18.0 + grad;
                let alpha = ((-dist).clamp(0.0, 1.0) * 255.0) as u8;

                if dist > -1.8 {
                    cr = 110.0;
                    cg = 116.0;
                    cb = 132.0;
                }

                let nx = (x as f32 + 0.5) / s;
                let ny = (y as f32 + 0.5) / s;
                let env = (1.0 - ((nx - 0.5) / 0.36).powi(2)).max(0.0);
                let wave_y = 0.5 + (nx * 19.0).sin() * 0.25 * env;
                let d_wave = (ny - wave_y).abs();
                if nx > 0.16 && nx < 0.84 && d_wave < 0.055 {
                    let bright = (1.0 - d_wave / 0.055).clamp(0.0, 1.0);
                    cr += (255.0 - cr) * bright;
                    cg += (255.0 - cg) * bright;
                    cb += (255.0 - cb) * bright;
                }

                buf[idx] = cr.clamp(0.0, 255.0) as u8;
                buf[idx + 1] = cg.clamp(0.0, 255.0) as u8;
                buf[idx + 2] = cb.clamp(0.0, 255.0) as u8;
                buf[idx + 3] = alpha;
            }
        }
    }
    buf
}

/// Reusable Hex-style Dot Scope Liquid Glass capsule renderer.
pub fn draw_wave_pill(
    painter: &Painter,
    pill_rect: Rect,
    palette: &ThemePalette,
    params: &WidgetParams,
    scale: f32,
) {
    let t = params.time as f32;
    let base_alpha = if params.glass_enabled { 188.0 } else { 224.0 };
    let alpha = (params.opacity.clamp(0.45, 1.0) * base_alpha) as u8;
    let rounding = Rounding::same(pill_rect.height() * 0.5);

    let accent = match params.state {
        AppState::Idle => palette.accent,
        AppState::Listening => Color32::WHITE,
        AppState::Processing => palette.warning,
        AppState::Done => palette.success,
    };

    // Active outer glow ring
    if matches!(params.state, AppState::Listening | AppState::Processing) {
        let pulse = (t * 14.0).sin() * 0.5 + 0.5;
        let glow_alpha = (30.0 + pulse * 48.0) as u8;
        painter.rect_stroke(
            pill_rect.expand(2.2 * scale),
            Rounding::same((pill_rect.height() + 4.4 * scale) * 0.5),
            Stroke::new(
                2.6 * scale,
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), glow_alpha),
            ),
        );
    }

    // Translucent obsidian/glass body
    let bg = Color32::from_rgba_unmultiplied(
        palette.pill_bg.r(),
        palette.pill_bg.g(),
        palette.pill_bg.b(),
        alpha,
    );
    painter.rect_filled(pill_rect, rounding, bg);

    // Hex-style subtle phosphor Dot-Matrix grid inside the capsule
    let dot_step = 6.5 * scale;
    let dot_alpha = if params.state == AppState::Listening { 26 } else { 15 };
    let dot_col = Color32::from_rgba_unmultiplied(255, 255, 255, dot_alpha);
    let mut gx = pill_rect.left() + 14.0 * scale;
    while gx < pill_rect.right() - 12.0 * scale {
        let mut gy = pill_rect.top() + 8.0 * scale;
        while gy < pill_rect.bottom() - 6.0 * scale {
            painter.circle_filled(pos2(gx, gy), 0.75 * scale, dot_col);
            gy += dot_step;
        }
        gx += dot_step;
    }

    // Optical refraction top specular sheen & prism rim
    if params.glass_enabled {
        paint_glass_overlay(painter, pill_rect, rounding, palette.is_dark, accent);
    } else {
        painter.rect_stroke(
            pill_rect,
            rounding,
            Stroke::new(
                1.1 * scale,
                Color32::from_rgba_unmultiplied(
                    accent.r(),
                    accent.g(),
                    accent.b(),
                    if params.state == AppState::Listening { 175 } else { 85 },
                ),
            ),
        );
    }

    // Left HZ badge
    let badge_center = pos2(pill_rect.left() + 22.0 * scale, pill_rect.center().y);
    let badge_r = 12.5 * scale;

    match params.state {
        AppState::Processing => {
            painter.circle_filled(
                badge_center,
                badge_r,
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 36),
            );
            let start = t * 7.0;
            let arc_len = TAU * 0.42;
            let segs = 16;
            let mut pts = Vec::with_capacity(segs + 1);
            for i in 0..=segs {
                let a = start + arc_len * (i as f32 / segs as f32);
                pts.push(pos2(
                    badge_center.x + a.cos() * (badge_r + 1.0 * scale),
                    badge_center.y + a.sin() * (badge_r + 1.0 * scale),
                ));
            }
            painter.add(egui::Shape::line(pts, Stroke::new(1.8 * scale, accent)));
            draw_hz_badge(painter, badge_center, 7.2 * scale, accent, scale);
        }
        AppState::Done => {
            painter.circle_filled(
                badge_center,
                badge_r,
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 58),
            );
            let p1 = pos2(badge_center.x - 4.5 * scale, badge_center.y + 0.5 * scale);
            let p2 = pos2(badge_center.x - 1.2 * scale, badge_center.y + 4.0 * scale);
            let p3 = pos2(badge_center.x + 5.0 * scale, badge_center.y - 3.6 * scale);
            let st = Stroke::new(2.0 * scale, Color32::WHITE);
            painter.line_segment([p1, p2], st);
            painter.line_segment([p2, p3], st);
        }
        AppState::Listening => {
            painter.circle_filled(
                badge_center,
                badge_r,
                Color32::from_rgba_unmultiplied(255, 255, 255, 28),
            );
            draw_hz_badge(painter, badge_center, 7.5 * scale, Color32::WHITE, scale);
        }
        AppState::Idle => {
            painter.circle_filled(
                badge_center,
                badge_r,
                Color32::from_rgba_unmultiplied(255, 255, 255, 16),
            );
            draw_hz_badge(painter, badge_center, 7.0 * scale, palette.accent, scale);
        }
    }

    let content_left = badge_center.x + 20.0 * scale;
    let content_right = pill_rect.right() - 16.0 * scale;
    let cy = pill_rect.center().y;

    match params.state {
        AppState::Listening => {
            // Fast, gritty, sharp multi-harmonic Hz oscilloscope waveform
            let wave_w = (content_right - content_left - 12.0 * scale).max(60.0 * scale);
            let pts_count = 36;
            let amp = (params.audio_level.max(0.24) * 14.5 * scale).min(15.5 * scale);

            let mut ghost = Vec::with_capacity(pts_count);
            let mut main_wave = Vec::with_capacity(pts_count);
            for i in 0..pts_count {
                let u = i as f32 / (pts_count - 1) as f32;
                let x = content_left + u * wave_w;
                let env = (u * std::f32::consts::PI).sin().powf(0.8);

                let raw_a = (u * 29.0 + t * 38.0).sin() * 0.55;
                let raw_b = (u * 53.0 - t * 57.0).sin() * 0.30;
                let raw_c = (u * 89.0 + t * 73.0).cos() * 0.25;
                let spike = ((i as f32 * 13.7 + t * 44.0).sin()).abs().powi(3) * 0.48;
                let sign = if (i as f32 + (t * 28.0).floor()) as i32 % 2 == 0 {
                    1.0
                } else {
                    -1.0
                };
                let y_main = cy + (raw_a + raw_b + raw_c + spike * sign) * amp * env;
                let y_ghost = cy + ((u * 23.0 - t * 31.0).sin() * 0.7 + raw_b * 0.5) * amp * 0.75 * env;

                main_wave.push(pos2(x, y_main));
                ghost.push(pos2(x, y_ghost));
            }

            painter.add(egui::Shape::line(
                ghost,
                Stroke::new(
                    1.1 * scale,
                    Color32::from_rgba_unmultiplied(180, 190, 210, 95),
                ),
            ));
            painter.add(egui::Shape::line(
                main_wave,
                Stroke::new(1.7 * scale, Color32::WHITE),
            ));

            painter.circle_filled(
                pos2(pill_rect.right() - 12.0 * scale, cy),
                3.0 * scale,
                palette.danger,
            );
        }
        AppState::Processing => {
            painter.text(
                pos2(content_left, cy),
                Align2::LEFT_CENTER,
                "Transcribing...",
                FontId::proportional(11.5 * scale),
                accent,
            );
        }
        AppState::Done => {
            painter.text(
                pos2(content_left, cy),
                Align2::LEFT_CENTER,
                "Typed",
                FontId::proportional(12.0 * scale),
                accent,
            );
        }
        AppState::Idle => {
            painter.text(
                pos2(content_left, cy - 5.0 * scale),
                Align2::LEFT_CENTER,
                "HZFlow",
                FontId::proportional(11.5 * scale),
                palette.text,
            );
            painter.text(
                pos2(content_left, cy + 7.5 * scale),
                Align2::LEFT_CENTER,
                params.hotkey_label,
                FontId::proportional(9.0 * scale),
                palette.muted,
            );
        }
    }
}

pub fn draw_hz_badge(painter: &Painter, center: Pos2, size: f32, color: Color32, scale: f32) {
    let pts = vec![
        pos2(center.x - size * 0.9, center.y),
        pos2(center.x - size * 0.5, center.y),
        pos2(center.x - size * 0.28, center.y - size * 0.85),
        pos2(center.x, center.y + size * 0.9),
        pos2(center.x + size * 0.28, center.y - size * 0.65),
        pos2(center.x + size * 0.5, center.y + size * 0.25),
        pos2(center.x + size * 0.9, center.y),
    ];
    painter.add(egui::Shape::line(pts, Stroke::new(1.7 * scale, color)));
}
