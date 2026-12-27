use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CursorIcon, FontId, Pos2, Rect, Response, Rounding,
    Sense, Shape, Stroke, Ui,
};

use crate::icons::{paint_icon, Icon};
use crate::theme::*;

pub fn paint_hline_gradient(painter: &egui::Painter, rect: Rect, left: Color32, right: Color32) {
    let n = 48;
    for i in 0..n {
        let f0 = i as f32 / n as f32;
        let f1 = (i + 1) as f32 / n as f32;
        let c = lerp_color(left, right, (f0 + f1) * 0.5);
        let x0 = rect.left() + rect.width() * f0;
        let x1 = rect.left() + rect.width() * f1 + 0.5;
        painter.rect_filled(
            Rect::from_min_max(pos2(x0, rect.top()), pos2(x1, rect.bottom())),
            Rounding::ZERO,
            c,
        );
    }
}

/// Квадратная иконка-плитка с тонированным фоном и рамкой (для карточек и hero).
pub fn icon_tile(ui: &mut Ui, size: f32, icon: Icon, tint: Color32, strong: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let p = ui.painter();
    let bg = with_alpha(tint, if strong { 0.18 } else { 0.10 });
    let border = with_alpha(tint, if strong { 0.5 } else { 0.28 });
    p.rect_filled(rect, Rounding::same(size * 0.28), bg);
    p.rect_stroke(rect, Rounding::same(size * 0.28), Stroke::new(1.0_f32, border));
    paint_icon(p, rect.center(), size * 0.52, icon, tint, 1.6);
}

/// Скелетон-полоска с бегущим бликом (индикатор генерации).
pub fn paint_shimmer_bar(painter: &egui::Painter, rect: Rect, now: f64, tint: Color32) {
    let r = rect.height() * 0.5;
    painter.rect_filled(rect, Rounding::same(r), with_alpha(tint, 0.09));
    let span = rect.width() + 100.0;
    let cx = rect.left() - 50.0 + ((now as f32 * 0.42) * span) % span;
    let x0 = (cx - 55.0).max(rect.left());
    let x1 = (cx + 55.0).min(rect.right());
    if x1 > x0 + 2.0 {
        painter.rect_filled(
            Rect::from_min_max(pos2(x0, rect.top()), pos2(x1, rect.bottom())),
            Rounding::same(r),
            with_alpha(tint, 0.17),
        );
    }
}

pub fn paint_vertical_gradient(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(Shape::mesh(mesh));
}

pub fn paint_radial_glow(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    center_color: Color32,
    edge_color: Color32,
) {
    if radius <= 1.0 {
        return;
    }
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, center_color);
    let segments = 40;
    for i in 0..=segments {
        let a = i as f32 / segments as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(center + vec2(a.cos(), a.sin()) * radius, edge_color);
    }
    for i in 1..=segments as u32 {
        mesh.add_triangle(0, i, i + 1);
    }
    painter.add(Shape::mesh(mesh));
}

pub fn paint_background(painter: &egui::Painter, rect: Rect, now: f64, active: bool) {
    paint_vertical_gradient(painter, rect, Color32::from_rgb(9, 13, 19), BG);

    // Faint HUD grid.
    let grid = with_alpha(Color32::from_rgb(120, 160, 200), 0.035);
    let step = 46.0;
    let mut x = rect.left() + 12.0;
    while x < rect.right() {
        painter.vline(x, rect.y_range(), Stroke::new(1.0_f32, grid));
        x += step;
    }
    let mut y = rect.top() + 12.0;
    while y < rect.bottom() {
        painter.hline(rect.x_range(), y, Stroke::new(1.0_f32, grid));
        y += step;
    }

    let t = now as f32;
    let c1 = pos2(
        rect.left() + rect.width() * (0.22 + 0.06 * (t * 0.21).sin()),
        rect.top() + rect.height() * (0.22 + 0.05 * (t * 0.27).cos()),
    );
    paint_radial_glow(
        painter,
        c1,
        rect.width() * 0.72,
        Color32::from_rgba_unmultiplied(34, 211, 238, if active { 22 } else { 14 }),
        Color32::from_rgba_unmultiplied(34, 211, 238, 0),
    );

    let c2 = pos2(
        rect.right() - rect.width() * (0.18 + 0.06 * (t * 0.17).cos()),
        rect.bottom() - rect.height() * (0.24 + 0.05 * (t * 0.23).sin()),
    );
    paint_radial_glow(
        painter,
        c2,
        rect.width() * 0.82,
        Color32::from_rgba_unmultiplied(150, 110, 255, 15),
        Color32::from_rgba_unmultiplied(150, 110, 255, 0),
    );
}

pub fn arc_points(center: Pos2, radius: f32, start: f32, end: f32, min_segments: usize) -> Vec<Pos2> {
    let span = (end - start).abs();
    let segments = ((span / 0.18).ceil() as usize).max(min_segments);
    let mut pts = Vec::with_capacity(segments + 1);
    for i in 0..=segments {
        let a = start + (end - start) * (i as f32 / segments as f32);
        pts.push(center + vec2(a.cos(), a.sin()) * radius);
    }
    pts
}

fn draw_dashed_ring(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    width: f32,
    color: Color32,
    dashes: usize,
    rotation: f32,
) {
    for i in 0..dashes {
        let step = std::f32::consts::TAU / dashes as f32;
        let start = rotation + i as f32 * step;
        let end = start + step * 0.55;
        let pts = arc_points(center, radius, start, end, 2);
        painter.add(Shape::line(pts, Stroke::new(width, color)));
    }
}

fn ellipse_points(center: Pos2, rx: f32, ry: f32, rotation: f32) -> Vec<Pos2> {
    let (sin_r, cos_r) = rotation.sin_cos();
    let mut pts = Vec::with_capacity(65);
    for i in 0..=64 {
        let a = i as f32 / 64.0 * std::f32::consts::TAU;
        let (x, y) = (rx * a.cos(), ry * a.sin());
        pts.push(pos2(
            center.x + x * cos_r - y * sin_r,
            center.y + x * sin_r + y * cos_r,
        ));
    }
    pts
}

pub fn paint_orb(painter: &egui::Painter, center: Pos2, radius: f32, now: f64, thinking: bool) {
    let speed = if thinking { 2.3 } else { 1.0 };
    let t = now as f32 * speed;
    let pulse = if thinking {
        1.0 + 0.05 * (now as f32 * 5.2).sin()
    } else {
        1.0
    };
    let r = radius * pulse;

    paint_radial_glow(
        painter,
        center,
        r * 3.0,
        with_alpha(ACCENT, if thinking { 0.26 } else { 0.16 }),
        with_alpha(ACCENT, 0.0),
    );
    paint_radial_glow(
        painter,
        center,
        r * 1.25,
        with_alpha(ACCENT, 0.20),
        with_alpha(ACCENT, 0.0),
    );

    // Tilted orbital ellipses.
    let orbit1 = ellipse_points(center, r * 1.55, r * 0.52, t * 0.22);
    painter.add(Shape::line(orbit1, Stroke::new(1.0_f32, with_alpha(ACCENT, 0.22))));
    let orbit2 = ellipse_points(center, r * 1.42, r * 0.44, -t * 0.17 + 1.1);
    painter.add(Shape::line(orbit2, Stroke::new(1.0_f32, with_alpha(PURPLE, 0.22))));

    // Orbiting satellites.
    let sat_angle = t * 0.9;
    let (s_sin, s_cos) = (t * 0.22).sin_cos();
    let sx = r * 1.55 * sat_angle.cos();
    let sy = r * 0.52 * sat_angle.sin();
    let sat1 = pos2(
        center.x + sx * s_cos - sy * s_sin,
        center.y + sx * s_sin + sy * s_cos,
    );
    paint_radial_glow(painter, sat1, r * 0.28, with_alpha(ACCENT_HOVER, 0.45), with_alpha(ACCENT_HOVER, 0.0));
    painter.circle_filled(sat1, (r * 0.075).max(1.8), ACCENT_HOVER);

    let sat2_angle = -t * 0.62 + 2.0;
    let (s2_sin, s2_cos) = (-t * 0.17 + 1.1).sin_cos();
    let s2x = r * 1.42 * sat2_angle.cos();
    let s2y = r * 0.44 * sat2_angle.sin();
    let sat2 = pos2(
        center.x + s2x * s2_cos - s2y * s2_sin,
        center.y + s2x * s2_sin + s2y * s2_cos,
    );
    painter.circle_filled(sat2, (r * 0.055).max(1.5), with_alpha(PURPLE, 0.9));

    // Outer HUD rings.
    draw_dashed_ring(painter, center, r, 1.3, with_alpha(ACCENT, 0.36), 28, t * 0.45);
    let arc1 = arc_points(center, r * 0.82, t * 1.05, t * 1.05 + 1.65, 14);
    painter.add(Shape::line(arc1, Stroke::new((r * 0.07).clamp(1.6, 3.2), with_alpha(ACCENT, 0.95))));
    let arc2 = arc_points(
        center,
        r * 0.82,
        t * 1.05 + std::f32::consts::PI,
        t * 1.05 + std::f32::consts::PI + 1.1,
        10,
    );
    painter.add(Shape::line(arc2, Stroke::new((r * 0.045).clamp(1.2, 2.2), with_alpha(PURPLE, 0.65))));
    draw_dashed_ring(painter, center, r * 0.58, 1.1, with_alpha(ACCENT, 0.5), 14, -t * 0.8);

    // Core.
    painter.circle_filled(center, r * 0.30, with_alpha(ACCENT, 0.10));
    painter.circle_stroke(center, r * 0.30, Stroke::new(1.2_f32, with_alpha(ACCENT, 0.55)));
    paint_radial_glow(painter, center, r * 0.42, with_alpha(ACCENT_HOVER, 0.35), with_alpha(ACCENT_HOVER, 0.0));
    painter.circle_filled(center, (r * 0.15).clamp(2.0, 12.0), ACCENT);
    painter.circle_filled(center, (r * 0.065).clamp(1.0, 5.0), Color32::from_rgb(225, 252, 255));
}

pub fn paint_pulse_line(painter: &egui::Painter, rect: Rect, now: f64, active: bool) {
    painter.rect_filled(rect, Rounding::ZERO, Color32::from_rgb(7, 10, 14));
    let y = rect.center().y;
    let h = rect.height();

    if active {
        let t = now as f32;
        // Moving shimmer band across the top edge.
        let pos = (t * 0.35).fract();
        let center_x = rect.left() + rect.width() * pos;
        let band = rect.width() * 0.34;
        let segments = 36;
        for i in 0..segments {
            let x0 = rect.left() + rect.width() * i as f32 / segments as f32;
            let x1 = rect.left() + rect.width() * (i + 1) as f32 / segments as f32;
            let mid = (x0 + x1) * 0.5;
            let d = ((mid - center_x).abs() / band).clamp(0.0, 1.0);
            let a = (1.0 - d).powi(2);
            let color = lerp_color(ACCENT, PURPLE, ((mid - rect.left()) / rect.width()).clamp(0.0, 1.0));
            let r = Rect::from_min_max(pos2(x0, y - h * 0.5), pos2(x1 + 0.5, y + h * 0.5));
            painter.rect_filled(r, Rounding::ZERO, with_alpha(color, 0.25 + 0.75 * a));
        }
        // Gentle base glow while generating.
        painter.rect_filled(rect, Rounding::ZERO, with_alpha(ACCENT, 0.12));
    } else {
        let segments = 30;
        for i in 0..segments {
            let f = i as f32 / (segments - 1) as f32;
            let a = 1.0 - (2.0 * f - 1.0).abs();
            let x0 = rect.left() + rect.width() * i as f32 / segments as f32;
            let x1 = rect.left() + rect.width() * (i + 1) as f32 / segments as f32;
            let color = lerp_color(ACCENT, PURPLE, f);
            let r = Rect::from_min_max(pos2(x0, y - h * 0.5), pos2(x1 + 0.5, y + h * 0.5));
            painter.rect_filled(r, Rounding::ZERO, with_alpha(color, 0.10 + 0.35 * a));
        }
    }
}

pub fn icon_button(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash,
    icon: Icon,
    size: f32,
    active: bool,
    tooltip: &str,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let id = ui.make_persistent_id(("iconbtn", id_salt));
    let t = ui.ctx().animate_bool_with_time(id, resp.hovered(), 0.12);
    let painter = ui.painter();

    if active || t > 0.01 {
        let bg = if active {
            with_alpha(ACCENT, 0.13)
        } else {
            with_alpha(SURFACE3, t)
        };
        painter.rect_filled(rect, Rounding::same(10.0), bg);
    }
    if active || t > 0.25 {
        let border = if active {
            with_alpha(ACCENT, 0.38)
        } else {
            with_alpha(ACCENT, 0.25 * t)
        };
        painter.rect_stroke(rect, Rounding::same(10.0), Stroke::new(1.0_f32, border));
    }
    let base = if active { ACCENT } else { TEXT2 };
    let color = lerp_color(base, ACCENT_HOVER, t);
    paint_icon(painter, rect.center(), size * 0.5, icon, color, 1.6);

    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if tooltip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tooltip)
    }
}

pub fn status_pill(ui: &mut Ui, text: &str, color: Color32, pulsing: bool, now: f64) {
    let font = FontId::proportional(12.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), TEXT2);
    let width = 26.0 + galley.size().x + 12.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, 28.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(14.0), SURFACE);
    painter.rect_stroke(rect, Rounding::same(14.0), Stroke::new(1.0_f32, BORDER));

    let dot = pos2(rect.left() + 15.5, rect.center().y);
    let pulse = if pulsing {
        0.55 + 0.45 * ((now * 5.0).sin() * 0.5 + 0.5) as f32
    } else {
        1.0
    };
    if pulsing {
        paint_radial_glow(
            painter,
            dot,
            13.0,
            with_alpha(color, 0.30 * pulse),
            with_alpha(color, 0.0),
        );
    }
    painter.circle_filled(dot, 3.3, with_alpha(color, pulse));
    painter.text(
        pos2(rect.left() + 26.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        font,
        TEXT2,
    );
}

pub fn copy_text_button(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash,
    text: &str,
    label: &str,
    now: f64,
) -> bool {
    let base = ui.make_persistent_id(("copybtn", id_salt));
    let flash_id = base.with("flash");
    let copied = ui
        .data(|d| d.get_temp::<f64>(flash_id))
        .map(|t| now - t < 1.8)
        .unwrap_or(false);
    let shown = if copied { "Скопировано" } else { label };
    let font = FontId::proportional(11.5);
    let galley = ui
        .painter()
        .layout_no_wrap(shown.to_owned(), font.clone(), TEXT2);
    let width = 26.0 + galley.size().x + 9.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 26.0), Sense::click());
    let t = ui.ctx().animate_bool_with_time(base, resp.hovered(), 0.12);
    let painter = ui.painter();
    if t > 0.01 {
        painter.rect_filled(rect, Rounding::same(8.0), with_alpha(SURFACE3, t));
    }
    let color = if copied {
        SUCCESS
    } else {
        lerp_color(TEXT2, TEXT, t)
    };
    paint_icon(
        painter,
        pos2(rect.left() + 12.0, rect.center().y),
        14.0,
        if copied { Icon::Check } else { Icon::Copy },
        color,
        1.5,
    );
    painter.text(
        pos2(rect.left() + 24.0, rect.center().y),
        Align2::LEFT_CENTER,
        shown,
        font,
        color,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if resp.clicked() {
        ui.ctx().copy_text(text.to_owned());
        ui.data_mut(|d| d.insert_temp(flash_id, now));
        true
    } else {
        false
    }
}

pub fn paint_thinking_dots(painter: &egui::Painter, rect: Rect, now: f64) {
    for i in 0..3 {
        let phase = now as f32 * 6.0 - i as f32 * 0.75;
        let wave = phase.sin();
        let bounce = wave.max(0.0) * 4.5;
        let alpha = 0.35 + 0.55 * (0.5 + 0.5 * wave);
        let pos = pos2(
            rect.left() + 8.0 + i as f32 * 13.0,
            rect.center().y - bounce,
        );
        painter.circle_filled(pos, 3.0, with_alpha(ACCENT, alpha));
    }
}

pub fn paint_waveform(painter: &egui::Painter, rect: Rect, now: f64, active: bool) {
    let bars = 26usize;
    let gap = 3.0;
    let bar_w = ((rect.width() - gap * (bars - 1) as f32) / bars as f32).max(2.0);
    for i in 0..bars {
        let fi = i as f32;
        let seed = ((fi * 12.9898 + 4.1).sin() * 43758.5453).fract().abs();
        let wave = (now as f32 * 6.2 + fi * 0.55).sin() * 0.5 + 0.5;
        let level = if active {
            0.18 + 0.62 * seed * (0.35 + 0.65 * wave)
        } else {
            0.10 + 0.16 * seed
        };
        let h = (rect.height() * level.clamp(0.06, 0.98)).max(2.5);
        let x = rect.left() + fi * (bar_w + gap);
        let bar = Rect::from_min_max(
            pos2(x, rect.bottom() - h),
            pos2(x + bar_w, rect.bottom()),
        );
        let color = lerp_color(ACCENT, PURPLE, fi / (bars - 1) as f32);
        painter.rect_filled(bar, Rounding::same(bar_w * 0.5), with_alpha(color, if active { 0.9 } else { 0.5 }));
    }
}
