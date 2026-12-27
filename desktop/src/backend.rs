use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use serde_json::Value;

pub const DEFAULT_SERVER: &str = "https://ctos-1.tail0b8358.ts.net";

#[derive(Clone, Debug)]
pub struct Config {
    pub server_url: String,
    pub token: String,
}

fn config_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("atlas_config.json"));
        }
    }
    candidates.push(PathBuf::from("atlas_config.json"));
    #[cfg(not(windows))]
    {
        // Linux: конфиг можно положить в ~/.config/atlas/ (стандартное место).
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
        if let Some(dir) = base {
            candidates.push(dir.join("atlas").join("atlas_config.json"));
        }
    }
    candidates
}

pub fn load_config() -> (Config, Option<String>) {
    let mut cfg = Config {
        server_url: DEFAULT_SERVER.to_owned(),
        token: String::new(),
    };

    for path in config_candidates() {
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let text = raw.trim_start_matches('\u{feff}');
        return match serde_json::from_str::<Value>(text) {
            Ok(v) => {
                if let Some(tok) = v.get("apiToken").and_then(|x| x.as_str()) {
                    cfg.token = tok.trim().to_owned();
                }
                if let Some(url) = v.get("serverUrl").and_then(|x| x.as_str()) {
                    let trimmed = url.trim().trim_end_matches('/');
                    if !trimmed.is_empty() {
                        cfg.server_url = trimmed.to_owned();
                    }
                }
                let warn = if cfg.token.is_empty() {
                    Some("API-токен не указан в atlas_config.json".to_owned())
                } else {
                    None
                };
                (cfg, warn)
            }
            Err(e) => (cfg, Some(format!("atlas_config.json повреждён: {e}"))),
        };
    }

    (
        cfg,
        Some("atlas_config.json не найден рядом с AtlasClient (или в ~/.config/atlas)".to_owned()),
    )
}

#[derive(Clone, Debug)]
pub enum BackendEvent {
    Health(bool),
    Meta {
        conversation_id: Option<String>,
        model: Option<String>,
    },
    Token(String),
    Done {
        conversation_id: Option<String>,
        elapsed_ms: Option<u64>,
    },
    /// Генерация остановлена пользователем.
    Cancelled,
    Error(String),
    /// Общий буфер обмена (получен с сервера).
    Clipboard(String),
    /// Список пар устройств.
    Pairings(Vec<PairingInfo>),
    /// Код для сопряжения создан.
    PairCode { code: String, expires_in: i64 },
    /// Пара создана/удалена — просто уведомление.
    PairOk(String),
}

pub fn check_health(cfg: &Config) -> bool {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout_read(Duration::from_secs(8))
        .build();
    match agent.get(&cfg.server_url).call() {
        Ok(_) => true,
        // Any HTTP status means the server is reachable.
        Err(ureq::Error::Status(_, _)) => true,
        Err(_) => false,
    }
}

pub fn health_loop(cfg: Config, tx: Sender<BackendEvent>) {
    loop {
        let online = check_health(&cfg);
        if tx.send(BackendEvent::Health(online)).is_err() {
            return;
        }
        thread::sleep(Duration::from_secs(20));
    }
}

pub fn extract_error_detail(body: &str) -> Option<String> {
    let v: Value = serde_json::from_str(body).ok()?;
    let detail = v.get("detail")?;
    if let Some(s) = detail.as_str() {
        return Some(s.to_owned());
    }
    if let Some(arr) = detail.as_array() {
        let parts: Vec<String> = arr
            .iter()
            .map(|item| {
                item.get("msg")
                    .and_then(|m| m.as_str())
                    .map(|s| s.to_owned())
                    .unwrap_or_else(|| item.to_string())
            })
            .collect();
        return Some(parts.join("; "));
    }
    Some(detail.to_string())
}

pub fn is_content_filter(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("content filter")
        || lower.contains("request blocked by safety")
        || (lower.contains("request blocked") && lower.contains("safety"))
}

fn is_upstream_failure(text: &str) -> bool {
    text.to_lowercase().contains("upstream request failed")
}

pub fn stream_chat(
    cfg: Config,
    text: String,
    images: Vec<String>,
    conversation_id: Option<String>,
    system: Option<String>,
    cancel: Arc<AtomicBool>,
    tx: Sender<BackendEvent>,
) {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(320))
        .build();

    let mut conv = conversation_id;
    let mut attempt = 0;

    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = tx.send(BackendEvent::Cancelled);
            return;
        }
        let mut body = serde_json::Map::new();
        if text.trim().is_empty() {
            body.insert("message".to_owned(), Value::Null);
        } else {
            body.insert("message".to_owned(), Value::String(text.clone()));
        }
        body.insert(
            "images".to_owned(),
            Value::Array(images.iter().cloned().map(Value::String).collect()),
        );
        if let Some(c) = &conv {
            body.insert("conversation_id".to_owned(), Value::String(c.clone()));
        }
        if let Some(sys) = &system {
            body.insert("system".to_owned(), Value::String(sys.clone()));
        }
        let payload = Value::Object(body).to_string();

        let url = format!("{}/chat/stream", cfg.server_url.trim_end_matches('/'));
        let mut request = agent
            .post(&url)
            .set("Content-Type", "application/json")
            .set("Accept", "text/event-stream")
            .set("User-Agent", "AtlasRustClient/0.2");
        if !cfg.token.is_empty() {
            request = request.set("Authorization", &format!("Bearer {}", cfg.token));
        }

        match request.send_string(&payload) {
            Ok(response) => {
                let _ = tx.send(BackendEvent::Health(true));
                read_sse(response.into_reader(), &cancel, &tx);
                return;
            }
            Err(ureq::Error::Status(code, response)) => {
                let body_text = response.into_string().unwrap_or_default();
                let detail = extract_error_detail(&body_text).unwrap_or_else(|| {
                    let cut: String = body_text.chars().take(260).collect();
                    format!("HTTP {code}: {cut}")
                });
                let lower = detail.to_lowercase();
                let _ = tx.send(BackendEvent::Health(true));

                if attempt == 0
                    && code == 404
                    && lower.contains("conversation not found")
                    && conv.is_some()
                {
                    conv = None;
                    attempt += 1;
                    continue;
                }
                if attempt == 0
                    && (code >= 500 || is_upstream_failure(&detail))
                    && !is_content_filter(&detail)
                    && !lower.contains("invalid or missing api token")
                {
                    attempt += 1;
                    thread::sleep(Duration::from_millis(900));
                    continue;
                }
                let _ = tx.send(BackendEvent::Error(detail));
                return;
            }
            Err(e) => {
                if attempt == 0 {
                    attempt += 1;
                    thread::sleep(Duration::from_millis(900));
                    continue;
                }
                let _ = tx.send(BackendEvent::Health(false));
                let _ = tx.send(BackendEvent::Error(format!(
                    "Нет соединения с сервером: {e}"
                )));
                return;
            }
        }
    }
}

fn read_sse(reader: impl Read, cancel: &AtomicBool, tx: &Sender<BackendEvent>) {
    let mut br = BufReader::new(reader);
    let mut line = String::new();
    let mut event = String::new();
    let mut data = String::new();

    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = tx.send(BackendEvent::Cancelled);
            return;
        }
        line.clear();
        match br.read_line(&mut line) {
            Ok(0) => {
                if cancel.load(Ordering::Relaxed) {
                    let _ = tx.send(BackendEvent::Cancelled);
                    return;
                }
                if !data.is_empty() {
                    let _ = dispatch_sse(&event, &data, tx);
                }
                break;
            }
            Ok(_) => {
                if cancel.load(Ordering::Relaxed) {
                    let _ = tx.send(BackendEvent::Cancelled);
                    return;
                }
                let trimmed = line.trim_end_matches(['\r', '\n']);
                if trimmed.is_empty() {
                    if !data.is_empty() {
                        let finished = dispatch_sse(&event, &data, tx);
                        data.clear();
                        event.clear();
                        if finished {
                            break;
                        }
                    }
                    continue;
                }
                if let Some(rest) = trimmed.strip_prefix("event:") {
                    event = rest.trim().to_owned();
                } else if let Some(rest) = trimmed.strip_prefix("data:") {
                    if !data.is_empty() {
                        data.push('\n');
                    }
                    data.push_str(rest.trim_start());
                }
            }
            Err(e) => {
                let _ = tx.send(BackendEvent::Error(format!("Обрыв потока ответа: {e}")));
                return;
            }
        }
    }
}

/// Returns true when the stream should stop.
fn dispatch_sse(event: &str, data: &str, tx: &Sender<BackendEvent>) -> bool {
    let v: Value = match serde_json::from_str(data) {
        Ok(v) => v,
        Err(_) => return false,
    };
    match event {
        "meta" => {
            let _ = tx.send(BackendEvent::Meta {
                conversation_id: v
                    .get("conversation_id")
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_owned()),
                model: v
                    .get("model")
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_owned()),
            });
            false
        }
        "token" => {
            if let Some(piece) = v.get("token").and_then(|x| x.as_str()) {
                if !piece.is_empty() {
                    let _ = tx.send(BackendEvent::Token(piece.to_owned()));
                }
            }
            false
        }
        "done" => {
            let _ = tx.send(BackendEvent::Done {
                conversation_id: v
                    .get("conversation_id")
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_owned()),
                elapsed_ms: v.get("elapsed_ms").and_then(|x| x.as_u64()),
            });
            true
        }
        "error" => {
            let detail = v
                .get("detail")
                .and_then(|x| x.as_str())
                .unwrap_or("Неизвестная ошибка сервера")
                .to_owned();
            let _ = tx.send(BackendEvent::Error(detail));
            true
        }
        _ => false,
    }
}

// ---------- Пара (сопряжение с телефоном) и общий буфер обмена ----------

#[derive(Clone, Debug)]
pub struct PairingInfo {
    pub id: String,
    pub with_name: String,
}

fn api_json(cfg: &Config, method: &str, path: &str, body: Option<&Value>) -> Result<Value, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(15))
        .build();
    let url = format!("{}/{}", cfg.server_url.trim_end_matches('/'), path);
    let mut req = agent.request(method, &url);
    if !cfg.token.is_empty() {
        req = req.set("Authorization", &format!("Bearer {}", cfg.token));
    }
    req = req.set("Content-Type", "application/json");
    let payload = match body {
        Some(b) => b.to_string(),
        None => String::new(),
    };
    match req.send_string(&payload) {
        Ok(resp) => {
            let status = resp.status();
            let body_text = resp.into_string().map_err(|e| e.to_string())?;
            if status >= 200 && status < 300 {
                serde_json::from_str(&body_text).map_err(|e| e.to_string())
            } else {
                Err(format!("HTTP {}: {}", status, body_text))
            }
        }
        Err(ureq::Error::Status(code, resp)) => {
            let body_text = resp.into_string().map_err(|e| e.to_string())?;
            Err(format!("HTTP {}: {}", code, body_text))
        }
        Err(e) => Err(e.to_string()),
    }
}

pub fn pairing_start_async(cfg: Config, nickname: String, tx: Sender<BackendEvent>) {
    thread::spawn(move || match pairing_start(&cfg, &nickname) {
        Ok((code, expires_in)) => {
            let _ = tx.send(BackendEvent::PairCode { code, expires_in });
        }
        Err(e) => {
            let _ = tx.send(BackendEvent::Error(format!("Не удалось получить код: {e}")));
        }
    });
}

pub fn pairing_start(cfg: &Config, nickname: &str) -> Result<(String, i64), String> {
    let body = serde_json::json!({"nickname": nickname});
    let v = api_json(cfg, "POST", "/pairing/start", Some(&body))?;
    let code = v
        .get("code")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_owned();
    let expires = v
        .get("expires_in")
        .and_then(|x| x.as_i64())
        .unwrap_or(60);
    Ok((code, expires))
}

pub fn pairing_complete(cfg: &Config, code: &str) -> Result<String, String> {
    let body = serde_json::json!({"code": code});
    let v = api_json(cfg, "POST", "/pairing/complete", Some(&body))?;
    if v
        .get("paired")
        .and_then(|x| x.as_bool())
        .unwrap_or(false)
    {
        Ok(
            v.get("with")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_owned(),
        )
    } else {
        Err("Не удалось подключить".to_owned())
    }
}

pub fn list_pairings_async(cfg: Config, tx: Sender<BackendEvent>) {
    thread::spawn(move || match list_pairings(&cfg) {
        Ok(list) => {
            let _ = tx.send(BackendEvent::Pairings(list));
        }
        Err(_) => {}
    });
}

pub fn list_pairings(cfg: &Config) -> Result<Vec<PairingInfo>, String> {
    let v = api_json(cfg, "GET", "/pairings", None)?;
    let arr = v.as_array().cloned().unwrap_or_default();
    Ok(arr
        .into_iter()
        .map(|item| PairingInfo {
            id: item
                .get("id")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_owned(),
            with_name: item
                .get("with")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_owned(),
        })
        .collect())
}

pub fn pairing_delete(cfg: &Config, pairing_id: &str) -> Result<(), String> {
    let url = format!(
        "{}/pairing/{}",
        cfg.server_url.trim_end_matches('/'),
        pairing_id
    );
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(15))
        .build();
    let mut req = agent.delete(&url);
    if !cfg.token.is_empty() {
        req = req.set("Authorization", &format!("Bearer {}", cfg.token));
    }
    match req.send(std::io::empty()) {
        Ok(_) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

pub fn set_clipboard(cfg: &Config, text: &str) -> Result<(), String> {
    let body = serde_json::json!({"text": text});
    api_json(cfg, "PUT", "/clipboard", Some(&body)).map(|_| ())
}

pub fn get_clipboard_async(cfg: Config, tx: Sender<BackendEvent>) {
    thread::spawn(move || {
        if let Ok(text) = get_clipboard(&cfg) {
            let _ = tx.send(BackendEvent::Clipboard(text));
        }
    });
}

pub fn get_clipboard(cfg: &Config) -> Result<String, String> {
    let v = api_json(cfg, "GET", "/clipboard", None)?;
    Ok(v
        .get("text")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_owned())
}

#[derive(Clone, Debug)]
pub struct RemoteCommand {
    pub id: String,
    pub tool: String,
    pub args: String,
}

pub fn remote_pending(cfg: &Config) -> Result<Vec<RemoteCommand>, String> {
    let v = api_json(cfg, "GET", "remote/pending", None)?;
    let arr = v.as_array().cloned().unwrap_or_default();
    Ok(arr.into_iter().map(|item| RemoteCommand {
        id: item.get("id").and_then(|x| x.as_str()).unwrap_or("").to_owned(),
        tool: item.get("tool").and_then(|x| x.as_str()).unwrap_or("").to_owned(),
        args: item.get("args").and_then(|x| x.as_str()).unwrap_or("{}").to_owned(),
    }).collect())
}

pub fn remote_post_result(cfg: &Config, id: &str, status: &str, result: &str) -> Result<(), String> {
    let body = serde_json::json!({"command_id": id, "status": status, "result": result});
    api_json(cfg, "POST", "remote/result", Some(&body)).map(|_| ())
}