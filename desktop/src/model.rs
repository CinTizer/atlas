use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
    Error,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolStatus {
    #[default]
    Pending,
    Ok,
    Error,
    Denied,
}

/// Запись о вызове локального инструмента агентом (команда, файл и т.п.).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ToolRecord {
    #[serde(default)]
    pub name: String,
    /// JSON-аргументы вызова (чтобы можно было выполнить после подтверждения).
    #[serde(default)]
    pub args: String,
    /// Короткое человекочитаемое описание аргументов.
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub status: ToolStatus,
    #[serde(default)]
    pub output: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChatMessage {
    #[serde(default)]
    pub id: u64,
    pub role: Role,
    pub text: String,
    #[serde(skip)]
    pub created_at: f64,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub elapsed_ms: Option<u64>,
    #[serde(default)]
    pub ts: i64,
    #[serde(default)]
    pub tools: Vec<ToolRecord>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub conversation_id: Option<String>,
    #[serde(default)]
    pub messages: Vec<ChatMessage>,
    #[serde(default)]
    pub updated_at: i64,
    #[serde(default)]
    pub model: Option<String>,
}

/// Версия формата файла истории. 2 — исправлено «эхо» текста пользователя
/// в начале ответов ассистента (баг ранних версий клиента).
pub const HISTORY_VERSION: u32 = 2;

#[derive(Serialize, Deserialize, Default)]
pub struct Persisted {
    #[serde(default)]
    pub v: u32,
    #[serde(default)]
    pub sessions: Vec<Session>,
    #[serde(default)]
    pub active_id: Option<u64>,
    #[serde(default)]
    pub next_id: u64,
    /// Настройки клиента (необязательные — старые файлы читаются как есть).
    #[serde(default)]
    pub agent_enabled: Option<bool>,
    #[serde(default)]
    pub agent_base: Option<String>,
}

/// Где хранить историю диалогов и настройки.
/// Windows — рядом с exe (как в zip-сборке), Linux — в ~/.local/share/atlas,
/// чтобы клиент работал и из системной папки вроде /opt/atlas.
fn storage_path() -> PathBuf {
    #[cfg(not(windows))]
    {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")));
        if let Some(dir) = base {
            let dir = dir.join("atlas");
            let _ = fs::create_dir_all(&dir);
            return dir.join("atlas_history.json");
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            return dir.join("atlas_history.json");
        }
    }
    PathBuf::from("atlas_history.json")
}

pub fn load_history() -> Option<Persisted> {
    let path = storage_path();
    let text = fs::read_to_string(path).ok()?;
    let text = text.trim_start_matches('\u{feff}');
    serde_json::from_str::<Persisted>(text).ok()
}

pub fn save_history(
    sessions: &[Session],
    active_id: Option<u64>,
    next_id: u64,
    agent_enabled: bool,
    agent_base: Option<&str>,
) {
    let persisted = Persisted {
        v: HISTORY_VERSION,
        sessions: sessions.to_vec(),
        active_id,
        next_id,
        agent_enabled: Some(agent_enabled),
        agent_base: agent_base.map(|s| s.to_owned()),
    };
    if let Ok(json) = serde_json::to_string(&persisted) {
        let _ = fs::write(storage_path(), json);
    }
}

/// Чинит историю, записанную старыми версиями клиента: там в начало ответа
/// ассистента попадал текст сообщения пользователя (ответ = "вопрос + ответ").
/// Срезаем ровно одно вхождение текста предыдущего пользовательского сообщения.
pub fn strip_echoed_user_text(sessions: &mut [Session]) -> bool {
    let mut changed = false;
    for s in sessions.iter_mut() {
        let mut last_user: Option<String> = None;
        for m in s.messages.iter_mut() {
            match m.role {
                Role::User => {
                    last_user = Some(m.text.trim().to_owned());
                }
                Role::Assistant => {
                    let Some(prefix) = last_user.as_deref() else {
                        continue;
                    };
                    if prefix.is_empty() {
                        continue;
                    }
                    let trimmed = m.text.trim_start();
                    if let Some(rest) = trimmed.strip_prefix(prefix) {
                        let rest = rest.trim_start();
                        if !rest.is_empty() {
                            m.text = rest.to_owned();
                            changed = true;
                        }
                    }
                }
                Role::Error => {}
            }
        }
    }
    changed
}

pub fn new_session(id: u64) -> Session {
    Session {
        id,
        title: "Новый диалог".to_owned(),
        conversation_id: None,
        messages: Vec::new(),
        updated_at: crate::theme::now_unix(),
        model: None,
    }
}
