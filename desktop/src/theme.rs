use std::sync::Arc;

use eframe::egui::{
    self, Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Rounding, Stroke,
};

// ---------- Palette (dark "obsidian HUD" inspired by OpenUltron) ----------
pub const BG: Color32 = Color32::from_rgb(8, 11, 16);
pub const BG_DEEP: Color32 = Color32::from_rgb(5, 7, 11);
pub const SIDEBAR: Color32 = Color32::from_rgb(9, 12, 17);
pub const HEADER: Color32 = Color32::from_rgb(9, 12, 17);
pub const SURFACE: Color32 = Color32::from_rgb(13, 18, 25);
pub const SURFACE2: Color32 = Color32::from_rgb(18, 25, 34);
pub const SURFACE3: Color32 = Color32::from_rgb(23, 32, 44);
pub const BORDER: Color32 = Color32::from_rgb(25, 34, 46);
pub const BORDER_BRIGHT: Color32 = Color32::from_rgb(38, 52, 68);

pub const ACCENT: Color32 = Color32::from_rgb(34, 211, 238);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(103, 232, 249);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(24, 106, 122);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(126, 231, 244);
pub const PURPLE: Color32 = Color32::from_rgb(183, 148, 255);
pub const AMBER: Color32 = Color32::from_rgb(245, 165, 36);
pub const SUCCESS: Color32 = Color32::from_rgb(61, 220, 151);
pub const ERROR: Color32 = Color32::from_rgb(255, 107, 107);

pub const ERROR_BG: Color32 = Color32::from_rgb(30, 14, 16);
pub const ERROR_BORDER: Color32 = Color32::from_rgb(98, 40, 46);

pub const TEXT: Color32 = Color32::from_rgb(234, 240, 247);
pub const TEXT2: Color32 = Color32::from_rgb(142, 154, 170);
pub const TEXT3: Color32 = Color32::from_rgb(90, 102, 118);

pub const USER_BG: Color32 = Color32::from_rgb(13, 36, 46);
pub const USER_BORDER: Color32 = Color32::from_rgb(30, 84, 101);

pub const CODE_BG: Color32 = Color32::from_rgb(8, 13, 19);
pub const CODE_HEADER: Color32 = Color32::from_rgb(13, 20, 29);
pub const CODE_BORDER: Color32 = Color32::from_rgb(24, 36, 48);
pub const CODE_TEXT: Color32 = Color32::from_rgb(214, 226, 238);
pub const CODE_KEYWORD: Color32 = Color32::from_rgb(196, 167, 255);
pub const CODE_STRING: Color32 = Color32::from_rgb(155, 232, 160);
pub const CODE_NUMBER: Color32 = Color32::from_rgb(245, 190, 110);
pub const CODE_COMMENT: Color32 = Color32::from_rgb(101, 116, 136);

pub const DISPLAY_FAMILY: &str = "Display";

pub fn display_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(DISPLAY_FAMILY.into()))
}

pub fn code_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn setup(ctx: &Context) {
    setup_fonts(ctx);
    setup_style(ctx);
}

fn load_font(fonts: &mut FontDefinitions, name: &str, path: &str) -> bool {
    if let Ok(bytes) = std::fs::read(path) {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_owned(bytes)));
        true
    } else {
        false
    }
}

/// Встроенный шрифт (Manrope / JetBrains Mono, OFL) — чтобы Linux-сборка
/// выглядела одинаково на любой системе и не зависела от системных шрифтов.
fn embed_font(fonts: &mut FontDefinitions, name: &str, bytes: &'static [u8]) -> bool {
    fonts
        .font_data
        .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    true
}

fn setup_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();

    // Windows: системные Segoe UI / Consolas, если они есть.
    // Linux (и Windows без этих шрифтов): встроенные Manrope и JetBrains Mono.
    let has_ui = load_font(&mut fonts, "ui", r"C:\Windows\Fonts\segoeui.ttf")
        || embed_font(&mut fonts, "ui", include_bytes!("../assets/fonts/Manrope.ttf"));
    let has_display = load_font(&mut fonts, "display", r"C:\Windows\Fonts\seguisb.ttf")
        || embed_font(
            &mut fonts,
            "display",
            include_bytes!("../assets/fonts/Manrope.ttf"),
        );
    let has_code = load_font(&mut fonts, "code", r"C:\Windows\Fonts\consola.ttf")
        || embed_font(
            &mut fonts,
            "code",
            include_bytes!("../assets/fonts/JetBrainsMono.ttf"),
        );
    let has_sym = load_font(&mut fonts, "sym", r"C:\Windows\Fonts\seguisym.ttf");

    // CJK-фолбэк: модель иногда отвечает иероглифами, без этих шрифтов
    // вместо символов рисовались бы «кубики» (tofu). Ищем в типичных местах
    // Windows и Linux (шрифт необязателен — если нет, останутся системные).
    let cjk_paths: &[&str] = &[
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\simsun.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
        "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
        "/usr/share/fonts/truetype/arphic/uming.ttc",
    ];
    let mut cjk: Vec<String> = Vec::new();
    for path in cjk_paths {
        if cjk.len() >= 2 {
            break;
        }
        let name = format!("cjk_{}", cjk.len());
        if load_font(&mut fonts, &name, path) {
            cjk.push(name);
        }
    }

    let defaults_prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let defaults_mono = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    let mut proportional = Vec::new();
    if has_ui {
        proportional.push("ui".to_owned());
    }
    if has_sym {
        proportional.push("sym".to_owned());
    }
    proportional.extend(cjk.iter().cloned());
    proportional.extend(defaults_prop.iter().cloned());
    fonts
        .families
        .insert(FontFamily::Proportional, proportional);

    let mut monospace = Vec::new();
    if has_code {
        monospace.push("code".to_owned());
    }
    monospace.extend(cjk.iter().cloned());
    monospace.extend(defaults_mono.iter().cloned());
    fonts.families.insert(FontFamily::Monospace, monospace);

    let mut display = Vec::new();
    if has_display {
        display.push("display".to_owned());
    }
    if has_ui {
        display.push("ui".to_owned());
    }
    if has_sym {
        display.push("sym".to_owned());
    }
    display.extend(cjk.iter().cloned());
    display.extend(defaults_prop);
    fonts
        .families
        .insert(FontFamily::Name(DISPLAY_FAMILY.into()), display);

    ctx.set_fonts(fonts);
}

fn setup_style(ctx: &Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = SURFACE;
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_BRIGHT);
    visuals.extreme_bg_color = CODE_BG;
    visuals.faint_bg_color = SURFACE;
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = with_alpha(ACCENT, 0.28);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.hyperlink_color = ACCENT;

    let w = &mut visuals.widgets;
    w.noninteractive.bg_fill = SURFACE;
    w.noninteractive.weak_bg_fill = SURFACE;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT2);
    w.inactive.bg_fill = SURFACE2;
    w.inactive.weak_bg_fill = SURFACE2;
    w.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    w.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.hovered.bg_fill = SURFACE3;
    w.hovered.weak_bg_fill = SURFACE3;
    w.hovered.bg_stroke = Stroke::new(1.0_f32, with_alpha(ACCENT, 0.45));
    w.hovered.fg_stroke = Stroke::new(1.0_f32, ACCENT_HOVER);
    w.active.bg_fill = Color32::from_rgb(28, 42, 56);
    w.active.weak_bg_fill = Color32::from_rgb(28, 42, 56);
    w.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    w.active.fg_stroke = Stroke::new(1.0_f32, ACCENT_HOVER);
    w.open.bg_fill = SURFACE2;
    w.open.weak_bg_fill = SURFACE2;
    w.open.bg_stroke = Stroke::new(1.0_f32, BORDER_BRIGHT);
    w.open.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.noninteractive.rounding = Rounding::same(10.0);
    w.inactive.rounding = Rounding::same(10.0);
    w.hovered.rounding = Rounding::same(10.0);
    w.active.rounding = Rounding::same(10.0);
    w.open.rounding = Rounding::same(10.0);
    visuals.window_rounding = Rounding::same(14.0);
    visuals.menu_rounding = Rounding::same(12.0);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.animation_time = 0.16;
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.scroll.bar_width = 6.0;
    style.spacing.scroll.bar_inner_margin = 3.0;
    style.spacing.scroll.bar_outer_margin = 2.0;
    ctx.set_style(style);
}

// ---------- Helpers ----------
pub fn with_alpha(c: Color32, alpha: f32) -> Color32 {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| -> u8 {
        (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8
    };
    Color32::from_rgba_unmultiplied(
        lerp(a.r(), b.r()),
        lerp(a.g(), b.g()),
        lerp(a.b(), b.b()),
        lerp(a.a(), b.a()),
    )
}

pub fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

pub fn truncate_chars(s: &str, max_chars: usize) -> String {
    let clean: String = s
        .replace(['\r', '\n'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if clean.chars().count() <= max_chars {
        clean
    } else {
        let mut out: String = clean.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

pub fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn human_time(ts: i64) -> String {
    let d = (now_unix() - ts).max(0);
    if d < 60 {
        "только что".to_owned()
    } else if d < 3600 {
        format!("{} мин назад", d / 60)
    } else if d < 86_400 {
        format!("{} ч назад", d / 3600)
    } else {
        format!("{} дн назад", d / 86_400)
    }
}
