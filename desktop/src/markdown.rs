use eframe::egui::{
    self, text::LayoutJob, Color32, FontId, Label, Margin, RichText, ScrollArea, TextFormat, Ui,
};

use crate::theme::*;
use crate::widgets::copy_text_button;

const KEYWORDS: &[&str] = &[
    "fn", "let", "mut", "pub", "struct", "enum", "impl", "trait", "for", "while", "loop", "if",
    "else", "match", "return", "use", "mod", "async", "await", "move", "const", "static", "true",
    "false", "None", "Some", "Ok", "Err", "def", "class", "import", "from", "elif", "in", "with",
    "as", "try", "except", "lambda", "True", "False", "None", "function", "var", "new", "this",
    "export", "default", "interface", "type", "package", "func", "go", "defer", "select", "chan",
    "void", "int", "float", "double", "char", "bool", "string", "auto", "namespace", "template",
    "typename", "using", "public", "private", "protected", "switch", "case", "break", "continue",
    "null", "nil", "undefined", "val", "object", "when", "is", "and", "or", "not", "pass", "raise",
    "yield", "global", "nonlocal", "print", "self", "Self", "crate", "super", "where", "dyn",
    "ref", "unsafe", "extern", "sizeof", "echo", "fi", "then", "do", "done", "end", "elif",
];

const COMMENT_TOKENS: &[&str] = &["//", "--", "#"];

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn is_ident_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn plain_format(font: FontId, color: Color32) -> TextFormat {
    TextFormat {
        font_id: font,
        color,
        ..Default::default()
    }
}

fn highlight_line(line: &str, lang: &str, size: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    let font = code_font(size);
    let lang_lower = lang.to_lowercase();
    let comments: &[&str] = match lang_lower.as_str() {
        "python" | "py" | "bash" | "sh" | "shell" | "yaml" | "yml" | "toml" | "ruby" | "rb" => {
            &["#"]
        }
        "sql" | "lua" | "haskell" | "elm" => &["--"],
        "html" | "xml" | "css" => &["<!--", "/*"],
        _ => COMMENT_TOKENS,
    };

    if line.trim().is_empty() {
        job.append(" ", 0.0, plain_format(font, CODE_TEXT));
        return job;
    }

    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut plain_start = 0usize;

    let flush_plain = |job: &mut LayoutJob, from: usize, to: usize| {
        if to > from {
            job.append(&line[from..to], 0.0, plain_format(font.clone(), CODE_TEXT));
        }
    };

    while i < len {
        let rest = &line[i..];

        // Comments (only when at line start or preceded by whitespace / punctuation).
        for token in comments {
            if rest.starts_with(token) {
                // Avoid treating '#' in colors like #fff as a comment in non-shell languages.
                let prev_ok = i == 0
                    || bytes[i - 1].is_ascii_whitespace()
                    || matches!(bytes[i - 1], b';' | b'(' | b'{' | b',' | b')');
                if prev_ok && (lang_lower.is_empty() || *token != "#" || lang_lower != "css") {
                    flush_plain(&mut job, plain_start, i);
                    job.append(
                        rest,
                        0.0,
                        plain_format(font.clone(), CODE_COMMENT),
                    );
                    return job;
                }
            }
        }

        let b = bytes[i];
        if b == b'"' || b == b'\'' || b == b'`' {
            let quote = b;
            let mut j = i + 1;
            while j < len {
                if bytes[j] == b'\\' {
                    j += 2;
                    continue;
                }
                if bytes[j] == quote {
                    j += 1;
                    break;
                }
                j += 1;
            }
            let j = j.min(len);
            flush_plain(&mut job, plain_start, i);
            job.append(&line[i..j], 0.0, plain_format(font.clone(), CODE_STRING));
            i = j;
            plain_start = i;
            continue;
        }

        if b.is_ascii_digit() && (i == 0 || !is_ident_char(bytes[i - 1])) {
            let mut j = i;
            while j < len
                && (bytes[j].is_ascii_alphanumeric() || matches!(bytes[j], b'.' | b'_' | b'x'))
            {
                j += 1;
            }
            // Keep trailing dots that are sentence punctuation out of numbers.
            while j > i && bytes[j - 1] == b'.' {
                j -= 1;
            }
            flush_plain(&mut job, plain_start, i);
            job.append(&line[i..j], 0.0, plain_format(font.clone(), CODE_NUMBER));
            i = j;
            plain_start = i;
            continue;
        }

        if is_ident_start(b) {
            let mut j = i + 1;
            while j < len && is_ident_char(bytes[j]) {
                j += 1;
            }
            let ident = &line[i..j];
            if KEYWORDS.contains(&ident) {
                flush_plain(&mut job, plain_start, i);
                job.append(ident, 0.0, plain_format(font.clone(), CODE_KEYWORD));
                plain_start = j;
            }
            i = j;
            continue;
        }

        if b < 0x80 {
            i += 1;
        } else {
            let ch_len = line[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
            i += ch_len;
        }
    }

    flush_plain(&mut job, plain_start, len);
    job
}

fn append_inline(job: &mut LayoutJob, text: &str, size: f32, base_color: Color32) {
    let regular = FontId::proportional(size);
    let bold = display_font(size);
    let code = code_font(size - 0.5);
    let plain = plain_format(regular, base_color);
    let bold_fmt = plain_format(bold, TEXT);
    let code_fmt = TextFormat {
        font_id: code,
        color: ACCENT_SOFT,
        background: Color32::from_rgb(18, 30, 42),
        ..Default::default()
    };

    let mut i = 0usize;
    while i < text.len() {
        let rest = &text[i..];
        if let Some(after) = rest.strip_prefix("**") {
            if let Some(end) = after.find("**") {
                if end > 0 {
                    job.append(&after[..end], 0.0, bold_fmt.clone());
                    i += 2 + end + 2;
                    continue;
                }
            }
            job.append("**", 0.0, plain.clone());
            i += 2;
            continue;
        }
        if let Some(after) = rest.strip_prefix('`') {
            if let Some(end) = after.find('`') {
                if end > 0 {
                    job.append(&after[..end], 0.0, code_fmt.clone());
                    i += 1 + end + 1;
                    continue;
                }
            }
            job.append("`", 0.0, plain.clone());
            i += 1;
            continue;
        }

        let mut cut = rest.len();
        for pat in ["**", "`"] {
            if let Some(p) = rest.find(pat) {
                if p > 0 && p < cut {
                    cut = p;
                }
            }
        }
        job.append(&rest[..cut], 0.0, plain.clone());
        i += cut;
    }
}

fn inline_job(text: &str, size: f32, base_color: Color32, max_w: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = max_w.max(80.0);
    append_inline(&mut job, text, size, base_color);
    job
}

fn heading(trimmed: &str) -> Option<(usize, &str)> {
    let hashes = trimmed.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&hashes) {
        let rest = trimmed[hashes..].trim_start();
        if !rest.is_empty() {
            return Some((hashes, rest));
        }
    }
    None
}

fn is_hr(trimmed: &str) -> bool {
    let t = trimmed.trim();
    t == "---" || t == "***" || t == "___"
}

fn bullet_rest(trimmed: &str) -> Option<&str> {
    for prefix in ["- ", "* ", "• ", "+ "] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            return Some(rest.trim_start());
        }
    }
    None
}

fn numbered_rest(trimmed: &str) -> Option<(usize, &str)> {
    let digits: String = trimmed.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    let rest = trimmed[digits.len()..].trim_start();
    let rest = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") "))?;
    digits.parse::<usize>().ok().map(|n| (n, rest.trim_start()))
}

fn is_structural(trimmed: &str) -> bool {
    trimmed.is_empty()
        || trimmed.starts_with("```")
        || heading(trimmed).is_some()
        || is_hr(trimmed)
        || bullet_rest(trimmed).is_some()
        || numbered_rest(trimmed).is_some()
        || trimmed.starts_with('>')
}

fn render_code_block(
    ui: &mut Ui,
    max_w: f32,
    msg_id: u64,
    block_idx: usize,
    lang: &str,
    code: &str,
    now: f64,
) {
    let key = format!("code:{msg_id}:{block_idx}");
    let lang_label = if lang.trim().is_empty() {
        "КОД".to_owned()
    } else {
        lang.trim().to_uppercase()
    };

    egui::Frame::none()
        .fill(CODE_BG)
        .stroke(egui::Stroke::new(1.0_f32, CODE_BORDER))
        .rounding(egui::Rounding::same(12.0))
        .show(ui, |ui| {
            ui.set_width(max_w.max(120.0));
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);

            egui::Frame::none()
                .fill(CODE_HEADER)
                .inner_margin(Margin::symmetric(12.0, 3.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(lang_label)
                                .font(code_font(10.0))
                                .color(TEXT3),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            copy_text_button(ui, &key, code, "Копировать", now);
                        });
                    });
                });

            egui::Frame::none()
                .inner_margin(Margin {
                    left: 12.0,
                    right: 12.0,
                    top: 9.0,
                    bottom: 11.0,
                })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ScrollArea::horizontal()
                        .id_salt(format!("codescroll:{}:{}", msg_id, block_idx))
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            for line in code.split('\n') {
                                let job = highlight_line(line, lang, 12.5);
                                ui.add(Label::new(job));
                            }
                        });
                });
        });
}

pub fn render_markdown(ui: &mut Ui, text: &str, max_w: f32, msg_id: u64, now: f64) {
    let max_w = max_w.max(120.0);
    let lines: Vec<&str> = text.split('\n').collect();
    let mut i = 0usize;
    let mut block_idx = 0usize;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        if trimmed.starts_with("```") {
            let lang = trimmed[3..].trim().to_owned();
            let mut code_lines: Vec<&str> = Vec::new();
            i += 1;
            while i < lines.len() && !lines[i].trim().starts_with("```") {
                code_lines.push(lines[i]);
                i += 1;
            }
            if i < lines.len() {
                i += 1;
            }
            let code = code_lines.join("\n");
            render_code_block(ui, max_w, msg_id, block_idx, &lang, &code, now);
            block_idx += 1;
            ui.add_space(8.0);
            continue;
        }

        if trimmed.is_empty() {
            ui.add_space(6.0);
            i += 1;
            continue;
        }

        if let Some((level, rest)) = heading(trimmed) {
            let size = match level {
                1 => 20.0,
                2 => 17.5,
                _ => 15.5,
            };
            let mut job = LayoutJob::default();
            job.wrap.max_width = max_w;
            job.append(
                rest,
                0.0,
                TextFormat {
                    font_id: display_font(size),
                    color: TEXT,
                    ..Default::default()
                },
            );
            ui.add_space(4.0);
            ui.add(Label::new(job));
            ui.add_space(2.0);
            i += 1;
            continue;
        }

        if is_hr(trimmed) {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(max_w, 10.0), egui::Sense::hover());
            ui.painter().hline(
                rect.x_range(),
                rect.center().y,
                egui::Stroke::new(1.0_f32, BORDER),
            );
            ui.add_space(4.0);
            i += 1;
            continue;
        }

        if let Some(rest) = bullet_rest(trimmed) {
            let mut job = LayoutJob::default();
            job.wrap.max_width = max_w;
            job.append(
                "•  ",
                0.0,
                plain_format(FontId::proportional(14.0), ACCENT),
            );
            append_inline(&mut job, rest, 14.0, TEXT);
            ui.add(Label::new(job));
            ui.add_space(3.0);
            i += 1;
            continue;
        }

        if let Some((num, rest)) = numbered_rest(trimmed) {
            let mut job = LayoutJob::default();
            job.wrap.max_width = max_w;
            job.append(
                &format!("{num}.  "),
                0.0,
                plain_format(FontId::proportional(14.0), ACCENT),
            );
            append_inline(&mut job, rest, 14.0, TEXT);
            ui.add(Label::new(job));
            ui.add_space(3.0);
            i += 1;
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix('>') {
            let mut job = LayoutJob::default();
            job.wrap.max_width = max_w;
            job.append(
                "│  ",
                0.0,
                plain_format(FontId::proportional(14.0), ACCENT_DIM),
            );
            append_inline(&mut job, rest.trim_start(), 14.0, TEXT2);
            ui.add(Label::new(job));
            ui.add_space(4.0);
            i += 1;
            continue;
        }

        // Paragraph: gather continuation lines until a blank line or structural block.
        let mut para = String::new();
        while i < lines.len() {
            let l = lines[i];
            let tr = l.trim();
            if is_structural(tr) {
                break;
            }
            if !para.is_empty() {
                para.push('\n');
            }
            para.push_str(l.trim_end());
            i += 1;
        }
        if para.trim().is_empty() {
            i += 1;
            continue;
        }
        let job = inline_job(&para, 14.0, TEXT, max_w);
        ui.add(Label::new(job));
        ui.add_space(4.0);
    }
}
