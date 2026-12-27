use eframe::egui::{
    self, collapsing_header::CollapsingState, pos2, vec2, Align, Align2, Color32, CursorIcon,
    FontId, Frame, Label, Layout, Margin, RichText, Rounding, Sense, Stroke, Ui,
};

use crate::app::Pending;
use crate::backend::Config;
use crate::icons::{paint_icon, Icon};
use crate::markdown;
use crate::model::{ChatMessage, Role, Session, ToolRecord, ToolStatus};
use crate::theme::*;
use crate::widgets;

struct Suggestion {
    title: &'static str,
    subtitle: &'static str,
    prompt: &'static str,
    icon: Icon,
}

const AGENT_SUGGESTIONS: &[Suggestion] = &[
    Suggestion {
        title: "Файлы на рабочем столе",
        subtitle: "Показать, что лежит на Desktop",
        prompt: "Покажи файлы на рабочем столе",
        icon: Icon::Folder,
    },
    Suggestion {
        title: "Ресурсы компьютера",
        subtitle: "Диски, память и версия ОС",
        prompt: "Сколько свободно места на дисках и в памяти?",
        icon: Icon::Cpu,
    },
    Suggestion {
        title: "Что ты умеешь?",
        subtitle: "Возможности агента и инструменты",
        prompt: "Что ты умеешь?",
        icon: Icon::Sparkles,
    },
    Suggestion {
        title: "Пример кода на Rust",
        subtitle: "Markdown и подсветка синтаксиса",
        prompt: "Пример кода на Rust",
        icon: Icon::Terminal,
    },
];

const CHAT_SUGGESTIONS: &[Suggestion] = &[
    Suggestion {
        title: "Что ты умеешь?",
        subtitle: "Возможности ассистента",
        prompt: "Что ты умеешь?",
        icon: Icon::Sparkles,
    },
    Suggestion {
        title: "План на день",
        subtitle: "Помочь распределить дела",
        prompt: "Помоги спланировать день",
        icon: Icon::Clock,
    },
    Suggestion {
        title: "Как работает нейросеть?",
        subtitle: "Простое объяснение",
        prompt: "Как работает нейросеть?",
        icon: Icon::Zap,
    },
    Suggestion {
        title: "Пример кода на Rust",
        subtitle: "Markdown и подсветка синтаксиса",
        prompt: "Пример кода на Rust",
        icon: Icon::Terminal,
    },
];

/// Действие пользователя с карточкой инструмента в чате.
#[derive(Clone, Copy, Debug)]
pub enum ToolUiAction {
    Approve(u64, usize),
    Deny(u64, usize),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SendAction {
    None,
    Send,
    Stop,
}

pub fn fmt_elapsed(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms} мс")
    } else {
        format!("{:.1} с", ms as f64 / 1000.0)
    }
}

fn plural_messages(n: usize) -> String {
    let n_mod100 = n % 100;
    let n_mod10 = n % 10;
    let word = if (11..=14).contains(&n_mod100) {
        "сообщений"
    } else if n_mod10 == 1 {
        "сообщение"
    } else if (2..=4).contains(&n_mod10) {
        "сообщения"
    } else {
        "сообщений"
    };
    format!("{n} {word}")
}

// ---------- sidebar ----------
pub fn new_chat_button(ui: &mut Ui, _now: f64) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
    let id = ui.make_persistent_id("new_chat_btn");
    let t = ui.ctx().animate_bool_with_time(id, resp.hovered(), 0.14);
    let painter = ui.painter();

    let fill = lerp_color(SURFACE2, Color32::from_rgb(14, 42, 53), t);
    let border = lerp_color(BORDER_BRIGHT, with_alpha(ACCENT, 0.6), t);
    painter.rect_filled(rect, Rounding::same(12.0), fill);
    painter.rect_stroke(rect, Rounding::same(12.0), Stroke::new(1.0_f32, border));
    // Тонкий блик сверху.
    let shine = egui::Rect::from_min_max(
        pos2(rect.left() + 12.0, rect.top() + 1.0),
        pos2(rect.right() - 12.0, rect.top() + 2.0),
    );
    painter.rect_filled(shine, Rounding::same(1.0), with_alpha(ACCENT, 0.10 + 0.20 * t));

    let (ir, _) = (
        egui::Rect::from_center_size(
            pos2(rect.left() + 24.0, rect.center().y),
            vec2(24.0, 24.0),
        ),
        (),
    );
    painter.rect_filled(ir, Rounding::same(8.0), with_alpha(ACCENT, 0.12 + 0.10 * t));
    paint_icon(
        painter,
        ir.center(),
        14.0,
        Icon::Plus,
        lerp_color(ACCENT, ACCENT_HOVER, t),
        1.9,
    );
    painter.text(
        pos2(rect.left() + 44.0, rect.center().y),
        Align2::LEFT_CENTER,
        "Новый чат",
        FontId::proportional(13.5),
        lerp_color(TEXT, ACCENT_HOVER, t),
    );

    // Подсказка клавиш.
    let kbd = egui::Rect::from_center_size(
        pos2(rect.right() - 34.0, rect.center().y),
        vec2(40.0, 20.0),
    );
    painter.rect_filled(kbd, Rounding::same(6.0), with_alpha(BG_DEEP, 0.55));
    painter.rect_stroke(kbd, Rounding::same(6.0), Stroke::new(1.0_f32, BORDER));
    painter.text(
        kbd.center(),
        Align2::CENTER_CENTER,
        "Ctrl+N",
        code_font(8.5),
        TEXT3,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.clicked()
}

pub fn session_row(
    ui: &mut Ui,
    _now: f64,
    sess: &Session,
    active: bool,
    pending: bool,
) -> (bool, bool) {
    let width = (ui.available_width() - 8.0).max(120.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 58.0), Sense::click());
    let id = ui.make_persistent_id(("session_row", sess.id));
    let hover_t = ui.ctx().animate_bool_with_time(id, resp.hovered(), 0.12);
    let p = ui.painter().clone();

    let clear = Color32::from_rgba_unmultiplied(0, 0, 0, 0);
    let fill = if active {
        Color32::from_rgb(14, 34, 43)
    } else {
        lerp_color(clear, SURFACE2, hover_t * 0.9)
    };
    p.rect_filled(rect, Rounding::same(13.0), fill);
    if active {
        p.rect_stroke(
            rect,
            Rounding::same(13.0),
            Stroke::new(1.0_f32, with_alpha(ACCENT, 0.35)),
        );
        let bar = egui::Rect::from_min_size(
            pos2(rect.left() + 1.0, rect.top() + 13.0),
            vec2(3.0, rect.height() - 26.0),
        );
        p.rect_filled(bar, Rounding::same(2.0), ACCENT);
    }

    // Иконка диалога.
    let icon_box = egui::Rect::from_center_size(
        pos2(rect.left() + 28.0, rect.center().y),
        vec2(30.0, 30.0),
    );
    p.rect_filled(
        icon_box,
        Rounding::same(9.0),
        if active {
            with_alpha(ACCENT, 0.14)
        } else {
            with_alpha(SURFACE3, 0.55 + 0.45 * hover_t)
        },
    );
    p.rect_stroke(
        icon_box,
        Rounding::same(9.0),
        Stroke::new(
            1.0_f32,
            if active {
                with_alpha(ACCENT, 0.35)
            } else {
                with_alpha(BORDER_BRIGHT, 0.7)
            },
        ),
    );
    paint_icon(
        &p,
        icon_box.center(),
        14.5,
        Icon::Chat,
        if active {
            ACCENT
        } else {
            lerp_color(TEXT3, TEXT2, hover_t)
        },
        1.5,
    );

    let del_rect = egui::Rect::from_center_size(
        pos2(rect.right() - 20.0, rect.center().y),
        vec2(28.0, 28.0),
    );
    let show_del = active || hover_t > 0.05;
    if show_del {
        let del_resp = ui.interact(del_rect, id.with("delete"), Sense::click());
        let dt = ui
            .ctx()
            .animate_bool_with_time(id.with("delhover"), del_resp.hovered(), 0.1);
        if del_resp.hovered() {
            p.rect_filled(del_rect, Rounding::same(8.0), with_alpha(ERROR, 0.14));
        }
        let base_col = if active { TEXT3 } else { with_alpha(TEXT3, hover_t) };
        paint_icon(
            &p,
            del_rect.center(),
            14.0,
            Icon::Trash,
            lerp_color(base_col, ERROR, dt),
            1.5,
        );
        if del_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if del_resp.clicked() {
            return (false, true);
        }
    }

    let text_left = rect.left() + 50.0;
    let text_right = rect.right() - if show_del { 38.0 } else { 12.0 };
    let max_chars = (((text_right - text_left) / 7.4).max(6.0)) as usize;
    let title = truncate_chars(&sess.title, max_chars);
    p.text(
        pos2(text_left, rect.top() + 20.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(13.5),
        if active {
            TEXT
        } else {
            lerp_color(TEXT2, TEXT, hover_t)
        },
    );

    let sub = if pending {
        "печатает…".to_owned()
    } else if sess.messages.is_empty() {
        "пусто".to_owned()
    } else {
        format!(
            "{} · {}",
            plural_messages(sess.messages.len()),
            human_time(sess.updated_at)
        )
    };
    p.text(
        pos2(text_left, rect.top() + 39.0),
        Align2::LEFT_CENTER,
        sub,
        FontId::proportional(10.8),
        if pending { AMBER } else { TEXT3 },
    );

    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    (resp.clicked(), false)
}

pub fn sidebar_footer(
    ui: &mut Ui,
    online: Option<bool>,
    config: &Config,
    now: f64,
    warning: Option<&str>,
) {
    Frame::none()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(Rounding::same(13.0))
        .inner_margin(Margin::symmetric(11.0, 9.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let color = match online {
                    Some(true) => SUCCESS,
                    Some(false) => ERROR,
                    None => AMBER,
                };
                let (dr, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                let pulse = 0.55 + 0.45 * (0.5 + 0.5 * (now as f32 * 4.0).sin());
                widgets::paint_radial_glow(
                    ui.painter(),
                    dr.center(),
                    9.0,
                    with_alpha(color, 0.32 * pulse),
                    with_alpha(color, 0.0),
                );
                ui.painter().circle_filled(dr.center(), 3.2, color);
                ui.vertical(|ui| {
                    let text = match online {
                        Some(true) => "Сервер на связи",
                        Some(false) => "Сервер недоступен",
                        None => "Проверка соединения…",
                    };
                    ui.label(
                        RichText::new(text).size(12.0).color(match online {
                            Some(false) => ERROR,
                            Some(true) => TEXT,
                            None => TEXT2,
                        }),
                    );
                    let host = config
                        .server_url
                        .trim_start_matches("https://")
                        .trim_start_matches("http://")
                        .to_owned();
                    ui.label(
                        RichText::new(truncate_chars(&host, 30))
                            .font(code_font(9.5))
                            .color(TEXT3),
                    );
                });
            });
        });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let (dr, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
        let c = if config.token.is_empty() { ERROR } else { SUCCESS };
        ui.painter().circle_filled(dr.center(), 3.0, c);
        ui.label(
            RichText::new(if config.token.is_empty() {
                "API-токен не задан"
            } else {
                "API-токен подключён"
            })
            .size(11.0)
            .color(TEXT3),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new("v0.5").font(code_font(9.5)).color(TEXT3));
        });
    });
    if let Some(w) = warning {
        if !config.token.is_empty() || !w.contains("не указан") {
            ui.add_space(4.0);
            ui.add(
                Label::new(
                    RichText::new(truncate_chars(w, 90))
                        .size(10.5)
                        .color(AMBER),
                )
                .wrap(),
            );
        }
    }
}

// ---------- HUD ----------
pub fn hud_card<R>(ui: &mut Ui, icon: Icon, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
        paint_icon(ui.painter(), r.center(), 12.0, icon, ACCENT_DIM, 1.5);
        ui.add_space(1.0);
        ui.label(RichText::new(label).font(code_font(9.5)).color(TEXT3));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (line, _) = ui.allocate_exact_size(vec2((ui.available_width() - 4.0).max(0.0), 1.0), Sense::hover());
            if line.width() > 4.0 {
                widgets::paint_hline_gradient(
                    ui.painter(),
                    line,
                    with_alpha(BORDER, 0.9),
                    with_alpha(BORDER, 0.15),
                );
            }
        });
    });
    ui.add_space(6.0);
    let inner = Frame::none()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(Rounding::same(14.0))
        .inner_margin(Margin::symmetric(14.0, 12.0))
        .show(ui, add)
        .inner;
    ui.add_space(14.0);
    inner
}

pub fn hud_kv(ui: &mut Ui, label: &str, value: &str, value_color: Color32) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(11.5).color(TEXT3));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .font(code_font(11.0))
                    .color(value_color),
            );
        });
    });
}

/// Кликабельная строка «ключ → значение» (например, выбор рабочей папки).
pub fn hud_kv_button(ui: &mut Ui, label: &str, value: &str, value_color: Color32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(
        vec2(ui.available_width(), 26.0),
        Sense::click(),
    );
    let id = ui.make_persistent_id(("hud_kv_btn", label));
    let t = ui.ctx().animate_bool_with_time(id, resp.hovered(), 0.12);
    let p = ui.painter();
    if t > 0.01 {
        p.rect_filled(rect.expand2(vec2(4.0, 0.0)), Rounding::same(7.0), with_alpha(SURFACE3, 0.75 * t));
        p.rect_stroke(
            rect.expand2(vec2(4.0, 0.0)),
            Rounding::same(7.0),
            Stroke::new(1.0_f32, with_alpha(ACCENT, 0.35 * t)),
        );
    }
    p.text(
        pos2(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.5),
        lerp_color(TEXT3, TEXT2, t),
    );
    p.text(
        pos2(rect.right(), rect.center().y),
        Align2::RIGHT_CENTER,
        value,
        code_font(11.0),
        lerp_color(value_color, ACCENT_HOVER, t),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let resp = resp.on_hover_text("Нажмите, чтобы выбрать рабочую папку агента");
    resp.clicked()
}

pub fn stat_tile(ui: &mut Ui, width: f32, label: &str, value: &str, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 52.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(10.0), SURFACE2);
    p.rect_stroke(rect, Rounding::same(10.0), Stroke::new(1.0_f32, BORDER));
    let shine = egui::Rect::from_min_max(
        pos2(rect.left() + 8.0, rect.top() + 1.0),
        pos2(rect.right() - 8.0, rect.top() + 2.0),
    );
    p.rect_filled(shine, Rounding::same(1.0), with_alpha(TEXT, 0.05));
    p.text(
        pos2(rect.left() + 10.0, rect.top() + 15.0),
        Align2::LEFT_CENTER,
        label,
        code_font(8.0),
        TEXT3,
    );
    let max_chars = (((width - 20.0) / 8.2).max(4.0)) as usize;
    p.text(
        pos2(rect.left() + 10.0, rect.top() + 34.0),
        Align2::LEFT_CENTER,
        truncate_chars(value, max_chars),
        display_font(14.5),
        color,
    );
}

/// Строка последнего вызова инструмента в карточке «АГЕНТ» HUD.
pub fn recent_tool_row(ui: &mut Ui, name: &str, status: ToolStatus) {
    let col = match status {
        ToolStatus::Pending => AMBER,
        ToolStatus::Ok => SUCCESS,
        ToolStatus::Error => ERROR,
        ToolStatus::Denied => TEXT3,
    };
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(16.0, 18.0), Sense::hover());
        paint_icon(ui.painter(), r.center(), 12.5, tool_icon(name), col, 1.5);
        ui.label(
            RichText::new(truncate_chars(tool_label(name), 22))
                .size(11.5)
                .color(TEXT2),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (dr, _) = ui.allocate_exact_size(vec2(10.0, 18.0), Sense::hover());
            ui.painter().circle_filled(dr.center(), 2.8, col);
        });
    });
}

pub fn feature_row(ui: &mut Ui, label: &str, enabled: bool) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(16.0, 18.0), Sense::hover());
        paint_icon(
            ui.painter(),
            r.center(),
            13.0,
            Icon::Check,
            if enabled { ACCENT } else { TEXT3 },
            1.6,
        );
        ui.label(
            RichText::new(label)
                .size(12.2)
                .color(if enabled { TEXT2 } else { TEXT3 }),
        );
    });
}

pub fn connection_block(
    ui: &mut Ui,
    online: Option<bool>,
    host: &str,
    has_token: bool,
    now: f64,
) {
    let color = match online {
        Some(true) => SUCCESS,
        Some(false) => ERROR,
        None => AMBER,
    };
    ui.horizontal(|ui| {
        let (dr, _) = ui.allocate_exact_size(vec2(18.0, 22.0), Sense::hover());
        let pulse = 0.55 + 0.45 * (0.5 + 0.5 * (now as f32 * 4.0).sin());
        widgets::paint_radial_glow(
            ui.painter(),
            dr.center(),
            11.0,
            with_alpha(color, 0.35 * pulse),
            with_alpha(color, 0.0),
        );
        ui.painter().circle_filled(dr.center(), 3.6, color);
        let text = match online {
            Some(true) => "В СЕТИ",
            Some(false) => "ОФФЛАЙН",
            None => "ПРОВЕРКА…",
        };
        ui.label(
            RichText::new(text)
                .font(display_font(14.5))
                .color(if online == Some(false) { ERROR } else { TEXT }),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            status_chip(
                ui,
                "HTTPS · SSE",
                ACCENT_SOFT,
            );
        });
    });
    ui.add_space(2.0);
    ui.label(
        RichText::new(truncate_chars(host, 32))
            .font(code_font(10.0))
            .color(TEXT3),
    );
    ui.add_space(8.0);
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    widgets::paint_hline_gradient(
        ui.painter(),
        line,
        with_alpha(BORDER, 0.9),
        with_alpha(BORDER, 0.1),
    );
    ui.add_space(6.0);
    hud_kv(
        ui,
        "Токен",
        if has_token { "активен" } else { "не задан" },
        if has_token { SUCCESS } else { ERROR },
    );
}

pub fn secondary_button(
    ui: &mut Ui,
    id_salt: &str,
    icon: Icon,
    label: &str,
    enabled: bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(
        vec2(ui.available_width(), 38.0),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let id = ui.make_persistent_id(("secbtn", id_salt));
    let t = ui
        .ctx()
        .animate_bool_with_time(id, resp.hovered() && enabled, 0.14);
    let p = ui.painter();
    let fill = if enabled {
        lerp_color(SURFACE2, SURFACE3, t)
    } else {
        SURFACE
    };
    let border = lerp_color(BORDER, with_alpha(ACCENT, 0.5), t);
    p.rect_filled(rect, Rounding::same(11.0), fill);
    p.rect_stroke(rect, Rounding::same(11.0), Stroke::new(1.0_f32, border));
    let box_rect = egui::Rect::from_center_size(
        pos2(rect.left() + 22.0, rect.center().y),
        vec2(26.0, 26.0),
    );
    p.rect_filled(
        box_rect,
        Rounding::same(8.0),
        with_alpha(if enabled { ACCENT } else { TEXT3 }, 0.08 + 0.08 * t),
    );
    paint_icon(
        p,
        box_rect.center(),
        15.0,
        icon,
        if enabled {
            lerp_color(TEXT2, ACCENT_HOVER, t)
        } else {
            TEXT3
        },
        1.5,
    );
    p.text(
        pos2(rect.left() + 42.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.5),
        if enabled {
            lerp_color(TEXT2, TEXT, t)
        } else {
            TEXT3
        },
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    enabled && resp.clicked()
}

// ---------- header ----------
pub fn model_badge(ui: &mut Ui, model: &str) {
    let text = truncate_chars(model, 20);
    let galley = ui
        .painter()
        .layout_no_wrap(text.clone(), code_font(9.5), ACCENT_SOFT);
    let (rect, _) = ui.allocate_exact_size(vec2(galley.size().x + 16.0, 20.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(6.0), SURFACE2);
    p.rect_stroke(rect, Rounding::same(6.0), Stroke::new(1.0_f32, BORDER_BRIGHT));
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        code_font(9.5),
        ACCENT_SOFT,
    );
}

/// Индикатор режима агента в шапке.
pub fn agent_badge(ui: &mut Ui, enabled: bool) {
    let text = if enabled { "Агент" } else { "Чат" };
    let color = if enabled { ACCENT } else { TEXT3 };
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), FontId::proportional(11.5), TEXT);
    let w = 34.0 + galley.size().x + 8.0;
    let (rect, _) = ui.allocate_exact_size(vec2(w, 28.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(
        rect,
        Rounding::same(14.0),
        if enabled {
            with_alpha(ACCENT, 0.10)
        } else {
            SURFACE
        },
    );
    p.rect_stroke(
        rect,
        Rounding::same(14.0),
        Stroke::new(
            1.0_f32,
            if enabled {
                with_alpha(ACCENT, 0.38)
            } else {
                BORDER
            },
        ),
    );
    paint_icon(
        p,
        pos2(rect.left() + 17.0, rect.center().y),
        13.0,
        if enabled { Icon::Zap } else { Icon::Chat },
        color,
        1.6,
    );
    p.text(
        pos2(rect.left() + 28.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(11.5),
        if enabled { ACCENT_SOFT } else { TEXT3 },
    );
}

// ---------- hero ----------
pub fn hero_ui(
    ui: &mut Ui,
    now: f64,
    thinking: bool,
    agent_enabled: bool,
) -> Option<String> {
    let mut clicked: Option<String> = None;
    let suggestions = if agent_enabled {
        AGENT_SUGGESTIONS
    } else {
        CHAT_SUGGESTIONS
    };
    let avail_w = ui.available_width();
    let avail_h = ui.available_height();

    egui::ScrollArea::vertical()
        .id_salt("hero_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space((avail_h * 0.07).clamp(14.0, 60.0));
                let (orb_rect, _) = ui.allocate_exact_size(vec2(210.0, 190.0), Sense::hover());
                widgets::paint_orb(ui.painter(), orb_rect.center(), 66.0, now, thinking);
                ui.add_space(10.0);
                ui.label(
                    RichText::new("Чем помочь?")
                        .font(display_font(34.0))
                        .color(TEXT),
                );
                ui.add_space(8.0);
                let sub_w = (avail_w - 64.0).clamp(260.0, 520.0);
                ui.allocate_ui_with_layout(
                    vec2(sub_w, 0.0),
                    Layout::top_down(Align::Center),
                    |ui| {
                        let sub = if agent_enabled {
                            "Atlas — локальный ИИ-агент. Спросите что угодно, попросите код, файл или команду — действия на компьютере выполняются только с вашего подтверждения."
                        } else {
                            "Atlas — локальный ИИ-ассистент. Задайте вопрос, попросите код или прикрепите изображение."
                        };
                        ui.add(
                            Label::new(RichText::new(sub).size(14.0).color(TEXT2)).wrap(),
                        );
                    },
                );
                ui.add_space(14.0);

                // Пилюли возможностей.
                let shell_pill = if cfg!(windows) { "PowerShell" } else { "bash" };
                let pills: &[(&str, Icon)] = if agent_enabled {
                    &[
                        (shell_pill, Icon::Terminal),
                        ("Файлы и папки", Icon::Folder),
                        ("Система", Icon::Cpu),
                        ("С подтверждением", Icon::Shield),
                    ]
                } else {
                    &[
                        ("Текст и код", Icon::Chat),
                        ("Markdown", Icon::Sparkles),
                    ]
                };
                ui.horizontal(|ui| {
                    let widths: Vec<f32> = pills
                        .iter()
                        .map(|(t, _)| 40.0 + t.chars().count() as f32 * 6.4)
                        .collect();
                    let gap = 8.0;
                    let total: f32 = widths.iter().sum::<f32>() + gap * (pills.len() - 1) as f32;
                    ui.add_space(((avail_w - total) * 0.5).max(0.0));
                    for ((text, icon), w) in pills.iter().zip(widths.iter()) {
                        capability_pill(ui, text, *icon, *w);
                        ui.add_space(gap);
                    }
                });

                ui.add_space(26.0);

                let cols = if avail_w >= 640.0 { 2 } else { 1 };
                let gap = 12.0;
                let grid_w = (avail_w - 48.0).min(636.0);
                let chip_w = if cols == 2 {
                    (grid_w - gap) / 2.0
                } else {
                    grid_w.clamp(240.0, 440.0)
                };
                for row in suggestions.chunks(cols) {
                    let total = chip_w * row.len() as f32 + gap * (row.len() - 1) as f32;
                    let pad = ((avail_w - total) * 0.5).max(0.0);
                    ui.horizontal(|ui| {
                        ui.add_space(pad);
                        for s in row {
                            if suggestion_card(ui, s, chip_w, now) {
                                clicked = Some(s.prompt.to_owned());
                            }
                            ui.add_space(gap);
                        }
                    });
                    ui.add_space(10.0);
                }
                ui.add_space(8.0);
            });
        });

    clicked
}

fn capability_pill(ui: &mut Ui, text: &str, icon: Icon, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 28.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(14.0), with_alpha(SURFACE, 0.85));
    p.rect_stroke(rect, Rounding::same(14.0), Stroke::new(1.0_f32, BORDER));
    paint_icon(
        p,
        pos2(rect.left() + 16.0, rect.center().y),
        13.0,
        icon,
        ACCENT_DIM,
        1.5,
    );
    p.text(
        pos2(rect.left() + 28.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(11.5),
        TEXT2,
    );
}

fn suggestion_card(ui: &mut Ui, s: &Suggestion, width: f32, _now: f64) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 64.0), Sense::click());
    let id = ui.make_persistent_id(("sugg", s.prompt));
    let t = ui.ctx().animate_bool_with_time(id, resp.hovered(), 0.16);
    let p = ui.painter().clone();

    let fill = lerp_color(SURFACE, SURFACE2, t);
    let border = lerp_color(BORDER, with_alpha(ACCENT, 0.55), t);
    p.rect_filled(rect, Rounding::same(14.0), fill);
    p.rect_stroke(rect, Rounding::same(14.0), Stroke::new(1.0_f32, border));
    // Мягкое свечение слева при наведении.
    widgets::paint_radial_glow(
        &p,
        pos2(rect.left() + 28.0, rect.center().y),
        46.0,
        with_alpha(ACCENT, 0.10 * t),
        with_alpha(ACCENT, 0.0),
    );

    let box_rect = egui::Rect::from_center_size(
        pos2(rect.left() + 30.0, rect.center().y),
        vec2(34.0, 34.0),
    );
    p.rect_filled(
        box_rect,
        Rounding::same(10.0),
        with_alpha(ACCENT, 0.09 + 0.09 * t),
    );
    p.rect_stroke(
        box_rect,
        Rounding::same(10.0),
        Stroke::new(1.0_f32, with_alpha(ACCENT, 0.25 + 0.30 * t)),
    );
    paint_icon(
        &p,
        box_rect.center(),
        17.0,
        s.icon,
        lerp_color(ACCENT, ACCENT_HOVER, t),
        1.6,
    );

    let text_left = rect.left() + 58.0;
    let text_w = (rect.right() - 28.0 - text_left).max(40.0);
    let max_title = ((text_w / 7.4) as usize).max(8);
    let max_sub = ((text_w / 5.9) as usize).max(8);
    p.text(
        pos2(text_left, rect.top() + 24.0),
        Align2::LEFT_CENTER,
        truncate_chars(s.title, max_title),
        FontId::proportional(13.8),
        lerp_color(TEXT, Color32::WHITE, t),
    );
    p.text(
        pos2(text_left, rect.top() + 43.0),
        Align2::LEFT_CENTER,
        truncate_chars(s.subtitle, max_sub),
        FontId::proportional(11.3),
        lerp_color(TEXT3, TEXT2, t),
    );

    paint_icon(
        &p,
        pos2(rect.right() - 18.0, rect.center().y),
        13.0,
        Icon::ChevronRight,
        with_alpha(ACCENT_HOVER, 0.25 + 0.65 * t),
        1.8,
    );

    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.clicked()
}

// ---------- messages ----------
/// Отрисовывает сообщение. Для карточек инструментов, ожидающих
/// подтверждения, возвращает действие пользователя (выполнить/отклонить).
pub fn render_message(
    ui: &mut Ui,
    msg: &ChatMessage,
    now: f64,
    max_w: f32,
    confirm: Option<(u64, usize)>,
) -> Option<ToolUiAction> {
    let age = (now - msg.created_at).max(0.0) as f32;
    let t = (age / 0.34).clamp(0.0, 1.0);
    let ease = ease_out_cubic(t);
    let slide = (1.0 - ease) * 12.0;
    ui.add_space(slide);
    let mut action = None;
    ui.scope(|ui| {
        ui.set_opacity(ease);
        match msg.role {
            Role::User => render_user(ui, msg, max_w),
            Role::Assistant => {
                action = render_assistant(ui, msg, now, max_w, confirm);
            }
            Role::Error => render_error(ui, msg, max_w),
        }
    });
    ui.add_space(18.0);
    action
}

fn render_user(ui: &mut Ui, msg: &ChatMessage, max_w: f32) {
    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
        Frame::none()
            .fill(USER_BG)
            .stroke(Stroke::new(1.0_f32, USER_BORDER))
            .rounding(Rounding {
                nw: 18.0,
                ne: 18.0,
                sw: 18.0,
                se: 6.0,
            })
            .inner_margin(Margin {
                left: 14.0,
                right: 14.0,
                top: 10.0,
                bottom: 10.0,
            })
            .show(ui, |ui| {
                ui.set_max_width((max_w * 0.78 - 28.0).max(120.0));
                ui.add(
                    Label::new(RichText::new(&msg.text).size(14.5).color(TEXT)).wrap(),
                );
            });
    });
}

fn render_assistant(
    ui: &mut Ui,
    msg: &ChatMessage,
    now: f64,
    max_w: f32,
    confirm: Option<(u64, usize)>,
) -> Option<ToolUiAction> {
    let mut action = None;
    ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
        let (avatar_rect, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
        widgets::paint_orb(ui.painter(), avatar_rect.center(), 12.5, now, false);
        ui.add_space(8.0);
        ui.vertical(|ui| {
            let col_w = (max_w - 42.0).max(200.0);
            ui.set_width(col_w);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("ATLAS")
                        .font(display_font(12.5))
                        .color(ACCENT_SOFT),
                );
                if let Some(model) = &msg.model {
                    model_badge(ui, model);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(el) = msg.elapsed_ms {
                        ui.label(
                            RichText::new(fmt_elapsed(el))
                                .font(code_font(10.0))
                                .color(TEXT3),
                        );
                        ui.label(
                            RichText::new("·")
                                .font(code_font(10.0))
                                .color(with_alpha(TEXT3, 0.6)),
                        );
                    }
                    if msg.ts > 0 {
                        ui.label(
                            RichText::new(human_time(msg.ts))
                                .font(code_font(9.5))
                                .color(TEXT3),
                        );
                    }
                });
            });
            ui.add_space(6.0);
            if !msg.text.trim().is_empty() {
                markdown::render_markdown(ui, &msg.text, col_w, msg.id, now);
            }
            for (ti, tool) in msg.tools.iter().enumerate() {
                if !msg.text.trim().is_empty() || ti > 0 {
                    ui.add_space(8.0);
                }
                let awaiting = confirm == Some((msg.id, ti)) && tool.status == ToolStatus::Pending;
                if let Some(a) = render_tool_card(ui, msg.id, ti, tool, awaiting, now) {
                    action = Some(a);
                }
            }
            ui.add_space(2.0);
            if !msg.text.trim().is_empty() {
                widgets::copy_text_button(ui, ("msg", msg.id), &msg.text, "Копировать", now);
            }
        });
    });
    action
}

fn render_error(ui: &mut Ui, msg: &ChatMessage, max_w: f32) {
    ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
        let (r, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
        let p = ui.painter();
        let c = r.center();
        p.circle_filled(c, 12.0, with_alpha(ERROR, 0.16));
        p.circle_stroke(c, 12.0, Stroke::new(1.0_f32, with_alpha(ERROR, 0.65)));
        p.text(
            c,
            Align2::CENTER_CENTER,
            "!",
            display_font(15.0),
            ERROR,
        );
        ui.add_space(8.0);
        ui.scope(|ui| {
            ui.set_max_width((max_w * 0.86).min(640.0));
            Frame::none()
                .fill(ERROR_BG)
                .stroke(Stroke::new(1.0_f32, ERROR_BORDER))
                .rounding(Rounding::same(14.0))
                .inner_margin(Margin::symmetric(14.0, 11.0))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("ОШИБКА")
                            .font(display_font(11.0))
                            .color(ERROR),
                    );
                    ui.add_space(3.0);
                    ui.add(
                        Label::new(
                            RichText::new(&msg.text)
                                .size(13.5)
                                .color(Color32::from_rgb(255, 216, 216)),
                        )
                        .wrap(),
                    );
                });
        });
    });
}

pub fn render_pending(ui: &mut Ui, pending: &Pending, now: f64, max_w: f32) {
    let elapsed = (now - pending.start).max(0.0);
    ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
        let (avatar_rect, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
        widgets::paint_orb(ui.painter(), avatar_rect.center(), 12.5, now, true);
        ui.add_space(8.0);
        ui.vertical(|ui| {
            let col_w = (max_w - 42.0).max(200.0);
            ui.set_width(col_w);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("ATLAS")
                        .font(display_font(12.5))
                        .color(ACCENT_SOFT),
                );
                if let Some(model) = &pending.model {
                    model_badge(ui, model);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{elapsed:.1} с"))
                            .font(code_font(10.0))
                            .color(TEXT3),
                    );
                });
            });
            ui.add_space(7.0);

            // Скрываем недописанный блок tool во время стриминга.
            let visible = crate::agent::stream_display_text(&pending.answer);
            if visible.trim().is_empty() {
                let phrase = if elapsed < 1.2 {
                    "Анализирую запрос"
                } else if elapsed < 3.2 {
                    "Думаю"
                } else if elapsed < 7.0 {
                    "Формирую ответ"
                } else {
                    "Всё ещё работаю"
                };
                ui.horizontal(|ui| {
                    let (dots_rect, _) =
                        ui.allocate_exact_size(vec2(46.0, 20.0), Sense::hover());
                    widgets::paint_thinking_dots(ui.painter(), dots_rect, now);
                    ui.label(
                        RichText::new(format!("{phrase}…"))
                            .size(13.5)
                            .color(TEXT2),
                    );
                });
                ui.add_space(12.0);
                // Скелетон будущего ответа.
                let widths = [0.92, 0.74, 0.46];
                for (i, f) in widths.iter().enumerate() {
                    let (bar, _) = ui.allocate_exact_size(
                        vec2(col_w * f, 11.0),
                        Sense::hover(),
                    );
                    widgets::paint_shimmer_bar(
                        ui.painter(),
                        bar,
                        now + i as f64 * 0.35,
                        ACCENT,
                    );
                    ui.add_space(9.0);
                }
            } else {
                let cursor = if (now * 1.9).fract() < 0.55 { "▌" } else { "" };
                let live = format!("{}{}", visible.trim_end(), cursor);
                markdown::render_markdown(ui, &live, col_w, 0, now);
            }
        });
    });
    ui.add_space(18.0);
}

// ---------- tool cards ----------
fn tool_icon(name: &str) -> Icon {
    match name {
        "run_command" => Icon::Terminal,
        "read_file" => Icon::File,
        "write_file" => Icon::Download,
        "list_dir" => Icon::Folder,
        "system_info" => Icon::Cpu,
        "open" => Icon::Sparkles,
        _ => Icon::Terminal,
    }
}

pub fn tool_label(name: &str) -> &str {
    match name {
        "run_command" => {
            if cfg!(windows) {
                "Команда PowerShell"
            } else {
                "Команда bash"
            }
        }
        "read_file" => "Чтение файла",
        "write_file" => "Запись файла",
        "list_dir" => "Список файлов",
        "system_info" => "Сведения о системе",
        "open" => "Открыть",
        other => other,
    }
}

fn status_chip(ui: &mut Ui, text: &str, color: Color32) {
    let font = code_font(8.5);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), color);
    let w = galley.size().x + 26.0;
    let (rect, _) = ui.allocate_exact_size(vec2(w, 20.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(10.0), with_alpha(color, 0.10));
    p.rect_stroke(
        rect,
        Rounding::same(10.0),
        Stroke::new(1.0_f32, with_alpha(color, 0.35)),
    );
    p.circle_filled(pos2(rect.left() + 10.0, rect.center().y), 2.6, color);
    p.text(
        pos2(rect.left() + 17.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        font,
        color,
    );
}

fn render_tool_card(
    ui: &mut Ui,
    msg_id: u64,
    ti: usize,
    tool: &ToolRecord,
    awaiting: bool,
    now: f64,
) -> Option<ToolUiAction> {
    let mut action: Option<ToolUiAction> = None;

    let (status_text, status_color) = if awaiting {
        ("ТРЕБУЕТ ПОДТВЕРЖДЕНИЯ", AMBER)
    } else {
        match tool.status {
            ToolStatus::Pending => ("ВЫПОЛНЯЕТСЯ…", ACCENT),
            ToolStatus::Ok => ("ВЫПОЛНЕНО", SUCCESS),
            ToolStatus::Error => ("ОШИБКА", ERROR),
            ToolStatus::Denied => ("ОТКЛОНЕНО", TEXT3),
        }
    };
    let tint = match tool.status {
        ToolStatus::Denied => TEXT3,
        ToolStatus::Error => ERROR,
        _ if awaiting => AMBER,
        _ => ACCENT,
    };
    let pulse = 0.5 + 0.5 * (now as f32 * 3.4).sin();
    let border = if awaiting {
        with_alpha(AMBER, 0.42 + 0.38 * pulse)
    } else if tool.status == ToolStatus::Pending {
        with_alpha(ACCENT, 0.30 + 0.30 * pulse)
    } else {
        BORDER_BRIGHT
    };
    let show_summary = tool.name != "system_info" && !tool.summary.trim().is_empty();

    Frame::none()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0_f32, border))
        .rounding(Rounding::same(14.0))
        .inner_margin(Margin::symmetric(12.0, 10.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                widgets::icon_tile(ui, 32.0, tool_icon(&tool.name), tint, awaiting);
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.add_space(1.0);
                    ui.label(
                        RichText::new(if awaiting {
                            "ИНСТРУМЕНТ · ЗАПРОС"
                        } else {
                            "ИНСТРУМЕНТ"
                        })
                        .font(code_font(8.0))
                        .color(if awaiting { AMBER } else { TEXT3 }),
                    );
                    ui.label(
                        RichText::new(tool_label(&tool.name))
                            .font(display_font(13.5))
                            .color(TEXT),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    status_chip(ui, status_text, status_color);
                });
            });

            if show_summary {
                ui.add_space(8.0);
                let summary = tool.summary.clone();
                let text = if tool.name == "run_command" {
                    format!("› {summary}")
                } else {
                    summary
                };
                let cut: String = text.chars().take(700).collect();
                Frame::none()
                    .fill(CODE_BG)
                    .stroke(Stroke::new(1.0_f32, CODE_BORDER))
                    .rounding(Rounding::same(9.0))
                    .inner_margin(Margin::symmetric(10.0, 7.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(
                            Label::new(
                                RichText::new(cut)
                                    .font(code_font(11.5))
                                    .color(if tool.name == "run_command" {
                                        ACCENT_SOFT
                                    } else {
                                        TEXT
                                    }),
                            )
                            .wrap(),
                        );
                    });
            }

            if awaiting {
                ui.add_space(9.0);
                ui.add(
                    Label::new(
                        RichText::new(
                            "Atlas просит выполнить это действие на вашем компьютере. Проверьте команду и подтвердите.",
                        )
                        .size(11.3)
                        .color(TEXT2),
                    )
                    .wrap(),
                );
                ui.add_space(9.0);
                ui.horizontal(|ui| {
                    if pill_button(ui, "tool_ok", "Выполнить", true, true, now) {
                        action = Some(ToolUiAction::Approve(msg_id, ti));
                    }
                    ui.add_space(6.0);
                    if pill_button(ui, "tool_deny", "Отклонить", false, true, now) {
                        action = Some(ToolUiAction::Deny(msg_id, ti));
                    }
                });
            } else if !tool.output.trim().is_empty() {
                ui.add_space(8.0);
                let total = tool.output.chars().count();
                let default_open = total <= 640;
                let cid = ui.make_persistent_id(("tool_out", msg_id, ti));
                let state = CollapsingState::load_with_default_open(ui.ctx(), cid, default_open);
                state
                    .show_header(ui, |ui| {
                        ui.label(
                            RichText::new("ВЫВОД")
                                .font(code_font(8.5))
                                .color(TEXT3),
                        );
                        ui.label(
                            RichText::new(format!("{total} симв."))
                                .font(code_font(9.0))
                                .color(with_alpha(TEXT3, 0.75)),
                        );
                    })
                    .body(|ui| {
                        ui.add_space(4.0);
                        let display = cap_tool_output(&tool.output, 2600);
                        Frame::none()
                            .fill(CODE_BG)
                            .stroke(Stroke::new(1.0_f32, CODE_BORDER))
                            .rounding(Rounding::same(9.0))
                            .inner_margin(Margin::symmetric(10.0, 8.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.add(
                                    Label::new(
                                        RichText::new(display)
                                            .font(code_font(11.0))
                                            .color(CODE_TEXT),
                                    )
                                    .wrap(),
                                );
                            });
                    });
            }
        });
    action
}

fn cap_tool_output(s: &str, max_chars: usize) -> String {
    let total = s.chars().count();
    if total <= max_chars {
        return s.to_owned();
    }
    let cut: String = s.chars().take(max_chars).collect();
    format!("{cut}\n… (ещё {} символов)", total - max_chars)
}

/// Кнопка-пилюля в стиле HUD.
fn pill_button(
    ui: &mut Ui,
    id_salt: &str,
    label: &str,
    primary: bool,
    enabled: bool,
    _now: f64,
) -> bool {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), FontId::proportional(12.0), Color32::WHITE);
    let w = galley.size().x + 30.0;
    let (rect, resp) = ui.allocate_exact_size(
        vec2(w, 32.0),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let id = ui.make_persistent_id(("pill_btn", id_salt));
    let t = ui.ctx().animate_bool_with_time(id, resp.hovered() && enabled, 0.12);
    let p = ui.painter();
    let (fill, border, text_col) = if primary {
        (
            lerp_color(ACCENT, ACCENT_HOVER, t),
            ACCENT_HOVER,
            Color32::from_rgb(6, 16, 20),
        )
    } else {
        (
            lerp_color(SURFACE2, ERROR_BG, t),
            lerp_color(BORDER_BRIGHT, ERROR, t),
            lerp_color(TEXT2, ERROR, t),
        )
    };
    if primary {
        widgets::paint_radial_glow(
            p,
            rect.center(),
            w * 0.62,
            with_alpha(ACCENT, 0.10 + 0.10 * t),
            with_alpha(ACCENT, 0.0),
        );
    }
    p.rect_filled(rect, Rounding::same(9.0), fill);
    p.rect_stroke(rect, Rounding::same(9.0), Stroke::new(1.0_f32, border));
    let font = FontId::proportional(12.0);
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        if primary {
            FontId::new(12.0, display_font(12.0).family)
        } else {
            font
        },
        text_col,
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    enabled && resp.clicked()
}

/// Строка-переключатель (используется для режима агента).
pub fn toggle_row(ui: &mut Ui, label: &str, value: &mut bool, enabled: bool) -> bool {
    let mut changed = false;
    let (rect, resp) = ui.allocate_exact_size(
        vec2(ui.available_width(), 30.0),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let id = ui.make_persistent_id(("toggle_row", label));
    let t = ui.ctx().animate_bool_with_time(id, *value, 0.14);
    let p = ui.painter();
    p.text(
        pos2(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.2),
        if enabled {
            if *value { TEXT } else { TEXT2 }
        } else {
            TEXT3
        },
    );
    let sw = egui::Rect::from_center_size(
        pos2(rect.right() - 24.0, rect.center().y),
        vec2(36.0, 20.0),
    );
    let fill = lerp_color(SURFACE3, ACCENT_DIM, t);
    p.rect_filled(sw, Rounding::same(10.0), if enabled { fill } else { SURFACE2 });
    p.rect_stroke(
        sw,
        Rounding::same(10.0),
        Stroke::new(
            1.0_f32,
            if *value && enabled {
                with_alpha(ACCENT, 0.75)
            } else {
                BORDER_BRIGHT
            },
        ),
    );
    let knob_x = sw.left() + 10.0 + (sw.width() - 20.0) * t;
    p.circle_filled(
        pos2(knob_x, sw.center().y),
        7.0,
        if !enabled {
            TEXT3
        } else if *value {
            ACCENT_HOVER
        } else {
            TEXT2
        },
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if enabled && resp.clicked() {
        *value = !*value;
        changed = true;
    }
    changed
}

// ---------- composer ----------
/// Пилюля режима в композере: «Агент» / «Чат».
pub fn agent_chip(ui: &mut Ui, enabled: bool, busy: bool, _now: f64) -> bool {
    let text = if enabled { "Агент" } else { "Чат" };
    let icon = if enabled { Icon::Zap } else { Icon::Chat };
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), FontId::proportional(11.5), TEXT);
    let w = 36.0 + galley.size().x + 12.0;
    let (rect, resp) = ui.allocate_exact_size(
        vec2(w, 30.0),
        if busy { Sense::hover() } else { Sense::click() },
    );
    let id = ui.make_persistent_id("agent_chip");
    let t = ui.ctx().animate_bool_with_time(id, resp.hovered() && !busy, 0.12);
    let p = ui.painter();
    let (bg, border, fg, ic) = if enabled {
        (
            lerp_color(with_alpha(ACCENT, 0.12), with_alpha(ACCENT, 0.20), t),
            with_alpha(ACCENT, 0.45 + 0.25 * t),
            ACCENT_SOFT,
            ACCENT,
        )
    } else {
        (
            lerp_color(SURFACE2, SURFACE3, t),
            lerp_color(BORDER_BRIGHT, with_alpha(ACCENT, 0.4), t),
            TEXT2,
            TEXT3,
        )
    };
    p.rect_filled(rect, Rounding::same(9.0), bg);
    p.rect_stroke(rect, Rounding::same(9.0), Stroke::new(1.0_f32, border));
    paint_icon(p, pos2(rect.left() + 16.0, rect.center().y), 13.0, icon, ic, 1.6);
    p.text(
        pos2(rect.left() + 27.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(11.5),
        fg,
    );
    let clicked = !busy && resp.clicked();
    if !busy && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.on_hover_text("Режим агента: команды и работа с файлами на этом компьютере");
    clicked
}

pub fn send_button(
    ui: &mut Ui,
    can_send: bool,
    thinking: bool,
    stoppable: bool,
    now: f64,
) -> SendAction {
    let clickable = if thinking { stoppable } else { can_send };
    let (rect, resp) = ui.allocate_exact_size(
        vec2(42.0, 42.0),
        if clickable { Sense::click() } else { Sense::hover() },
    );
    let id = ui.make_persistent_id("send_btn");
    let t = ui
        .ctx()
        .animate_bool_with_time(id, resp.hovered() && clickable, 0.14);
    let p = ui.painter();
    let c = rect.center();
    let mut action = SendAction::None;

    if !thinking {
        if can_send {
            widgets::paint_radial_glow(
                p,
                c,
                32.0,
                with_alpha(ACCENT, 0.10 + 0.18 * t),
                with_alpha(ACCENT, 0.0),
            );
            let fill = lerp_color(ACCENT, ACCENT_HOVER, t);
            p.circle_filled(c, 20.5, fill);
            p.circle_filled(
                pos2(c.x - 3.0, c.y - 4.0),
                14.0,
                with_alpha(Color32::WHITE, 0.06 + 0.05 * t),
            );
            paint_icon(p, c, 19.0, Icon::ArrowUp, Color32::from_rgb(6, 16, 20), 2.1);
        } else {
            p.circle_filled(c, 20.5, SURFACE2);
            p.circle_stroke(c, 20.5, Stroke::new(1.0_f32, BORDER));
            paint_icon(p, c, 18.0, Icon::ArrowUp, TEXT3, 2.0);
        }
    } else if stoppable {
        // Остановить генерацию.
        widgets::paint_radial_glow(
            p,
            c,
            30.0,
            with_alpha(ERROR, 0.06 + 0.14 * t),
            with_alpha(ERROR, 0.0),
        );
        p.circle_filled(c, 20.5, lerp_color(SURFACE2, ERROR_BG, t));
        p.circle_stroke(
            c,
            20.5,
            Stroke::new(
                1.2_f32,
                with_alpha(ERROR, 0.45 + 0.35 * t),
            ),
        );
        paint_icon(p, c, 19.0, Icon::Stop, lerp_color(ERROR, Color32::from_rgb(255, 150, 150), t), 1.0);
    } else {
        p.circle_filled(c, 20.5, SURFACE3);
        let pr = 0.5 + 0.5 * (now as f32 * 4.0).sin();
        p.circle_stroke(
            c,
            20.5,
            Stroke::new(1.5_f32, with_alpha(ACCENT, 0.25 + 0.45 * pr)),
        );
        for i in 0..3 {
            let phase = now as f32 * 5.5 - i as f32 * 0.8;
            let wave = phase.sin().max(0.0);
            let x = c.x + (i as f32 - 1.0) * 6.5;
            p.circle_filled(
                pos2(x, c.y - wave * 2.4 + 1.0),
                2.0,
                with_alpha(ACCENT, 0.55 + 0.4 * wave),
            );
        }
    }

    if clickable {
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if resp.clicked() {
            action = if thinking {
                SendAction::Stop
            } else {
                SendAction::Send
            };
        }
    }
    let tip = if thinking && stoppable {
        "Остановить генерацию"
    } else if thinking {
        "Ожидание…"
    } else {
        "Отправить (Enter)"
    };
    resp.on_hover_text(tip);
    action
}
