use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Painter, Rect, Rounding, Stroke};

/// Applies or clears native Windows Liquid Glass (Acrylic with Blur fallback).
#[cfg(target_os = "windows")]
pub fn sync_window_glass(frame: &eframe::Frame, enabled: bool, is_dark: bool) {
    let tint = if is_dark {
        Some((10, 12, 18, 128))
    } else {
        Some((242, 246, 255, 148))
    };

    if enabled {
        if window_vibrancy::apply_acrylic(frame, tint).is_err() {
            let _ = window_vibrancy::apply_blur(frame, tint);
        }
    } else {
        let _ = window_vibrancy::clear_acrylic(frame);
        let _ = window_vibrancy::clear_blur(frame);
    }
}

#[cfg(not(target_os = "windows"))]
pub fn sync_window_glass(_frame: &eframe::Frame, _enabled: bool, _is_dark: bool) {}

/// Draws a multi-layer optical refraction sheen + specular prism rim
/// to give panels, cards, modals, and the titlebar a true Liquid Glass feel.
pub fn paint_glass_overlay(
    painter: &Painter,
    rect: Rect,
    rounding: Rounding,
    is_dark: bool,
    accent: Color32,
) {
    // Top specular glass highlight bar
    let top_inset = 10.0_f32.min(rect.width() * 0.12);
    let top_y = rect.top() + 1.0;
    let sheen_alpha = if is_dark { 58 } else { 130 };
    painter.line_segment(
        [
            pos2(rect.left() + top_inset, top_y),
            pos2(rect.right() - top_inset, top_y),
        ],
        Stroke::new(1.2, Color32::from_rgba_unmultiplied(255, 255, 255, sheen_alpha)),
    );

    // Subtle secondary diagonal prism reflection near upper-left corner
    let prism_alpha = if is_dark { 22 } else { 42 };
    let prism_rect = Rect::from_min_max(
        pos2(rect.left() + 1.0, rect.top() + 1.0),
        pos2(rect.right() - 1.0, (rect.top() + 26.0).min(rect.bottom())),
    );
    painter.rect_filled(
        prism_rect,
        rounding,
        Color32::from_rgba_unmultiplied(255, 255, 255, prism_alpha),
    );

    // Crisp outer chromatic-tinted refractive rim
    let rim_col = if is_dark {
        Color32::from_rgba_unmultiplied(
            accent.r().saturating_add(30),
            accent.g().saturating_add(30),
            255,
            42,
        )
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 165)
    };
    painter.rect_stroke(rect, rounding, Stroke::new(1.0, rim_col));
}

pub enum TitlebarAction {
    None,
    Minimize,
    ToggleMaximize,
    CloseToTray,
}

/// Renders a unified borderless Liquid Glass top titlebar with drag region
/// and crisp custom window controls (–, □, ×).
pub fn draw_liquid_titlebar(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    is_dark: bool,
    glass_enabled: bool,
    text_col: Color32,
    muted_col: Color32,
    accent: Color32,
) -> TitlebarAction {
    let mut action = TitlebarAction::None;
    let bar_h = 34.0;
    let (bar_rect, bar_resp) =
        ui.allocate_exact_size(vec2(ui.available_width(), bar_h), egui::Sense::click_and_drag());

    let painter = ui.painter();
    let bg = if glass_enabled {
        if is_dark {
            Color32::from_rgba_unmultiplied(14, 16, 24, 128)
        } else {
            Color32::from_rgba_unmultiplied(248, 250, 255, 152)
        }
    } else if is_dark {
        Color32::from_rgb(10, 10, 12)
    } else {
        Color32::from_rgb(242, 244, 248)
    };

    painter.rect_filled(bar_rect, Rounding::ZERO, bg);
    if glass_enabled {
        paint_glass_overlay(painter, bar_rect, Rounding::ZERO, is_dark, accent);
    } else {
        painter.line_segment(
            [pos2(bar_rect.left(), bar_rect.bottom()), pos2(bar_rect.right(), bar_rect.bottom())],
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, if is_dark { 22 } else { 18 })),
        );
    }

    // Left title label
    painter.text(
        pos2(bar_rect.left() + 14.0, bar_rect.center().y),
        Align2::LEFT_CENTER,
        "HZFlow  ·  v1.2  Liquid Glass",
        FontId::proportional(11.5),
        muted_col,
    );

    // Right window control buttons: –  □  ×
    let btn_w = 42.0;
    let close_rect = Rect::from_min_size(pos2(bar_rect.right() - btn_w, bar_rect.top()), vec2(btn_w, bar_h));
    let max_rect = Rect::from_min_size(pos2(close_rect.left() - btn_w, bar_rect.top()), vec2(btn_w, bar_h));
    let min_rect = Rect::from_min_size(pos2(max_rect.left() - btn_w, bar_rect.top()), vec2(btn_w, bar_h));

    let min_resp = ui.interact(min_rect, egui::Id::new("tb_min"), egui::Sense::click());
    let max_resp = ui.interact(max_rect, egui::Id::new("tb_max"), egui::Sense::click());
    let close_resp = ui.interact(close_rect, egui::Id::new("tb_close"), egui::Sense::click());

    let hover_bg = Color32::from_rgba_unmultiplied(255, 255, 255, if is_dark { 28 } else { 90 });
    if min_resp.hovered() {
        painter.rect_filled(min_rect, Rounding::ZERO, hover_bg);
    }
    if max_resp.hovered() {
        painter.rect_filled(max_rect, Rounding::ZERO, hover_bg);
    }
    if close_resp.hovered() {
        painter.rect_filled(close_rect, Rounding::ZERO, Color32::from_rgba_unmultiplied(232, 65, 65, 215));
    }

    // Minimize glyph (–)
    let mc = min_rect.center();
    painter.line_segment(
        [pos2(mc.x - 5.5, mc.y + 0.5), pos2(mc.x + 5.5, mc.y + 0.5)],
        Stroke::new(1.3, text_col),
    );

    // Maximize glyph (□)
    let xc = max_rect.center();
    let sq = Rect::from_center_size(xc, vec2(9.5, 9.5));
    painter.rect_stroke(sq, Rounding::same(1.5), Stroke::new(1.2, text_col));

    // Close glyph (×)
    let cc = close_rect.center();
    let close_fg = if close_resp.hovered() { Color32::WHITE } else { text_col };
    painter.line_segment([pos2(cc.x - 4.5, cc.y - 4.5), pos2(cc.x + 4.5, cc.y + 4.5)], Stroke::new(1.35, close_fg));
    painter.line_segment([pos2(cc.x + 4.5, cc.y - 4.5), pos2(cc.x - 4.5, cc.y + 4.5)], Stroke::new(1.35, close_fg));

    if min_resp.clicked() {
        action = TitlebarAction::Minimize;
    } else if max_resp.clicked() {
        action = TitlebarAction::ToggleMaximize;
    } else if close_resp.clicked() {
        action = TitlebarAction::CloseToTray;
    } else if bar_resp.double_clicked() {
        action = TitlebarAction::ToggleMaximize;
    } else if bar_resp.drag_started() {
        let on_btn = min_resp.hovered() || max_resp.hovered() || close_resp.hovered();
        if !on_btn {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
    }

    action
}
