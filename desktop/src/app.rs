use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use base64::Engine as _;
use eframe::egui::{
    self, vec2, Align, Context, FontId, Frame, Id, Key, Layout, Margin, RichText, Rounding, Sense, Stroke,
    TextEdit,
};

use crate::agent;
use crate::backend::{self, BackendEvent, Config};
use crate::dev;
use crate::icons::{paint_icon, Icon};
use crate::mail::{self, MailEvent, MailState};
use crate::model::{self, ChatMessage, Role, Session, ToolRecord, ToolStatus};
use crate::theme::*;
use crate::views;
use crate::widgets;

pub struct Attachment {
    pub name: String,
    pub data_url: String,
    pub size_kb: f64,
}

/// Вызов инструмента, ожидающий подтверждения пользователя.
#[derive(Clone)]
pub struct ConfirmState {
    pub session_id: u64,
    pub message_id: u64,
    pub tool_index: usize,
}

#[derive(Clone)]
pub struct Pending {
    pub session_id: u64,
    pub start: f64,
    /// Текст, который отправил пользователь (нужен для возврата в поле ввода при ошибке).
    pub user_text: String,
    /// Накопленный ответ ассистента из SSE-токенов (изначально пустой).
    pub answer: String,
    pub model: Option<String>,
}

enum SideAction {
    New,
    Select(usize),
    Delete(usize),
}

enum HudAction {
    Export,
    Clear,
    PickBase,
    ShowPairCode,
    DeletePair(String),
}

pub struct AtlasApp {
    config: Config,
    config_warning: Option<String>,
    sessions: Vec<Session>,
    active: usize,
    next_id: u64,
    input: String,
    attachment: Option<Attachment>,
    pending: Option<Pending>,
    tx: Sender<BackendEvent>,
    rx: Receiver<BackendEvent>,
    online: Option<bool>,
    sidebar_open: bool,
    hud_open: bool,
    focus_input: bool,
    toast: Option<(String, f64)>,
    /// Режим агента: модель может вызывать инструменты доступа к системе.
    agent_enabled: bool,
    /// Рабочая папка агента для относительных путей в инструментах.
    agent_base: PathBuf,
    /// Сколько раундов «инструмент → ответ модели» уже выполнено в текущем ходе.
    agent_step: u32,
    /// Инструмент, ожидающий подтверждения пользователя.
    confirm: Option<ConfirmState>,
    /// Флаг отмены текущего стрима (выставляется кнопкой «Стоп»).
    cancel: Option<Arc<AtomicBool>>,
    /// Неинтерактивный dev-режим (скриншоты/сценарии через переменные окружения).
    dev: Option<dev::Dev>,
    /// Код для сопряжения (компьютер -> телефон): (код, время окончания).
    pair_code: Option<(String, f64)>,
    /// Текст ввода кода (для телефона, который подключается к этому компьютеру).
    pair_input: String,
    /// Список найденных пар (из GET /pairings).
    pairings: Vec<backend::PairingInfo>,
    /// Время последней проверки общего буфера обмена.
    last_clipboard_check: f64,
    /// Время последней проверки списка пар.
    last_pairings_check: f64,
    /// Последнее известное значение общего буфера обмена.
    clipboard_cache: String,
    /// Время последней проверки удалённых команд.
    last_remote_check: f64,
    show_mail: bool,
    mail: MailState,
    mail_tx: Sender<MailEvent>,
    mail_rx: Receiver<MailEvent>,
}

impl AtlasApp {
    pub fn new() -> Self {
        let (config, config_warning) = backend::load_config();
        let (tx, rx) = mpsc::channel();
        let (mail_tx, mail_rx) = mpsc::channel();

        {
            let cfg = config.clone();
            let tx = tx.clone();
            thread::spawn(move || backend::health_loop(cfg, tx));
        }

        let mut sessions: Vec<Session> = Vec::new();
        let mut active = 0usize;
        let mut next_id = 1u64;
        let mut upgrade_history = false;
        let mut saved_agent: Option<bool> = None;
        let mut saved_base: Option<String> = None;

        if let Some(mut persisted) = model::load_history() {
            saved_agent = persisted.agent_enabled;
            saved_base = persisted.agent_base.clone();
            // В старых версиях клиента текст пользователя попадал в начало
            // ответа ассистента — один раз чистим такую историю.
            if persisted.v < model::HISTORY_VERSION {
                model::strip_echoed_user_text(&mut persisted.sessions);
                upgrade_history = true;
            }
            let saved_active = persisted.active_id;
            let saved_next = persisted.next_id;
            sessions = persisted.sessions;
            for s in &mut sessions {
                if s.title.trim().is_empty() {
                    s.title = "Новый диалог".to_owned();
                }
                if s.id >= next_id {
                    next_id = s.id + 1;
                }
                for m in &mut s.messages {
                    m.created_at = -1000.0;
                    if m.id >= next_id {
                        next_id = m.id + 1;
                    }
                }
            }
            sessions.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
            sessions.truncate(30);
            if let Some(aid) = saved_active {
                if let Some(pos) = sessions.iter().position(|s| s.id == aid) {
                    active = pos;
                }
            }
            next_id = next_id.max(saved_next).max(1);
        }

        if sessions.is_empty() {
            sessions.push(model::new_session(next_id));
            next_id += 1;
        }
        if active >= sessions.len() {
            active = 0;
        }

        let app = Self {
            config,
            config_warning,
            sessions,
            active,
            next_id,
            input: String::new(),
            attachment: None,
            pending: None,
            tx,
            rx,
            online: None,
            sidebar_open: true,
            hud_open: true,
            focus_input: true,
            toast: None,
            agent_enabled: saved_agent.unwrap_or(true),
            agent_base: saved_base
                .map(PathBuf::from)
                .filter(|p| p.is_dir())
                .unwrap_or_else(agent::home_dir),
            agent_step: 0,
            confirm: None,
            cancel: None,
            dev: dev::init(),
            pair_code: None,
            pair_input: String::new(),
            pairings: Vec::new(),
            last_clipboard_check: 0.0,
            last_pairings_check: 0.0,
            clipboard_cache: String::new(),
            last_remote_check: 0.0,
            show_mail: false,
            mail: {
                let mut m = MailState::default();
                m.account = mail::MailAccount::load();
                m
            },
            mail_tx,
            mail_rx,
        };
        if upgrade_history {
            app.save();
        }
        app
    }

    fn save(&self) {
        let active_id = self.sessions.get(self.active).map(|s| s.id);
        let base = self.agent_base.to_string_lossy();
        model::save_history(
            &self.sessions,
            active_id,
            self.next_id,
            self.agent_enabled,
            Some(&base),
        );
    }

    fn pick_agent_base(&mut self, now: f64) {
        if self.is_busy() {
            self.set_toast("Дождитесь окончания ответа", now);
            return;
        }
        let Some(dir) = rfd::FileDialog::new()
            .set_directory(&self.agent_base)
            .pick_folder()
        else {
            return;
        };
        self.agent_base = dir;
        self.agent_step = 0;
        self.save();
        let short = short_home_path(&self.agent_base);
        self.set_toast(format!("Рабочая папка: {short}"), now);
    }

    fn fetch_pairings(&mut self, now: f64) {
        self.last_pairings_check = now;
        backend::list_pairings_async(self.config.clone(), self.tx.clone());
    }

    fn show_pair_code(&mut self, _now: f64) {
        backend::pairing_start_async(self.config.clone(), "Компьютер".to_owned(), self.tx.clone());
    }

    fn submit_pair_code(&mut self, now: f64) {
        let code = self.pair_input.trim().to_owned();
        if code.is_empty() {
            return;
        }
        let cfg = self.config.clone();
        let tx = self.tx.clone();
        self.pair_input.clear();
        self.set_toast("Подключаем...", now);
        std::thread::spawn(move || match backend::pairing_complete(&cfg, &code) {
            Ok(_) => {
                let _ = tx.send(backend::BackendEvent::PairOk("Пара создана".to_owned()));
                backend::list_pairings_async(cfg, tx);
            }
            Err(e) => {
                let _ = tx.send(backend::BackendEvent::Error(format!("Ошибка подключения: {e}")));
            }
        });
    }

    fn remove_pairing(&mut self, id: &str, now: f64) {
        let cfg = self.config.clone();
        let tx = self.tx.clone();
        let id = id.to_owned();
        self.set_toast("Отключаем...", now);
        std::thread::spawn(move || match backend::pairing_delete(&cfg, &id) {
            Ok(()) => {
                let _ = tx.send(backend::BackendEvent::PairOk("Пара удалена".to_owned()));
                backend::list_pairings_async(cfg, tx);
            }
            Err(e) => {
                let _ = tx.send(backend::BackendEvent::Error(format!("Не удалось удалить пару: {e}")));
            }
        });
    }

    fn poll_clipboard(&mut self, now: f64) {
        if now - self.last_clipboard_check < 5.0 {
            return;
        }
        self.last_clipboard_check = now;
        backend::get_clipboard_async(self.config.clone(), self.tx.clone());
    }

    fn poll_remote_commands(&mut self, now: f64) {
        if now - self.last_remote_check < 4.0 {
            return;
        }
        self.last_remote_check = now;
        let cfg = self.config.clone();
        let base = self.agent_base.clone();
        std::thread::spawn(move || {
            let Ok(cmds) = backend::remote_pending(&cfg) else { return; };
            for cmd in cmds {
                let args: serde_json::Value = serde_json::from_str(&cmd.args).unwrap_or(serde_json::json!({}));
                let (status, result) = if agent::needs_confirmation(&cmd.tool) {
                    (crate::model::ToolStatus::Denied, "Удалённая команда требует подтверждения на устройстве и была отклонена.".to_owned())
                } else {
                    agent::execute(&cmd.tool, &args, &base)
                };
                let status_str = match status { crate::model::ToolStatus::Ok => "ok", _ => "error" };
                let _ = backend::remote_post_result(&cfg, &cmd.id, status_str, &result);
            }
        });
    }

    fn set_toast(&mut self, text: impl Into<String>, now: f64) {
        self.toast = Some((text.into(), now));
    }

    fn is_busy(&self) -> bool {
        self.pending.is_some() || self.confirm.is_some()
    }

    fn session_busy(&self, sid: u64) -> bool {
        self.pending
            .as_ref()
            .map(|p| p.session_id == sid)
            .unwrap_or(false)
            || self
                .confirm
                .as_ref()
                .map(|c| c.session_id == sid)
                .unwrap_or(false)
    }

    // ---------- events ----------
    fn poll_events(&mut self, ctx: &Context, now: f64) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                BackendEvent::Health(ok) => {
                    self.online = Some(ok);
                }
                BackendEvent::Meta {
                    conversation_id,
                    model,
                } => {
                    let Some(p) = self.pending.as_mut() else {
                        continue;
                    };
                    let sid = p.session_id;
                    if let Some(m) = model {
                        p.model = Some(m.clone());
                        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == sid) {
                            s.model = Some(m);
                        }
                    }
                    if let Some(cid) = conversation_id {
                        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == sid) {
                            s.conversation_id = Some(cid);
                        }
                    }
                }
                BackendEvent::Token(piece) => {
                    if let Some(p) = &mut self.pending {
                        p.answer.push_str(&piece);
                    }
                }
                BackendEvent::Done {
                    conversation_id,
                    elapsed_ms,
                } => {
                    self.cancel = None;
                    let Some(p) = self.pending.take() else {
                        continue;
                    };
                    let sid = p.session_id;
                    let raw = p.answer.trim().to_owned();

                    // В режиме агента ищем в ответе вызовы инструментов.
                    let (clean_text, calls) = if self.agent_enabled {
                        agent::parse_tool_calls(&raw)
                    } else {
                        (raw.clone(), Vec::new())
                    };
                    let run_tools = !calls.is_empty() && self.agent_step < agent::MAX_STEPS;
                    let tools: Vec<ToolRecord> = if run_tools {
                        calls
                            .iter()
                            .map(|c| ToolRecord {
                                name: c.name.clone(),
                                args: c.args.to_string(),
                                summary: agent::summarize(&c.name, &c.args),
                                status: ToolStatus::Pending,
                                output: String::new(),
                            })
                            .collect()
                    } else {
                        Vec::new()
                    };

                    let text = if run_tools {
                        clean_text.trim().to_owned()
                    } else if clean_text.trim().is_empty() {
                        "…".to_owned()
                    } else {
                        clean_text.trim().to_owned()
                    };

                    let mid = self.next_id;
                    self.next_id += 1;
                    if let Some(s) = self.sessions.iter_mut().find(|s| s.id == sid) {
                        if let Some(cid) = conversation_id {
                            s.conversation_id = Some(cid);
                        }
                        if let Some(m) = &p.model {
                            s.model = Some(m.clone());
                        }
                        let used_model = p.model.clone().or_else(|| s.model.clone());
                        s.messages.push(ChatMessage {
                            id: mid,
                            role: Role::Assistant,
                            text,
                            created_at: now,
                            model: used_model,
                            elapsed_ms,
                            ts: now_unix(),
                            tools,
                        });
                        s.updated_at = now_unix();
                    }
                    self.save();
                    self.advance_tools(sid, mid, now);
                }
                BackendEvent::Error(message) => {
                    self.cancel = None;
                    let Some(p) = self.pending.take() else {
                        continue;
                    };
                    let sid = p.session_id;
                    let lower = message.to_lowercase();
                    let filtered = backend::is_content_filter(&message);
                    let text = if filtered {
                        "Запрос заблокирован фильтром безопасности модели. Переформулируйте сообщение — текст уже возвращён в поле ввода.".to_owned()
                    } else if lower.contains("invalid or missing api token") {
                        "Сервер требует API-токен. Проверьте файл atlas_config.json (рядом с AtlasClient или в ~/.config/atlas).".to_owned()
                    } else if lower.contains("conversation not found") {
                        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == sid) {
                            s.conversation_id = None;
                        }
                        "Диалог на сервере не найден. Следующее сообщение начнёт новый диалог.".to_owned()
                    } else if lower.contains("upstream request failed") {
                        "Нейросеть не смогла ответить. Попробуйте ещё раз чуть позже.".to_owned()
                    } else {
                        let trimmed = message.trim();
                        let cut: String = trimmed.chars().take(700).collect();
                        format!("Не удалось получить ответ:\n{cut}")
                    };

                    let active_is_here = self
                        .sessions
                        .get(self.active)
                        .map(|s| s.id == sid)
                        .unwrap_or(false);

                    let mid = self.next_id;
                    self.next_id += 1;
                    if let Some(s) = self.sessions.iter_mut().find(|s| s.id == sid) {
                        s.messages.push(ChatMessage {
                            id: mid,
                            role: Role::Error,
                            text,
                            created_at: now,
                            model: None,
                            elapsed_ms: None,
                            ts: now_unix(),
                            tools: Vec::new(),
                        });
                        s.updated_at = now_unix();
                    }
                    if filtered && active_is_here && self.input.trim().is_empty() {
                        self.input = p.user_text.clone();
                        self.focus_input = true;
                    }
                    self.save();
                }
                BackendEvent::Cancelled => {
                    // Поток остановлен пользователем: сохраняем то, что успело прийти.
                    self.cancel = None;
                    let Some(p) = self.pending.take() else {
                        continue;
                    };
                    let sid = p.session_id;
                    let raw = p.answer.trim().to_owned();
                    let (clean, _) = if self.agent_enabled {
                        agent::parse_tool_calls(&raw)
                    } else {
                        (raw.clone(), Vec::new())
                    };
                    let clean = clean.trim().to_owned();
                    if !clean.is_empty() {
                        let mid = self.next_id;
                        self.next_id += 1;
                        let elapsed = ((now - p.start).max(0.0) * 1000.0) as u64;
                        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == sid) {
                            let used_model = p.model.clone().or_else(|| s.model.clone());
                            s.messages.push(ChatMessage {
                                id: mid,
                                role: Role::Assistant,
                                text: clean,
                                created_at: now,
                                model: used_model,
                                elapsed_ms: Some(elapsed),
                                ts: now_unix(),
                                tools: Vec::new(),
                            });
                            s.updated_at = now_unix();
                        }
                        self.save();
                    }
                    self.set_toast("Генерация остановлена", now);
                }
                BackendEvent::Clipboard(text) => {
                    if text != self.clipboard_cache {
                        self.clipboard_cache = text.clone();
                        if !text.trim().is_empty() {
                            // копируем в локальный буфер обмена
                            ctx.copy_text(text);
                            self.set_toast("Буфер обмена синхронизирован", now);
                        }
                    }
                }
                BackendEvent::Pairings(list) => {
                    self.pairings = list;
                }
                BackendEvent::PairCode { code, expires_in } => {
                    self.pair_code = Some((code, now + expires_in as f64));
                    self.set_toast("Код для телефона готов", now);
                }
                BackendEvent::PairOk(msg) => {
                    self.set_toast(msg, now);
                }
            }
        }
    }

    fn stop_current(&mut self, now: f64) {
        if let Some(c) = &self.cancel {
            if !c.swap(true, Ordering::Relaxed) {
                self.set_toast("Останавливаю генерацию…", now);
            }
        }
    }

    // ---------- dev-сценарии (не активны без переменных окружения) ----------
    fn run_dev_action(&mut self, cmd: &str, ctx: &Context, now: f64) {
        let cmd = cmd.trim();
        if cmd == "new_chat" {
            self.new_chat();
        } else if let Some(text) = cmd.strip_prefix("send:") {
            self.input = text.trim().to_owned();
            self.send_current(ctx);
        } else if cmd == "stop" {
            self.stop_current(now);
        } else if cmd == "agent_on" {
            self.agent_enabled = true;
        } else if cmd == "agent_off" {
            self.agent_enabled = false;
        } else if cmd == "approve" || cmd == "deny" {
            if let Some(c) = self.confirm.clone() {
                let act = if cmd == "approve" {
                    views::ToolUiAction::Approve(c.message_id, c.tool_index)
                } else {
                    views::ToolUiAction::Deny(c.message_id, c.tool_index)
                };
                self.handle_tool_action(c.session_id, act, now);
            }
        } else if cmd == "demo_confirm" {
            self.dev_demo_confirm(now);
        } else if cmd == "demo_tools" {
            self.dev_demo_tools(now);
        } else if cmd == "demo_pending" {
            self.dev_demo_pending(now);
        }
    }

    fn dev_active_session(&mut self) -> usize {
        if self.sessions.is_empty() {
            let id = self.next_id;
            self.next_id += 1;
            self.sessions.push(model::new_session(id));
        }
        let active = self.active.min(self.sessions.len() - 1);
        self.active = active;
        active
    }

    fn dev_demo_confirm(&mut self, now: f64) {
        let active = self.dev_active_session();
        let sid = self.sessions[active].id;
        let mid = self.next_id;
        self.next_id += 1;
        let tools = vec![
            ToolRecord {
                name: "list_dir".to_owned(),
                args: "{\"path\":\"Desktop\"}".to_owned(),
                summary: "C:\\Users\\Александр\\Desktop".to_owned(),
                status: ToolStatus::Ok,
                output: "Atlas.lnk\nREADME.md\nДокументы\nОтчёты\nСкриншоты".to_owned(),
            },
            ToolRecord {
                name: "run_command".to_owned(),
                args: "{\"command\":\"Get-PSDrive -PSProvider FileSystem | Select-Object Name, @{n='FreeGB';e={[math]::Round($_.Free/1GB,1)}}\"}".to_owned(),
                summary: "Get-PSDrive -PSProvider FileSystem | Select-Object Name, @{n='FreeGB';e={[math]::Round($_.Free/1GB,1)}}".to_owned(),
                status: ToolStatus::Pending,
                output: String::new(),
            },
        ];
        let s = &mut self.sessions[active];
        s.title = "Свободное место на дисках".to_owned();
        s.model = Some("qwen2.5:3b".to_owned());
        s.messages.push(ChatMessage {
            id: mid,
            role: Role::Assistant,
            text: "Посмотрел рабочий стол. Теперь проверю, сколько свободно места на дисках — для этого нужно выполнить команду PowerShell.".to_owned(),
            created_at: now - 2.0,
            model: Some("qwen2.5:3b".to_owned()),
            elapsed_ms: Some(1840),
            ts: now_unix() - 5,
            tools,
        });
        s.updated_at = now_unix();
        self.confirm = Some(ConfirmState {
            session_id: sid,
            message_id: mid,
            tool_index: 1,
        });
    }

    fn dev_demo_tools(&mut self, now: f64) {
        let active = self.dev_active_session();
        let mid = self.next_id;
        self.next_id += 1;
        let output = "Name        FreeGB\n----        ------\nC           142.3\nD           388.7\n\nPS C:\\Users\\Александр> Get-ChildItem -Force | Select-Object -First 5\n\nMode   LastWriteTime         Length Name\n----   -------------         ------ ----\nd----  12.12.2026 10:14              Desktop\nd----  12.12.2026 10:14              Documents\nd----  12.12.2026 10:14              Downloads\n-a---- 05.12.2026 21:03           1024 .gitconfig\n-a---- 01.12.2026 08:40            220 notes.txt\n\nКоманда завершена успешно за 0.42 с.".to_owned();
        let tools = vec![
            ToolRecord {
                name: "list_dir".to_owned(),
                args: "{\"path\":\"Desktop\"}".to_owned(),
                summary: "C:\\Users\\Александр\\Desktop".to_owned(),
                status: ToolStatus::Ok,
                output: "Atlas.lnk\nREADME.md\nДокументы\nОтчёты\nСкриншоты".to_owned(),
            },
            ToolRecord {
                name: "run_command".to_owned(),
                args: "{\"command\":\"Get-PSDrive -PSProvider FileSystem\"}".to_owned(),
                summary: "Get-PSDrive -PSProvider FileSystem | Select-Object Name, Free".to_owned(),
                status: ToolStatus::Ok,
                output,
            },
        ];
        let s = &mut self.sessions[active];
        s.title = "Свободное место на дисках".to_owned();
        s.model = Some("qwen2.5:3b".to_owned());
        s.messages.push(ChatMessage {
            id: mid,
            role: Role::Assistant,
            text: "Проверил систему. На диске **C:** свободно около **142 ГБ**, на **D:** — **389 ГБ**. Всё в порядке, места достаточно.".to_owned(),
            created_at: now - 2.0,
            model: Some("qwen2.5:3b".to_owned()),
            elapsed_ms: Some(2310),
            ts: now_unix() - 5,
            tools,
        });
        s.updated_at = now_unix();
    }

    fn dev_demo_pending(&mut self, now: f64) {
        let active = self.dev_active_session();
        let sid = self.sessions[active].id;
        let s = &mut self.sessions[active];
        s.title = "Свободное место на дисках".to_owned();
        s.model = Some("qwen2.5:3b".to_owned());
        self.confirm = None;
        self.cancel = None;
        self.agent_step = 1;
        self.pending = Some(Pending {
            session_id: sid,
            start: now - 2.6,
            user_text: String::new(),
            answer: "На диске **C:** свободно 142 ГБ, на **D:** — 389 ГБ. Сейчас посмотрю, какие файлы занимают больше всего места в папке Downloads".to_owned(),
            model: Some("qwen2.5:3b".to_owned()),
        });
    }

    // ---------- actions ----------
    fn send_current(&mut self, ctx: &Context) {
        if self.is_busy() || self.sessions.is_empty() {
            return;
        }
        let text = self.input.trim().to_owned();
        let attachment = self.attachment.take();
        if text.is_empty() && attachment.is_none() {
            return;
        }

        let images: Vec<String> = attachment
            .as_ref()
            .map(|a| vec![a.data_url.clone()])
            .unwrap_or_default();

        let display = match (&attachment, text.is_empty()) {
            (Some(a), true) => format!("[Фото] {}", a.name),
            (Some(a), false) => format!("{text}\n[Фото] {}", a.name),
            (None, _) => text.clone(),
        };

        let now = ctx.input(|i| i.time);
        let active = self.active.min(self.sessions.len() - 1);
        self.active = active;
        let session_id = self.sessions[active].id;

        let uid = self.next_id;
        self.next_id += 1;
        self.sessions[active].messages.push(ChatMessage {
            id: uid,
            role: Role::User,
            text: display,
            created_at: now,
            model: None,
            elapsed_ms: None,
            ts: now_unix(),
            tools: Vec::new(),
        });

        if self.sessions[active].title == "Новый диалог"
            || self.sessions[active].title.trim().is_empty()
        {
            let title_src = if !text.trim().is_empty() {
                text.clone()
            } else {
                attachment
                    .as_ref()
                    .map(|a| format!("Фото: {}", a.name))
                    .unwrap_or_else(|| "Новый диалог".to_owned())
            };
            self.sessions[active].title = truncate_chars(&title_src, 32);
        }
        self.sessions[active].updated_at = now_unix();

        self.input.clear();
        self.focus_input = true;
        self.agent_step = 0;
        self.confirm = None;
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel = Some(cancel.clone());
        self.pending = Some(Pending {
            session_id,
            start: now,
            user_text: text.clone(),
            answer: String::new(),
            model: None,
        });
        self.save();

        let cfg = self.config.clone();
        let conv = self.sessions[active].conversation_id.clone();
        let tx = self.tx.clone();
        let system = agent::system_prompt(self.agent_enabled, &self.agent_base);
        thread::spawn(move || {
            backend::stream_chat(cfg, text, images, conv, Some(system), cancel, tx)
        });
    }

    /// Обрабатывает очередь инструментов сообщения: безопасные выполняет сразу,
    /// для опасных запрашивает подтверждение, затем отправляет результат модели.
    fn advance_tools(&mut self, session_id: u64, message_id: u64, now: f64) {
        let base = self.agent_base.clone();
        loop {
            let Some(sess) = self.sessions.iter().find(|s| s.id == session_id) else {
                return;
            };
            let Some(msg) = sess.messages.iter().find(|m| m.id == message_id) else {
                return;
            };
            let Some(ti) = msg.tools.iter().position(|t| t.status == ToolStatus::Pending) else {
                self.continue_after_tools(session_id, message_id, now);
                return;
            };
            let tool = msg.tools[ti].clone();

            if agent::needs_confirmation(&tool.name) {
                self.confirm = Some(ConfirmState {
                    session_id,
                    message_id,
                    tool_index: ti,
                });
                return;
            }

            let args: serde_json::Value =
                serde_json::from_str(&tool.args).unwrap_or(serde_json::Value::Null);
            let (status, output) = agent::execute(&tool.name, &args, &base);
            if let Some(s) = self.sessions.iter_mut().find(|s| s.id == session_id) {
                if let Some(m) = s.messages.iter_mut().find(|m| m.id == message_id) {
                    if let Some(t) = m.tools.get_mut(ti) {
                        t.status = status;
                        t.output = output;
                    }
                }
                s.updated_at = now_unix();
            }
            self.save();
        }
    }

    fn continue_after_tools(&mut self, session_id: u64, message_id: u64, now: f64) {
        if self.agent_step >= agent::MAX_STEPS {
            return;
        }
        let Some(sess) = self.sessions.iter().find(|s| s.id == session_id) else {
            return;
        };
        let Some(msg) = sess.messages.iter().find(|m| m.id == message_id) else {
            return;
        };
        if msg.tools.is_empty() {
            return;
        }
        let feedback = msg
            .tools
            .iter()
            .map(|t| {
                let st = if t.status == ToolStatus::Pending {
                    ToolStatus::Denied
                } else {
                    t.status
                };
                agent::feedback_message(&t.name, &t.summary, st, &t.output)
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        let conv = sess.conversation_id.clone();
        let model = sess.model.clone();

        self.agent_step += 1;
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel = Some(cancel.clone());
        self.pending = Some(Pending {
            session_id,
            start: now,
            user_text: String::new(),
            answer: String::new(),
            model,
        });
        self.save();

        let cfg = self.config.clone();
        let tx = self.tx.clone();
        let system = agent::system_prompt(true, &self.agent_base);
        thread::spawn(move || {
            backend::stream_chat(cfg, feedback, Vec::new(), conv, Some(system), cancel, tx)
        });
    }

    fn handle_tool_action(
        &mut self,
        session_id: u64,
        action: views::ToolUiAction,
        now: f64,
    ) {
        let (approve, message_id, ti) = match action {
            views::ToolUiAction::Approve(m, i) => (true, m, i),
            views::ToolUiAction::Deny(m, i) => (false, m, i),
        };
        if self
            .confirm
            .as_ref()
            .map(|c| {
                c.session_id == session_id
                    && c.message_id == message_id
                    && c.tool_index == ti
            })
            != Some(true)
        {
            return;
        }
        self.confirm = None;

        let base = self.agent_base.clone();
        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == session_id) {
            if let Some(m) = s.messages.iter_mut().find(|m| m.id == message_id) {
                if approve {
                    if let Some(t) = m.tools.get_mut(ti) {
                        if t.status == ToolStatus::Pending {
                            let args: serde_json::Value =
                                serde_json::from_str(&t.args).unwrap_or(serde_json::Value::Null);
                            let (status, output) = agent::execute(&t.name, &args, &base);
                            t.status = status;
                            t.output = output;
                        }
                    }
                } else {
                    // Отклоняем выбранный инструмент и все оставшиеся в очереди.
                    for t in m.tools.iter_mut() {
                        if t.status == ToolStatus::Pending {
                            t.status = ToolStatus::Denied;
                            t.output = "Отклонено пользователем.".to_owned();
                        }
                    }
                }
            }
            s.updated_at = now_unix();
        }
        self.save();
        self.advance_tools(session_id, message_id, now);
    }

    fn new_chat(&mut self) {
        if self.confirm.is_some() {
            return;
        }
        if let Some(s) = self.sessions.get(self.active) {
            if s.messages.is_empty() && s.conversation_id.is_none() && self.pending.is_none() {
                self.input.clear();
                self.attachment = None;
                self.focus_input = true;
                return;
            }
        }
        let id = self.next_id;
        self.next_id += 1;
        self.sessions.insert(0, model::new_session(id));
        self.sessions.truncate(30);
        self.active = 0;
        self.input.clear();
        self.attachment = None;
        self.focus_input = true;
        self.save();
    }

    fn select_session(&mut self, idx: usize) {
        if idx < self.sessions.len() && idx != self.active {
            self.active = idx;
            self.input.clear();
            self.attachment = None;
            self.focus_input = true;
            self.save();
        }
    }

    fn delete_session(&mut self, idx: usize) {
        if idx >= self.sessions.len() {
            return;
        }
        if self.session_busy(self.sessions[idx].id) {
            return;
        }
        self.sessions.remove(idx);
        if self.sessions.is_empty() {
            let id = self.next_id;
            self.next_id += 1;
            self.sessions.push(model::new_session(id));
            self.active = 0;
        } else {
            if idx < self.active {
                self.active -= 1;
            }
            if self.active >= self.sessions.len() {
                self.active = self.sessions.len() - 1;
            }
        }
        self.input.clear();
        self.attachment = None;
        self.focus_input = true;
        self.save();
    }

    fn clear_current(&mut self, now: f64) {
        let active = self.active.min(self.sessions.len().saturating_sub(1));
        let sid = self.sessions[active].id;
        if self.session_busy(sid) {
            self.set_toast("Дождитесь окончания ответа", now);
            return;
        }
        let s = &mut self.sessions[active];
        s.messages.clear();
        s.conversation_id = None;
        s.model = None;
        s.title = "Новый диалог".to_owned();
        s.updated_at = now_unix();
        self.focus_input = true;
        self.set_toast("Диалог очищен", now);
        self.save();
    }

    fn export_current(&mut self, now: f64) {
        let Some(s) = self.sessions.get(self.active) else {
            return;
        };
        if s.messages.is_empty() {
            self.set_toast("Диалог пуст — нечего экспортировать", now);
            return;
        }
        let mut md = format!("# Atlas — {}\n\n", s.title);
        for m in &s.messages {
            let who = match m.role {
                Role::User => "Вы",
                Role::Assistant => "Atlas",
                Role::Error => "Ошибка",
            };
            md.push_str(&format!("## {who}\n\n{}\n\n", m.text));
        }
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Markdown", &["md"])
            .set_file_name("atlas-chat.md")
            .save_file()
        else {
            return;
        };
        match fs::write(&path, md) {
            Ok(_) => self.set_toast(format!("Сохранено: {}", path.display()), now),
            Err(e) => self.set_toast(format!("Не удалось сохранить: {e}"), now),
        }
    }

    // ---------- panels ----------
    fn pulse_ui(&self, ctx: &Context, now: f64) {
        egui::TopBottomPanel::top("pulse")
            .frame(Frame::none().fill(BG_DEEP))
            .exact_height(3.0)
            .show(ctx, |ui| {
                widgets::paint_pulse_line(
                    ui.painter(),
                    ui.max_rect(),
                    now,
                    self.pending.is_some(),
                );
            });
    }

    fn sidebar_ui(&mut self, ctx: &Context, now: f64) {
        let mut action: Option<SideAction> = None;
        let thinking_sid = self.pending.as_ref().map(|p| p.session_id);
        let has_pending = self.pending.is_some();
        let online = self.online;
        let config = &self.config;
        let warning = self.config_warning.as_deref();
        let active = self.active;

        egui::SidePanel::left("sidebar")
            .resizable(false)
            .default_width(264.0)
            .width_range(252.0..=278.0)
            .frame(
                Frame::none()
                    .fill(SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(Margin {
                        left: 14.0,
                        right: 14.0,
                        top: 14.0,
                        bottom: 12.0,
                    }),
            )
            .show_animated(ctx, self.sidebar_open, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                    widgets::paint_orb(ui.painter(), r.center(), 14.5, now, has_pending);
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        ui.add_space(1.0);
                        ui.label(RichText::new("ATLAS").font(display_font(21.0)).color(TEXT));
                        ui.label(
                            RichText::new("AI AGENT")
                                .font(code_font(9.5))
                                .color(TEXT3),
                        );
                    });
                });
                ui.add_space(16.0);

                if views::new_chat_button(ui, now) {
                    action = Some(SideAction::New);
                }
                ui.add_space(8.0);
                if views::secondary_button(ui, "mail_open_btn", Icon::Mail, "Почта", true) {
                    self.show_mail = !self.show_mail;
                }
                ui.add_space(16.0);

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("ДИАЛОГИ")
                            .font(code_font(10.0))
                            .color(TEXT3),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{}", self.sessions.len()))
                                .font(code_font(10.0))
                                .color(TEXT3),
                        );
                    });
                });
                ui.add_space(6.0);

                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    views::sidebar_footer(ui, online, config, now, warning);
                    ui.add_space(8.0);
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        let h = ui.available_height().max(60.0);
                        egui::ScrollArea::vertical()
                            .id_salt("sessions_list")
                            .max_height(h)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                for (idx, sess) in self.sessions.iter().enumerate() {
                                    let (clicked, deleted) = views::session_row(
                                        ui,
                                        now,
                                        sess,
                                        idx == active,
                                        thinking_sid == Some(sess.id),
                                    );
                                    if deleted {
                                        action = Some(SideAction::Delete(idx));
                                    } else if clicked {
                                        action = Some(SideAction::Select(idx));
                                    }
                                    ui.add_space(4.0);
                                }
                            });
                    });
                });
            });

        match action {
            Some(SideAction::New) => self.new_chat(),
            Some(SideAction::Select(i)) => self.select_session(i),
            Some(SideAction::Delete(i)) => self.delete_session(i),
            None => {}
        }
    }

    fn hud_ui(&mut self, ctx: &Context, now: f64) {
        let mut action: Option<HudAction> = None;
        let online = self.online;
        let has_token = !self.config.token.is_empty();
        let host = self
            .config
            .server_url
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .to_owned();
        let thinking = self.is_busy();
        let mut agent_enabled = self.agent_enabled;
        let busy = self.is_busy();
        let active = self.active.min(self.sessions.len().saturating_sub(1));
        let sess = self.sessions.get(active);
        let model = sess
            .and_then(|s| s.model.clone())
            .or_else(|| self.pending.as_ref().and_then(|p| p.model.clone()));
        let msg_count = sess.map(|s| s.messages.len()).unwrap_or(0);
        let char_count: usize = sess
            .map(|s| {
                s.messages
                    .iter()
                    .filter(|m| m.role == Role::Assistant)
                    .map(|m| m.text.chars().count())
                    .sum()
            })
            .unwrap_or(0);
        let last_elapsed = sess.and_then(|s| {
            s.messages
                .iter()
                .rev()
                .find_map(|m| m.elapsed_ms)
        });
        let conv_short = sess
            .and_then(|s| s.conversation_id.as_ref())
            .map(|c| c.chars().take(8).collect::<String>())
            .unwrap_or_else(|| "—".to_owned());
        let can_clear = msg_count > 0;
        let base_short = short_home_path(&self.agent_base);
        let agent_step = self.agent_step;
        // Последние вызовы инструментов в активном диалоге (свежие сверху).
        let recent_tools: Vec<(String, ToolStatus)> = sess
            .map(|s| {
                let mut out: Vec<(String, ToolStatus)> = Vec::new();
                'outer: for m in s.messages.iter().rev() {
                    for t in m.tools.iter().rev() {
                        out.push((t.name.clone(), t.status));
                        if out.len() >= 3 {
                            break 'outer;
                        }
                    }
                }
                out
            })
            .unwrap_or_default();

        egui::SidePanel::right("hud")
            .resizable(false)
            .default_width(264.0)
            .width_range(252.0..=280.0)
            .frame(
                Frame::none()
                    .fill(SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(Margin {
                        left: 16.0,
                        right: 16.0,
                        top: 14.0,
                        bottom: 14.0,
                    }),
            )
            .show_animated(ctx, self.hud_open, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("hud_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("СИСТЕМА")
                                    .font(code_font(10.5))
                                    .color(TEXT3),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new("LIVE")
                                        .font(code_font(9.5))
                                        .color(with_alpha(ACCENT, 0.75)),
                                );
                            });
                        });
                        ui.add_space(8.0);

                        views::hud_card(ui, Icon::Zap, "СОЕДИНЕНИЕ", |ui| {
                            views::connection_block(ui, online, &host, has_token, now);
                            ui.add_space(6.0);
                            // Пара: код для телефона / список пар
                            if let Some((code, expires)) = &self.pair_code {
                                ui.label(
                                    RichText::new(format!("Код для телефона: {code}"))
                                        .font(code_font(14.0))
                                        .color(ACCENT),
                                );
                                let remain = (expires - now).max(0.0);
                                ui.label(
                                    RichText::new(format!("до {} с", remain as i64))
                                        .font(code_font(9.5))
                                        .color(TEXT3),
                                );
                            } else if views::secondary_button(
                                ui,
                                "pair_show",
                                Icon::Terminal,
                                "Показать код для телефона",
                                true,
                            ) {
                                action = Some(HudAction::ShowPairCode);
                            }
                            for p in &self.pairings {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("Пара: {}", p.with_name))
                                            .font(code_font(10.5))
                                            .color(TEXT2),
                                    );
                                    if views::secondary_button(
                                        ui,
                                        &format!("pair_del_{}", p.id),
                                        Icon::Trash,
                                        "Отключить",
                                        true,
                                    ) {
                                        action = Some(HudAction::DeletePair(p.id.clone()));
                                    }
                                });
                            }
                        });

                        views::hud_card(ui, Icon::Terminal, "АГЕНТ", |ui| {
                            ui.horizontal(|ui| {
                                let (st, col) = if agent_enabled {
                                    ("АКТИВЕН", ACCENT)
                                } else {
                                    ("ВЫКЛЮЧЕН", TEXT3)
                                };
                                ui.label(
                                    RichText::new(st)
                                        .font(display_font(15.0))
                                        .color(col),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if agent_step > 0 {
                                        ui.label(
                                            RichText::new(format!("раунд {agent_step}"))
                                                .font(code_font(8.5))
                                                .color(ACCENT_SOFT),
                                        );
                                    }
                                });
                            });
                            ui.add_space(5.0);
                            if views::hud_kv_button(
                                ui,
                                "Рабочая папка",
                                &truncate_chars(&base_short, 17),
                                ACCENT_SOFT,
                            ) {
                                action = Some(HudAction::PickBase);
                            }
                            ui.add_space(7.0);
                            ui.label(
                                RichText::new("ПОСЛЕДНИЕ ВЫЗОВЫ")
                                    .font(code_font(8.0))
                                    .color(TEXT3),
                            );
                            ui.add_space(3.0);
                            if recent_tools.is_empty() {
                                ui.label(
                                    RichText::new("Пока не было — попросите агента о действии")
                                        .size(11.0)
                                        .color(TEXT3),
                                );
                            } else {
                                for (name, st) in &recent_tools {
                                    views::recent_tool_row(ui, name, *st);
                                }
                            }
                            ui.add_space(8.0);
                            let (line, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 1.0),
                                Sense::hover(),
                            );
                            widgets::paint_hline_gradient(
                                ui.painter(),
                                line,
                                with_alpha(BORDER, 0.9),
                                with_alpha(BORDER, 0.1),
                            );
                            ui.add_space(6.0);
                            views::toggle_row(
                                ui,
                                "Доступ к системе",
                                &mut agent_enabled,
                                !busy,
                            );
                        });
                        if agent_enabled != self.agent_enabled {
                            self.agent_enabled = agent_enabled;
                            self.save();
                            self.set_toast(
                                if agent_enabled {
                                    "Режим агента включён"
                                } else {
                                    "Режим агента выключен"
                                },
                                now,
                            );
                        }

                        views::hud_card(ui, Icon::Sparkles, "МОДЕЛЬ", |ui| {
                            match &model {
                                Some(m) => {
                                    ui.label(
                                        RichText::new(truncate_chars(m, 26))
                                            .font(display_font(17.0))
                                            .color(ACCENT_SOFT),
                                    );
                                    ui.label(
                                        RichText::new("Ollama · потоковый вывод")
                                            .size(11.0)
                                            .color(TEXT3),
                                    );
                                }
                                None => {
                                    ui.label(
                                        RichText::new("—")
                                            .font(display_font(17.0))
                                            .color(TEXT3),
                                    );
                                    ui.label(
                                        RichText::new("появится после первого ответа")
                                            .size(11.0)
                                            .color(TEXT3),
                                    );
                                }
                            }
                            ui.add_space(8.0);
                            let (rect, _) =
                                ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
                            widgets::paint_waveform(ui.painter(), rect, now, thinking);
                        });

                        views::hud_card(ui, Icon::Clock, "СЕССИЯ", |ui| {
                            let tile_w = ((ui.available_width() - 8.0) * 0.5).max(60.0);
                            let elapsed = last_elapsed
                                .map(views::fmt_elapsed)
                                .unwrap_or_else(|| "—".to_owned());
                            ui.horizontal(|ui| {
                                views::stat_tile(
                                    ui,
                                    tile_w,
                                    "СООБЩЕНИЙ",
                                    &msg_count.to_string(),
                                    TEXT,
                                );
                                ui.add_space(8.0);
                                views::stat_tile(ui, tile_w, "ОТКЛИК", &elapsed, ACCENT_SOFT);
                            });
                            ui.add_space(8.0);
                            views::hud_kv(ui, "Символов", &char_count.to_string(), TEXT);
                            views::hud_kv(ui, "ID диалога", &conv_short, ACCENT_SOFT);
                        });

                        views::hud_card(ui, Icon::Shield, "ВОЗМОЖНОСТИ", |ui| {
                            views::feature_row(ui, "Команды и файлы", true);
                            views::feature_row(ui, "Потоковый вывод", true);
                            views::feature_row(ui, "Markdown и код", true);
                            views::feature_row(ui, "Изображения", true);
                            views::feature_row(ui, "История диалогов", true);
                        });

                        if views::secondary_button(
                            ui,
                            "export_btn",
                            Icon::Download,
                            "Экспорт в Markdown",
                            true,
                        ) {
                            action = Some(HudAction::Export);
                        }
                        ui.add_space(6.0);
                        if views::secondary_button(
                            ui,
                            "clear_btn",
                            Icon::Trash,
                            "Очистить диалог",
                            can_clear,
                        ) {
                            action = Some(HudAction::Clear);
                        }
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new("Enter — отправить\nShift+Enter — новая строка")
                                .font(code_font(9.5))
                                .color(TEXT3),
                        );
                    });
            });

        match action {
            Some(HudAction::Export) => self.export_current(now),
            Some(HudAction::Clear) => self.clear_current(now),
            Some(HudAction::PickBase) => self.pick_agent_base(now),
            Some(HudAction::ShowPairCode) => self.show_pair_code(now),
            Some(HudAction::DeletePair(id)) => self.remove_pairing(&id, now),
            None => {}
        }
    }

    fn header_ui(&mut self, ctx: &Context, now: f64) {
        let active = self.active.min(self.sessions.len().saturating_sub(1));
        let title = self.sessions[active].title.clone();
        let conv = self.sessions[active].conversation_id.clone();
        let model = self.sessions[active].model.clone();
        let active_id = self.sessions[active].id;
        let awaiting = self.confirm.is_some();
        let thinking = self.pending.is_some();
        let thinking_here = self
            .pending
            .as_ref()
            .map(|p| p.session_id == active_id)
            .unwrap_or(false);
        let token_missing = self.config.token.is_empty();
        let online = self.online;
        let mut toggle_sidebar = false;
        let mut toggle_hud = false;

        egui::TopBottomPanel::top("header")
            .exact_height(64.0)
            .frame(
                Frame::none()
                    .fill(HEADER)
                    .inner_margin(Margin {
                        left: 14.0,
                        right: 14.0,
                        top: 8.0,
                        bottom: 8.0,
                    }),
            )
            .show(ctx, |ui| {
                ui.painter().hline(
                    ui.max_rect().x_range(),
                    ui.max_rect().bottom() + 7.5,
                    Stroke::new(1.0_f32, BORDER),
                );
                ui.horizontal_centered(|ui| {
                    if widgets::icon_button(
                        ui,
                        "toggle_sidebar",
                        Icon::Sidebar,
                        34.0,
                        self.sidebar_open,
                        "Боковая панель (Ctrl+B)",
                    )
                    .clicked()
                    {
                        toggle_sidebar = true;
                    }
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.add_space(1.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(truncate_chars(&title, 38))
                                    .font(display_font(16.5))
                                    .color(TEXT),
                            );
                            if let Some(m) = &model {
                                views::model_badge(ui, m);
                            }
                        });
                        let sub = if awaiting {
                            "Нужно подтверждение действия".to_owned()
                        } else if thinking_here {
                            "Atlas печатает…".to_owned()
                        } else if thinking {
                            "Ожидание ответа в другом диалоге…".to_owned()
                        } else if let Some(c) = &conv {
                            format!("Диалог · {}", c.chars().take(8).collect::<String>())
                        } else {
                            "Готов к работе — задайте вопрос".to_owned()
                        };
                        ui.label(
                            RichText::new(sub)
                                .size(11.5)
                                .color(if thinking { AMBER } else { TEXT3 }),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::icon_button(
                            ui,
                            "toggle_hud",
                            Icon::Sliders,
                            34.0,
                            self.hud_open,
                            "Панель системы",
                        )
                        .clicked()
                        {
                            toggle_hud = true;
                        }
                        ui.add_space(6.0);
                        let stop_requested = self
                            .cancel
                            .as_ref()
                            .map(|c| c.load(Ordering::Relaxed))
                            .unwrap_or(false);
                        let (ptxt, pcol, ppulse) = if awaiting {
                            ("Подтверждение", AMBER, true)
                        } else if thinking && stop_requested {
                            ("Остановка…", TEXT2, true)
                        } else if thinking {
                            ("Думает", AMBER, true)
                        } else if token_missing {
                            ("Нет токена", ERROR, false)
                        } else {
                            match online {
                                Some(true) => ("В сети", SUCCESS, false),
                                Some(false) => ("Оффлайн", ERROR, false),
                                None => ("Проверка…", TEXT2, true),
                            }
                        };
                        widgets::status_pill(ui, ptxt, pcol, ppulse, now);
                        ui.add_space(4.0);
                        views::agent_badge(ui, self.agent_enabled);
                    });
                });
            });

        if toggle_sidebar {
            self.sidebar_open = !self.sidebar_open;
        }
        if toggle_hud {
            self.hud_open = !self.hud_open;
        }
    }

    fn composer_ui(&mut self, ctx: &Context, now: f64) {
        let thinking = self.is_busy();
        let has_attachment = self.attachment.is_some();
        let token_missing = self.config.token.is_empty();
        let stop_requested = self
            .cancel
            .as_ref()
            .map(|c| c.load(Ordering::Relaxed))
            .unwrap_or(false);
        let stoppable = self.pending.is_some() && !stop_requested;
        let toast = self
            .toast
            .clone()
            .filter(|(_, t)| now - *t < 2.8);
        let mut send_clicked = false;
        let mut stop_clicked = false;
        let mut attach_clicked = false;
        let mut mic_clicked = false;
        let mut remove_att = false;
        let mut agent_toggled = false;
        let mut got_focus = false;

        egui::TopBottomPanel::bottom("composer")
            .resizable(false)
            .frame(
                Frame::none()
                    .fill(BG)
                    .inner_margin(Margin {
                        left: 0.0,
                        right: 0.0,
                        top: 4.0,
                        bottom: 14.0,
                    }),
            )
            .show(ctx, |ui| {
                let avail = ui.available_width();
                let dock_w = (avail - 56.0).clamp(340.0, 880.0);
                let pad = ((avail - dock_w) * 0.5).max(12.0);

                ui.horizontal(|ui| {
                    ui.add_space(pad);
                    ui.vertical(|ui| {
                        ui.set_width(dock_w);

                        if let Some((msg, t)) = &toast {
                            let alpha = ((2.8 - (now - *t)) / 0.5).clamp(0.0, 1.0) as f32;
                            let galley = ui.painter().layout_no_wrap(
                                msg.clone(),
                                FontId::proportional(12.0),
                                lerp_color(TEXT3, TEXT, alpha),
                            );
                            let w = (galley.size().x + 28.0).min(dock_w);
                            ui.horizontal(|ui| {
                                ui.add_space(((dock_w - w) * 0.5).max(0.0));
                                let (rect, _) = ui.allocate_exact_size(vec2(w, 28.0), Sense::hover());
                                let p = ui.painter();
                                p.rect_filled(rect, Rounding::same(14.0), with_alpha(SURFACE3, alpha));
                                p.rect_stroke(
                                    rect,
                                    Rounding::same(14.0),
                                    Stroke::new(1.0_f32, with_alpha(BORDER_BRIGHT, alpha)),
                                );
                                p.text(
                                    rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    msg,
                                    FontId::proportional(12.0),
                                    lerp_color(TEXT3, TEXT, alpha),
                                );
                            });
                            ui.add_space(6.0);
                        }

                        let input_id = Id::new("atlas_input");
                        let has_focus = ui.memory(|m| m.has_focus(input_id));
                        let border = if has_focus {
                            with_alpha(ACCENT, 0.55)
                        } else {
                            BORDER_BRIGHT
                        };

                        Frame::none()
                            .fill(SURFACE)
                            .stroke(Stroke::new(1.0_f32, border))
                            .rounding(Rounding::same(18.0))
                            .inner_margin(Margin {
                                left: 14.0,
                                right: 12.0,
                                top: 10.0,
                                bottom: 10.0,
                            })
                            .show(ui, |ui| {
                                ui.set_width(dock_w - 26.0);

                                if token_missing {
                                    ui.label(
                                        RichText::new(
                                            "API-токен не задан — запросы могут быть отклонены сервером.",
                                        )
                                        .size(11.0)
                                        .color(AMBER),
                                    );
                                    ui.add_space(4.0);
                                }

                                if let Some(att) = &self.attachment {
                                    ui.horizontal(|ui| {
                                        Frame::none()
                                            .fill(SURFACE2)
                                            .stroke(Stroke::new(1.0_f32, BORDER_BRIGHT))
                                            .rounding(Rounding::same(10.0))
                                            .inner_margin(Margin::symmetric(8.0, 4.0))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    let (ir, _) = ui.allocate_exact_size(
                                                        vec2(16.0, 16.0),
                                                        Sense::hover(),
                                                    );
                                                    paint_icon(
                                                        ui.painter(),
                                                        ir.center(),
                                                        15.0,
                                                        Icon::Image,
                                                        ACCENT,
                                                        1.4,
                                                    );
                                                    ui.label(
                                                        RichText::new(truncate_chars(&att.name, 28))
                                                            .size(12.0)
                                                            .color(TEXT),
                                                    );
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "{:.0} КБ",
                                                            att.size_kb
                                                        ))
                                                        .font(code_font(10.0))
                                                        .color(TEXT3),
                                                    );
                                                });
                                            });
                                        if widgets::icon_button(
                                            ui,
                                            "remove_att",
                                            Icon::Close,
                                            24.0,
                                            false,
                                            "Убрать вложение",
                                        )
                                        .clicked()
                                        {
                                            remove_att = true;
                                        }
                                    });
                                    ui.add_space(4.0);
                                }

                                let resp = ui.add(
                                    TextEdit::multiline(&mut self.input)
                                        .id(input_id)
                                        .frame(false)
                                        .desired_rows(1)
                                        .desired_width(f32::INFINITY)
                                        .font(FontId::proportional(15.0))
                                        .text_color(TEXT)
                                        .margin(Margin::symmetric(4.0, 5.0))
                                        .hint_text(
                                            RichText::new("Спросите Atlas…")
                                                .size(15.0)
                                                .color(TEXT3),
                                        ),
                                );
                                if self.focus_input {
                                    resp.request_focus();
                                    got_focus = true;
                                }
                                let enter = ui.input(|i| {
                                    i.key_pressed(Key::Enter) && !i.modifiers.shift
                                });
                                if resp.has_focus() && enter && !thinking {
                                    send_clicked = true;
                                }

                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    if widgets::icon_button(
                                        ui,
                                        "attach_btn",
                                        Icon::Image,
                                        34.0,
                                        has_attachment,
                                        "Прикрепить изображение",
                                    )
                                    .clicked()
                                        && !thinking
                                    {
                                        attach_clicked = true;
                                    }
                                    if widgets::icon_button(
                                        ui,
                                        "mic_btn",
                                        Icon::Mic,
                                        34.0,
                                        false,
                                        "Голосовой ввод (скоро)",
                                    )
                                    .clicked()
                                    {
                                        mic_clicked = true;
                                    }
                                    ui.add_space(4.0);
                                    if views::agent_chip(ui, self.agent_enabled, thinking, now) {
                                        agent_toggled = true;
                                    }
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new("Enter — отправить · Shift+Enter — новая строка")
                                            .font(code_font(9.5))
                                            .color(TEXT3),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let can_send = !thinking
                                            && (!self.input.trim().is_empty() || has_attachment);
                                        match views::send_button(ui, can_send, thinking, stoppable, now) {
                                            views::SendAction::Send => send_clicked = true,
                                            views::SendAction::Stop => stop_clicked = true,
                                            views::SendAction::None => {}
                                        }
                                    });
                                });
                            });
                    });
                });
            });

        if got_focus {
            self.focus_input = false;
        }
        if remove_att {
            self.attachment = None;
        }
        if attach_clicked {
            if let Some(att) = pick_photo() {
                self.attachment = Some(att);
            }
        }
        if mic_clicked {
            self.set_toast("Голосовой ввод пока не подключён", now);
        }
        if agent_toggled {
            self.agent_enabled = !self.agent_enabled;
            self.agent_step = 0;
            self.save();
            self.set_toast(
                if self.agent_enabled {
                    "Режим агента включён"
                } else {
                    "Режим агента выключен"
                },
                now,
            );
        }
        if stop_clicked {
            self.stop_current(now);
        }
        if send_clicked && !thinking {
            self.send_current(ctx);
        }
    }

    fn chat_ui(&mut self, ctx: &Context, now: f64) {
        if self.sessions.is_empty() {
            return;
        }
        let active = self.active.min(self.sessions.len() - 1);
        let session_id = self.sessions[active].id;
        let thinking = self.is_busy();
        let agent_enabled = self.agent_enabled;
        let pending_here = self
            .pending
            .as_ref()
            .filter(|p| p.session_id == session_id)
            .cloned();
        let confirm_here = self
            .confirm
            .as_ref()
            .filter(|c| c.session_id == session_id)
            .map(|c| (c.message_id, c.tool_index));
        let messages = self.sessions[active].messages.clone();
        let mut prompt_to_send: Option<String> = None;
        let mut tool_action: Option<views::ToolUiAction> = None;

        egui::CentralPanel::default()
            .frame(Frame::none().fill(BG))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                widgets::paint_background(ui.painter(), rect, now, thinking);

                if self.sessions[active].messages.is_empty() && pending_here.is_none() {
                    if let Some(p) = views::hero_ui(ui, now, thinking, agent_enabled) {
                        prompt_to_send = Some(p);
                    }
                } else {
                    let avail = ui.available_width();
                    let max_w = 760.0_f32.min((avail - 48.0).max(280.0));
                    let pad = ((avail - max_w) * 0.5).max(16.0);
                    egui::ScrollArea::vertical()
                        .id_salt(("chat_scroll", session_id))
                        .auto_shrink([false, false])
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.add_space(pad);
                                ui.vertical(|ui| {
                                    ui.set_width(max_w);
                                    ui.add_space(18.0);
                                    for msg in &messages {
                                        if let Some(a) = views::render_message(
                                            ui, msg, now, max_w, confirm_here,
                                        ) {
                                            tool_action = Some(a);
                                        }
                                    }
                                    if let Some(p) = pending_here.as_ref() {
                                        views::render_pending(ui, p, now, max_w);
                                    }
                                    ui.add_space(26.0);
                                });
                            });
                        });
                }
            });

        if let Some(a) = tool_action {
            self.handle_tool_action(session_id, a, now);
        }
        if let Some(prompt) = prompt_to_send {
            self.input = prompt;
            self.send_current(ctx);
        }
    }
    fn poll_mail(&mut self, now: f64) {
        while let Ok(ev) = self.mail_rx.try_recv() {
            self.mail.loading = false;
            match ev {
                MailEvent::Inbox(msgs) => {
                    self.mail.status = format!("Писем: {}", msgs.len());
                    self.mail.inbox = msgs;
                }
                MailEvent::Sent => {
                    self.mail.status = "Письмо отправлено".to_owned();
                    self.mail.composing = false;
                    self.mail.compose_body.clear();
                    self.mail.compose_subject.clear();
                }
                MailEvent::Error(e) => {
                    self.mail.status = format!("Ошибка: {e}");
                }
            }
            self.set_toast(self.mail.status.clone(), now);
        }
    }

    fn mail_fetch(&mut self) {
        if self.mail.loading { return; }
        self.mail.loading = true;
        self.mail.status = "Загружаю почту...".to_owned();
        let acc = self.mail.account.clone();
        let tx = self.mail_tx.clone();
        std::thread::spawn(move || {
            match mail::fetch_inbox(&acc, 20) {
                Ok(msgs) => { let _ = tx.send(MailEvent::Inbox(msgs)); }
                Err(e) => { let _ = tx.send(MailEvent::Error(e)); }
            }
        });
    }

    fn mail_send(&mut self) {
        if self.mail.loading { return; }
        self.mail.loading = true;
        self.mail.status = "Отправляю...".to_owned();
        let acc = self.mail.account.clone();
        let to = self.mail.compose_to.clone();
        let subj = self.mail.compose_subject.clone();
        let body = self.mail.compose_body.clone();
        let tx = self.mail_tx.clone();
        std::thread::spawn(move || {
            match mail::send_mail(&acc, &to, &subj, &body) {
                Ok(()) => { let _ = tx.send(MailEvent::Sent); }
                Err(e) => { let _ = tx.send(MailEvent::Error(e)); }
            }
        });
    }

    fn mail_ui(&mut self, ctx: &Context, _now: f64) {
        if !self.show_mail { return; }
        let mut do_fetch = false;
        let mut do_send = false;
        let mut do_close = false;
        let mut toggle_settings = false;
        let mut toggle_compose = false;
        let mut selected: Option<usize> = self.mail.selected;

        egui::CentralPanel::default().frame(Frame::none().fill(BG).inner_margin(Margin::same(14.0))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("ПОЧТА").font(display_font(22.0)).color(TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Закрыть").clicked() { do_close = true; }
                    if ui.button("Настройки").clicked() { toggle_settings = true; }
                    if ui.button("Обновить").clicked() { do_fetch = true; }
                    if ui.button("Написать").clicked() { toggle_compose = true; }
                });
            });
            ui.add_space(6.0);
            ui.label(RichText::new(&self.mail.status).font(code_font(10.5)).color(TEXT3));
            ui.add_space(8.0);

            if self.mail.show_settings {
                egui::Frame::none().fill(SURFACE).stroke(Stroke::new(1.0, BORDER)).inner_margin(Margin::same(10.0)).rounding(Rounding::same(8.0)).show(ui, |ui| {
                    ui.label(RichText::new("Аккаунт (IMAP + SMTP)").font(code_font(11.0)).color(ACCENT));
                    ui.horizontal(|ui| { ui.label("Email:"); ui.text_edit_singleline(&mut self.mail.account.email); });
                    ui.horizontal(|ui| { ui.label("Пароль:"); ui.add(egui::TextEdit::singleline(&mut self.mail.account.password).password(true)); });
                    ui.horizontal(|ui| { ui.label("Имя:"); ui.text_edit_singleline(&mut self.mail.account.display_name); });
                    ui.horizontal(|ui| { ui.label("IMAP host:"); ui.text_edit_singleline(&mut self.mail.account.imap_host); });
                    ui.horizontal(|ui| { ui.label("IMAP port:"); let mut p = self.mail.account.imap_port.to_string(); if ui.text_edit_singleline(&mut p).changed() { self.mail.account.imap_port = p.parse().unwrap_or(993); } });
                    ui.horizontal(|ui| { ui.label("SMTP host:"); ui.text_edit_singleline(&mut self.mail.account.smtp_host); });
                    ui.horizontal(|ui| { ui.label("SMTP port:"); let mut p = self.mail.account.smtp_port.to_string(); if ui.text_edit_singleline(&mut p).changed() { self.mail.account.smtp_port = p.parse().unwrap_or(587); } });
                    ui.label(RichText::new("Для Gmail/Yandex используйте пароль приложения. IMAP:993, SMTP:587.").font(code_font(9.5)).color(TEXT3));
                });
                ui.add_space(8.0);
            }

            if self.mail.composing {
                egui::Frame::none().fill(SURFACE).stroke(Stroke::new(1.0, BORDER)).inner_margin(Margin::same(10.0)).rounding(Rounding::same(8.0)).show(ui, |ui| {
                    ui.label(RichText::new("Новое письмо").font(code_font(11.0)).color(ACCENT));
                    ui.horizontal(|ui| { ui.label("Кому:"); ui.text_edit_singleline(&mut self.mail.compose_to); });
                    ui.horizontal(|ui| { ui.label("Тема:"); ui.text_edit_singleline(&mut self.mail.compose_subject); });
                    ui.add(egui::TextEdit::multiline(&mut self.mail.compose_body).desired_rows(8).lock_focus(true).desired_width(f32::INFINITY));
                    if ui.button("Отправить (SMTP)").clicked() { do_send = true; }
                });
                ui.add_space(8.0);
            }

            ui.separator();
            egui::ScrollArea::vertical().id_salt("mail_inbox").max_height(220.0).show(ui, |ui| {
                for (i, m) in self.mail.inbox.iter().enumerate() {
                    let title = if m.subject.trim().is_empty() { "(без темы)".to_owned() } else { m.subject.clone() };
                    let label = format!("{}  —  {}", m.from, title);
                    let resp = ui.selectable_label(selected == Some(i), RichText::new(label).color(if m.seen { TEXT2 } else { TEXT }));
                    if resp.clicked() { selected = Some(i); }
                }
            });
            if let Some(i) = selected {
                if let Some(m) = self.mail.inbox.get(i) {
                    ui.separator();
                    ui.label(RichText::new(&m.subject).font(display_font(16.0)).color(TEXT));
                    ui.label(RichText::new(format!("От: {}  |  {}", m.from, m.date)).font(code_font(9.5)).color(TEXT3));
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical().id_salt("mail_body").max_height(260.0).show(ui, |ui| {
                        ui.label(RichText::new(&m.body).color(TEXT2));
                    });
                }
            }
        });

        self.mail.selected = selected;
        if toggle_settings { self.mail.show_settings = !self.mail.show_settings; self.mail.account.save(); }
        if toggle_compose { self.mail.composing = !self.mail.composing; }
        if do_close { self.mail.account.save(); self.show_mail = false; }
        if do_fetch { self.mail.account.save(); self.mail_fetch(); }
        if do_send { self.mail.account.save(); self.mail_send(); }
    }

}

impl eframe::App for AtlasApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        let now = ctx.input(|i| i.time);
        let dev_cmds = self
            .dev
            .as_mut()
            .map(|d| d.due_actions())
            .unwrap_or_default();
        for cmd in dev_cmds {
            self.run_dev_action(&cmd, ctx, now);
        }
        self.poll_events(ctx, now);
        self.poll_mail(now);

        // Обновляем список пар и следим за общим буфером обмена.
        if now - self.last_clipboard_check >= 5.0 {
            self.poll_clipboard(now);
        }
        if now - self.last_pairings_check >= 10.0 {
            self.fetch_pairings(now);
        }
        self.poll_remote_commands(now);

        let (ctrl_n, ctrl_b) = ctx.input(|i| {
            (
                i.modifiers.ctrl && i.key_pressed(Key::N),
                i.modifiers.ctrl && i.key_pressed(Key::B),
            )
        });
        if ctrl_n {
            self.new_chat();
        }
        if ctrl_b {
            self.sidebar_open = !self.sidebar_open;
        }

        self.pulse_ui(ctx, now);
        self.sidebar_ui(ctx, now);
        self.hud_ui(ctx, now);
        if self.show_mail {
            self.mail_ui(ctx, now);
        } else {
            self.header_ui(ctx, now);
            self.composer_ui(ctx, now);
            self.chat_ui(ctx, now);
        }

        if let Some(d) = self.dev.as_mut() {
            if d.tick(ctx) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }

        ctx.request_repaint_after(Duration::from_millis(16));
    }
}

/// Сокращает путь домашней папки пользователя до `~` (для HUD).
fn short_home_path(base: &std::path::Path) -> String {
    let home = agent::home_dir();
    let full = base.display().to_string();
    let home_s = home.display().to_string();
    if let Some(rest) = full.strip_prefix(&home_s) {
        let rest = rest.trim_start_matches(['\\', '/']);
        if rest.is_empty() {
            "~".to_owned()
        } else {
            format!("~\\{rest}")
        }
    } else {
        full
    }
}

fn pick_photo() -> Option<Attachment> {
    let file = rfd::FileDialog::new()
        .add_filter("Изображения", &["png", "jpg", "jpeg", "webp", "gif", "bmp"])
        .pick_file()?;
    let bytes = fs::read(&file).ok()?;
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "photo.png".to_owned());
    let ext = file
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let mime = match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        _ => "image/png",
    };
    let size_kb = bytes.len() as f64 / 1024.0;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Some(Attachment {
        name,
        data_url: format!("data:{mime};base64,{b64}"),
        size_kb,
    })
}
