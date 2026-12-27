use eframe::egui::{pos2, Color32, Painter, Pos2, Rect, Rounding, Shape, Stroke};

#[derive(Clone, Copy)]
#[allow(dead_code)]
pub enum Icon {
    Plus,
    Chat,
    Trash,
    Copy,
    Check,
    ArrowUp,
    Image,
    Mic,
    Sidebar,
    Sliders,
    Download,
    Sparkles,
    Terminal,
    Folder,
    File,
    Cpu,
    Shield,
    Stop,
    ChevronRight,
    Clock,
    Zap,
    Close,
    Mail,
}

pub fn paint_icon(painter: &Painter, center: Pos2, size: f32, icon: Icon, color: Color32, width: f32) {
    let s = size * 0.5;
    let pt = |x: f32, y: f32| pos2(center.x + x * s, center.y + y * s);
    let stroke = Stroke::new(width, color);
    let line = |pts: Vec<Pos2>| {
        painter.add(Shape::line(pts, stroke));
    };
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
        painter.rect_stroke(
            Rect::from_min_max(pt(x0, y0), pt(x1, y1)),
            Rounding::same(r * s),
            stroke,
        );
    };

    match icon {
        Icon::Plus => {
            line(vec![pt(-0.62, 0.0), pt(0.62, 0.0)]);
            line(vec![pt(0.0, -0.62), pt(0.0, 0.62)]);
        }
        Icon::Close => {
            line(vec![pt(-0.58, -0.58), pt(0.58, 0.58)]);
            line(vec![pt(0.58, -0.58), pt(-0.58, 0.58)]);
        }
        Icon::Check => {
            line(vec![pt(-0.65, 0.04), pt(-0.2, 0.48), pt(0.7, -0.5)]);
        }
        Icon::Chat => {
            rect(-0.78, -0.66, 0.78, 0.34, 0.32);
            line(vec![pt(-0.3, 0.34), pt(-0.44, 0.72), pt(0.02, 0.34)]);
        }
        Icon::Trash => {
            line(vec![pt(-0.62, -0.44), pt(0.62, -0.44)]);
            line(vec![
                pt(-0.24, -0.44),
                pt(-0.24, -0.68),
                pt(0.24, -0.68),
                pt(0.24, -0.44),
            ]);
            line(vec![
                pt(-0.44, -0.44),
                pt(-0.36, 0.68),
                pt(0.36, 0.68),
                pt(0.44, -0.44),
            ]);
            line(vec![pt(-0.14, -0.14), pt(-0.12, 0.42)]);
            line(vec![pt(0.14, -0.14), pt(0.12, 0.42)]);
        }
        Icon::Copy => {
            rect(-0.72, -0.72, 0.24, 0.28, 0.2);
            rect(-0.24, -0.24, 0.74, 0.74, 0.2);
        }
        Icon::ArrowUp => {
            line(vec![pt(0.0, 0.7), pt(0.0, -0.62)]);
            line(vec![pt(-0.52, -0.12), pt(0.0, -0.66), pt(0.52, -0.12)]);
        }
        Icon::Image => {
            rect(-0.8, -0.66, 0.8, 0.66, 0.22);
            painter.circle_filled(pt(-0.36, -0.24), 0.14 * s, color);
            line(vec![
                pt(-0.64, 0.46),
                pt(-0.12, -0.04),
                pt(0.22, 0.28),
                pt(0.42, 0.08),
                pt(0.68, 0.46),
            ]);
        }
        Icon::Mic => {
            rect(-0.24, -0.78, 0.24, -0.06, 0.24);
            let mut arc: Vec<Pos2> = Vec::new();
            for i in 0..=12 {
                let a = std::f32::consts::PI * (0.06 + 0.88 * i as f32 / 12.0);
                arc.push(pt(0.5 * a.cos(), -0.05 + 0.5 * a.sin()));
            }
            line(arc);
            line(vec![pt(0.0, 0.45), pt(0.0, 0.72)]);
            line(vec![pt(-0.3, 0.72), pt(0.3, 0.72)]);
        }
        Icon::Sidebar => {
            rect(-0.8, -0.66, 0.8, 0.66, 0.22);
            line(vec![pt(-0.22, -0.66), pt(-0.22, 0.66)]);
            line(vec![pt(-0.52, -0.28), pt(-0.52, -0.2)]);
        }
        Icon::Sliders => {
            for (y, knob) in [(-0.46, -0.24), (0.0, 0.28), (0.46, -0.06)] {
                line(vec![pt(-0.74, y), pt(0.74, y)]);
                painter.circle_filled(pt(knob, y), 0.16 * s, color);
            }
        }
        Icon::Download => {
            line(vec![pt(0.0, -0.68), pt(0.0, 0.26)]);
            line(vec![pt(-0.46, -0.2), pt(0.0, 0.28), pt(0.46, -0.2)]);
            line(vec![
                pt(-0.68, 0.4),
                pt(-0.68, 0.7),
                pt(0.68, 0.7),
                pt(0.68, 0.4),
            ]);
        }
        Icon::Sparkles => {
            line(vec![pt(-0.1, -0.72), pt(-0.1, 0.24)]);
            line(vec![pt(-0.56, -0.24), pt(0.36, -0.24)]);
            line(vec![pt(0.48, 0.04), pt(0.48, 0.68)]);
            line(vec![pt(0.16, 0.36), pt(0.8, 0.36)]);
        }
        Icon::Terminal => {
            rect(-0.82, -0.64, 0.82, 0.64, 0.24);
            line(vec![pt(-0.48, -0.2), pt(-0.16, 0.06), pt(-0.48, 0.32)]);
            line(vec![pt(0.04, 0.32), pt(0.44, 0.32)]);
        }
        Icon::Folder => {
            line(vec![
                pt(-0.78, 0.62),
                pt(-0.78, -0.52),
                pt(-0.26, -0.52),
                pt(-0.04, -0.3),
                pt(0.78, -0.3),
                pt(0.78, 0.62),
                pt(-0.78, 0.62),
            ]);
        }
        Icon::File => {
            line(vec![
                pt(-0.56, -0.8),
                pt(0.16, -0.8),
                pt(0.6, -0.36),
                pt(0.6, 0.8),
                pt(-0.56, 0.8),
                pt(-0.56, -0.8),
            ]);
            line(vec![pt(0.16, -0.8), pt(0.16, -0.36), pt(0.6, -0.36)]);
            line(vec![pt(-0.28, 0.1), pt(0.32, 0.1)]);
            line(vec![pt(-0.28, 0.4), pt(0.32, 0.4)]);
        }
        Icon::Cpu => {
            rect(-0.46, -0.46, 0.46, 0.46, 0.12);
            rect(-0.16, -0.16, 0.16, 0.16, 0.05);
            for v in [-0.28_f32, 0.0, 0.28] {
                line(vec![pt(v, -0.46), pt(v, -0.78)]);
                line(vec![pt(v, 0.46), pt(v, 0.78)]);
                line(vec![pt(-0.46, v), pt(-0.78, v)]);
                line(vec![pt(0.46, v), pt(0.78, v)]);
            }
        }
        Icon::Shield => {
            line(vec![
                pt(-0.66, -0.5),
                pt(0.0, -0.78),
                pt(0.66, -0.5),
                pt(0.66, 0.08),
                pt(0.38, 0.54),
                pt(0.0, 0.8),
                pt(-0.38, 0.54),
                pt(-0.66, 0.08),
                pt(-0.66, -0.5),
            ]);
            line(vec![pt(-0.26, 0.0), pt(-0.04, 0.24), pt(0.32, -0.18)]);
        }
        Icon::Stop => {
            let r = Rect::from_center_size(center, egui::vec2(size * 0.52, size * 0.52));
            painter.rect_filled(r, Rounding::same(size * 0.12), color);
        }
        Icon::ChevronRight => {
            line(vec![pt(-0.3, -0.52), pt(0.28, 0.0), pt(-0.3, 0.52)]);
        }
        Icon::Clock => {
            let mut ring: Vec<Pos2> = Vec::new();
            for i in 0..=24 {
                let a = i as f32 / 24.0 * std::f32::consts::TAU;
                ring.push(pt(0.72 * a.cos(), 0.72 * a.sin()));
            }
            line(ring);
            line(vec![pt(0.0, -0.42), pt(0.0, 0.04), pt(0.32, 0.22)]);
        }
        Icon::Zap => {
            line(vec![
                pt(0.14, -0.8),
                pt(-0.42, 0.06),
                pt(-0.04, 0.06),
                pt(-0.14, 0.8),
                pt(0.42, -0.06),
                pt(0.04, -0.06),
                pt(0.14, -0.8),
            ]);
        }
        Icon::Mail => {
            rect(-0.82, -0.56, 0.82, 0.56, 0.12);
            line(vec![pt(-0.82, -0.46), pt(0.0, 0.16), pt(0.82, -0.46)]);
        }
    }
}
