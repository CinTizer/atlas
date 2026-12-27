//! Неинтерактивный dev-режим: фоновые скриншоты и сценарии без мыши/фокуса.
//!
//! Управляется переменными окружения (в обычном запуске не активен):
//! - `ATLAS_SHOT` — список скриншотов `путь.bmp@мс;путь2.bmp@мс` (мс от старта).
//! - `ATLAS_DEV_ACTIONS` — список действий `команда@мс;команда2@мс`.
//! После сохранения последнего скриншота приложение закрывается.
//!
//! Скриншоты снимаются внутри приложения (`ViewportCommand::Screenshot`),
//! поэтому не требуют topmost-окна, фокуса и не мешают другим приложениям.

use std::time::Instant;

use eframe::egui::{ColorImage, Context, Event, UserData, ViewportCommand};

struct ShotSpec {
    path: String,
    at_ms: u64,
    requested: bool,
    saved: bool,
}

pub struct Dev {
    start: Instant,
    actions: Vec<(u64, String)>,
    next_action: usize,
    shots: Vec<ShotSpec>,
}

fn parse_timed(spec: &str, default_ms: u64) -> (u64, String) {
    let spec = spec.trim();
    if let Some((head, tail)) = spec.rsplit_once('@') {
        if let Ok(ms) = tail.trim().parse::<u64>() {
            return (ms, head.trim().to_owned());
        }
    }
    (default_ms, spec.to_owned())
}

impl Dev {
    pub fn from_env() -> Option<Self> {
        let shots_env = std::env::var("ATLAS_SHOT").ok()?;
        let mut shots: Vec<ShotSpec> = shots_env
            .split(';')
            .filter(|s| !s.trim().is_empty())
            .map(|s| {
                let (at_ms, path) = parse_timed(s, 1500);
                ShotSpec {
                    path,
                    at_ms,
                    requested: false,
                    saved: false,
                }
            })
            .collect();
        if shots.is_empty() {
            return None;
        }
        shots.sort_by_key(|s| s.at_ms);

        let mut actions: Vec<(u64, String)> = std::env::var("ATLAS_DEV_ACTIONS")
            .unwrap_or_default()
            .split(';')
            .filter(|s| !s.trim().is_empty())
            .map(|s| parse_timed(s, 0))
            .collect();
        actions.sort_by_key(|a| a.0);

        Some(Self {
            start: Instant::now(),
            actions,
            next_action: 0,
            shots,
        })
    }

    pub fn elapsed_ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    /// Возвращает команды, время которых пришло.
    pub fn due_actions(&mut self) -> Vec<String> {
        let now = self.elapsed_ms();
        let mut out = Vec::new();
        while self.next_action < self.actions.len() && self.actions[self.next_action].0 <= now {
            out.push(self.actions[self.next_action].1.clone());
            self.next_action += 1;
        }
        out
    }

    /// Запрашивает следующий скриншот, если его время пришло (по одному за раз).
    fn request_next(&mut self, ctx: &Context) {
        let now = self.elapsed_ms();
        if let Some(s) = self.shots.iter_mut().find(|s| !s.requested) {
            if now >= s.at_ms {
                s.requested = true;
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(UserData::default()));
                ctx.request_repaint();
            }
        }
    }

    /// Обрабатывает события скриншотов. Возвращает true, когда все снимки готовы.
    pub fn tick(&mut self, ctx: &Context) -> bool {
        self.request_next(ctx);

        let mut images: Vec<std::sync::Arc<ColorImage>> = Vec::new();
        ctx.input(|i| {
            for ev in &i.events {
                if let Event::Screenshot { image, .. } = ev {
                    images.push(image.clone());
                }
            }
        });

        for img in images {
            if let Some(s) = self.shots.iter_mut().find(|s| s.requested && !s.saved) {
                match save_bmp(&s.path, &img) {
                    Ok(()) => eprintln!("[dev] shot saved: {}", s.path),
                    Err(e) => eprintln!("[dev] shot failed {}: {e}", s.path),
                }
                s.saved = true;
                ctx.request_repaint();
            }
        }
        self.request_next(ctx);
        self.shots.iter().all(|s| s.saved)
    }
}

/// Сохраняет изображение в несжатый BMP (24 бита) — достаточно для просмотра и конвертации в PNG.
fn save_bmp(path: &str, img: &ColorImage) -> std::io::Result<()> {
    let (w, h) = (img.size[0], img.size[1]);
    let row_bytes = w * 3;
    let pad = (4 - row_bytes % 4) % 4;
    let data_size = (row_bytes + pad) * h;
    let file_size = 54 + data_size;

    let mut out = Vec::with_capacity(file_size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(file_size as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(h as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(data_size as u32).to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    for y in (0..h).rev() {
        for x in 0..w {
            let p = img.pixels[y * w + x];
            out.push(p.b());
            out.push(p.g());
            out.push(p.r());
        }
        for _ in 0..pad {
            out.push(0);
        }
    }
    std::fs::write(path, out)
}

/// Запускает dev-режим, если заданы переменные окружения.
pub fn init() -> Option<Dev> {
    Dev::from_env()
}
