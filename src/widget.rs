use crate::config::WidgetPosition;
use crate::theme::ThemePalette;
use egui::{
    pos2, vec2, Align2, Color32, Context, FontId, Painter, Pos2, Rect, Rounding, Stroke,
    ViewportBuilder, ViewportClass, ViewportId, WindowLevel,
};
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppState {
    Idle,
    Listening,
    Processing,
    Done,
}

pub struct WidgetParams {
    pub state: AppState,
    pub audio_level: f32,
    pub time: f64,
    pub position: WidgetPosition,
    pub scale: f32,
    pub opacity: f32,
    pub always_visible: bool,
    pub hotkey_label: &'static str,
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
    let width = 176.0 * scale;
    let height = 46.0 * scale;

    // Position near top edge based on user choice
    let screen_w = ctx.input(|i| i.screen_rect().width()).max(1280.0);
    let x = match params.position {
        WidgetPosition::TopCenter => (screen_w - width) * 0.5,
        WidgetPosition::TopLeft => 24.0,
        WidgetPosition::TopRight => (screen_w - width - 24.0).max(24.0),
    };
    let y = 14.0;

    let vp_id = ViewportId::from_hash_of("hzflow_floating_ear_pill");
    let builder = ViewportBuilder::default()
        .with_title("HZFlow Widget")
        .with_inner_size([width, height])
        .with_position([x, y])
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_window_level(WindowLevel::AlwaysOnTop)
        .with_resizable(false)
        .with_taskbar(false)
        .with_mouse_passthrough(true);

    ctx.show_viewport_immediate(vp_id, builder, |vctx, class| {
        if class == ViewportClass::Embedded {
            return;
        }
        vctx.request_repaint();

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(Color32::TRANSPARENT))
            .show(vctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
                draw_ear_pill(ui.painter(), rect, palette, params, scale);
            });
    });
}

/// Also reusable inside the Themes tab as a live interactive preview!
pub fn draw_ear_pill(
    painter: &Painter,
    rect: Rect,
    palette: &ThemePalette,
    params: &WidgetParams,
    scale: f32,
) {
    let t = params.time as f32;
    let alpha = (params.opacity.clamp(0.45, 1.0) * 255.0) as u8;
    let pill_rect = rect.shrink(2.0 * scale);
    let rounding = Rounding::same(pill_rect.height() * 0.5);

    let bg = Color32::from_rgba_unmultiplied(
        palette.pill_bg.r(),
        palette.pill_bg.g(),
        palette.pill_bg.b(),
        alpha,
    );

    let accent = match params.state {
        AppState::Idle => palette.accent,
        AppState::Listening => palette.accent_glow,
        AppState::Processing => palette.warning,
        AppState::Done => palette.success,
    };

    // Soft outer glow when active
    if matches!(params.state, AppState::Listening | AppState::Processing) {
        let pulse = (t * 4.2).sin() * 0.5 + 0.5;
        let glow_alpha = (35.0 + pulse * 55.0) as u8;
        let glow_col =
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), glow_alpha);
        painter.rect_stroke(
            pill_rect.expand(1.5 * scale),
            Rounding::same((pill_rect.height() + 3.0 * scale) * 0.5),
            Stroke::new(3.0 * scale, glow_col),
        );
    }

    // Pill body + crisp border
    painter.rect_filled(pill_rect, rounding, bg);
    painter.rect_stroke(
        pill_rect,
        rounding,
        Stroke::new(
            1.2 * scale,
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 150),
        ),
    );

    // Ear badge center
    let ear_center = pos2(pill_rect.left() + 24.0 * scale, pill_rect.center().y);
    let badge_r = 14.0 * scale;

    // Animated ring around the ear icon
    match params.state {
        AppState::Idle => {
            let breathe = (t * 1.8).sin() * 0.5 + 0.5;
            let ring_a = (40.0 + breathe * 40.0) as u8;
            painter.circle_filled(
                ear_center,
                badge_r,
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), ring_a),
            );
        }
        AppState::Listening => {
            let ring_expand = (t * 3.5).fract();
            let ring_r = badge_r + ring_expand * 7.0 * scale;
            let ring_a = ((1.0 - ring_expand) * 140.0) as u8;
            painter.circle_stroke(
                ear_center,
                ring_r,
                Stroke::new(
                    1.6 * scale,
                    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), ring_a),
                ),
            );
            painter.circle_filled(
                ear_center,
                badge_r,
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 85),
            );
        }
        AppState::Processing => {
            painter.circle_filled(
                ear_center,
                badge_r,
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 55),
            );
            // Smooth rotating arc
            let start = t * 5.0;
            let arc_len = TAU * 0.38;
            let segs = 16;
            let mut pts = Vec::with_capacity(segs + 1);
            for i in 0..=segs {
                let a = start + arc_len * (i as f32 / segs as f32);
                pts.push(pos2(
                    ear_center.x + a.cos() * (badge_r + 1.5 * scale),
                    ear_center.y + a.sin() * (badge_r + 1.5 * scale),
                ));
            }
            painter.add(egui::Shape::line(pts, Stroke::new(2.0 * scale, accent)));
        }
        AppState::Done => {
            painter.circle_filled(
                ear_center,
                badge_r,
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 90),
            );
        }
    }

    // Draw ear vector icon (or checkmark when done)
    if params.state == AppState::Done {
        let p1 = pos2(ear_center.x - 5.0 * scale, ear_center.y + 0.5 * scale);
        let p2 = pos2(ear_center.x - 1.5 * scale, ear_center.y + 4.5 * scale);
        let p3 = pos2(ear_center.x + 5.5 * scale, ear_center.y - 4.0 * scale);
        let st = Stroke::new(2.2 * scale, Color32::WHITE);
        painter.line_segment([p1, p2], st);
        painter.line_segment([p2, p3], st);
    } else {
        draw_ear_icon(painter, ear_center, 8.2 * scale, Color32::WHITE, scale);
    }

    // Right side content: animated waveform bars when listening, crisp status label otherwise
    let content_left = ear_center.x + 22.0 * scale;
    let cy = pill_rect.center().y;

    match params.state {
        AppState::Listening => {
            let bar_count = 7;
            let spacing = 7.0 * scale;
            let base_lvl = params.audio_level.max(0.18);
            for i in 0..bar_count {
                let phase = t * 9.0 + i as f32 * 0.85;
                let wave = (phase.sin() * 0.5 + 0.5) * 0.65 + 0.35;
                let center_bias = 1.0 - ((i as f32 - 3.0).abs() / 4.0) * 0.45;
                let h = (5.0 + wave * base_lvl * 18.0 * center_bias) * scale;
                let bx = content_left + i as f32 * spacing;
                let bar_rect =
                    Rect::from_center_size(pos2(bx, cy), vec2(3.2 * scale, h.min(24.0 * scale)));
                painter.rect_filled(bar_rect, Rounding::same(2.0 * scale), accent);
            }
            // Live tiny dot indicator
            painter.circle_filled(
                pos2(pill_rect.right() - 16.0 * scale, cy),
                3.5 * scale,
                palette.danger,
            );
        }
        AppState::Processing => {
            painter.text(
                pos2(content_left, cy),
                Align2::LEFT_CENTER,
                "Transcribing...",
                FontId::proportional(11.5 * scale),
                palette.text,
            );
        }
        AppState::Done => {
            painter.text(
                pos2(content_left, cy),
                Align2::LEFT_CENTER,
                "Done ✓",
                FontId::proportional(12.0 * scale),
                palette.success,
            );
        }
        AppState::Idle => {
            painter.text(
                pos2(content_left, cy - 5.5 * scale),
                Align2::LEFT_CENTER,
                "HZFlow",
                FontId::proportional(11.5 * scale),
                palette.text,
            );
            painter.text(
                pos2(content_left, cy + 7.5 * scale),
                Align2::LEFT_CENTER,
                params.hotkey_label,
                FontId::proportional(9.2 * scale),
                palette.muted,
            );
        }
    }
}

/// Draws a clean stylized ear silhouette with inner canal curve.
pub fn draw_ear_icon(painter: &Painter, center: Pos2, size: f32, color: Color32, scale: f32) {
    let outer = vec![
        pos2(center.x - size * 0.42, center.y - size * 0.12),
        pos2(center.x - size * 0.34, center.y - size * 0.65),
        pos2(center.x + size * 0.08, center.y - size * 0.85),
        pos2(center.x + size * 0.50, center.y - size * 0.52),
        pos2(center.x + size * 0.56, center.y - size * 0.05),
        pos2(center.x + size * 0.35, center.y + size * 0.36),
        pos2(center.x + size * 0.08, center.y + size * 0.68),
        pos2(center.x - size * 0.18, center.y + size * 0.84),
        pos2(center.x - size * 0.40, center.y + size * 0.58),
    ];
    painter.add(egui::Shape::line(
        outer,
        Stroke::new(1.85 * scale, color),
    ));

    let inner = vec![
        pos2(center.x - size * 0.12, center.y - size * 0.16),
        pos2(center.x + size * 0.05, center.y - size * 0.40),
        pos2(center.x + size * 0.28, center.y - size * 0.24),
        pos2(center.x + size * 0.22, center.y + size * 0.08),
        pos2(center.x - size * 0.04, center.y + size * 0.30),
        pos2(center.x - size * 0.10, center.y + size * 0.50),
    ];
    painter.add(egui::Shape::line(
        inner,
        Stroke::new(1.35 * scale, color),
    ));
}
