//! Локальный «агент»: протокол вызова инструментов моделью и их выполнение
//! на компьютере пользователя (PowerShell, файлы, папки, система).

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value};

use crate::model::ToolStatus;

pub const MAX_STEPS: u32 = 10;
const MAX_TOOL_UI_CHARS: usize = 12_000;
const MAX_TOOL_LLM_CHARS: usize = 3_000;
const MAX_COMMAND_OUTPUT_BYTES: usize = 256 * 1024;
const MAX_READ_FILE_BYTES: u64 = 512 * 1024;

#[derive(Clone, Debug)]
pub struct ToolCall {
    pub name: String,
    pub args: Value,
}

// ---------- Имена инструментов ----------

fn canonical_tool(raw: &str) -> Option<&'static str> {
    let n = raw.trim().to_lowercase().replace(['-', ' '], "_");
    match n.as_str() {
        "run_command" | "shell" | "cmd" | "command" | "execute" | "execute_command" | "powershell"
        | "run" | "terminal" | "bash" => Some("run_command"),
        "read_file" | "read" | "cat" | "open_file" | "get_file" | "view_file" => Some("read_file"),
        "write_file" | "write" | "create_file" | "save_file" | "edit_file" => Some("write_file"),
        "list_dir" | "list_files" | "list_directory" | "listdir" | "ls" | "dir" => {
            Some("list_dir")
        }
        "system_info" | "sysinfo" | "get_system_info" | "info" | "system" => Some("system_info"),
        "open" | "open_path" | "open_url" | "launch" | "start" => Some("open"),
        _ => None,
    }
}

/// Нужно ли подтверждение пользователя перед выполнением.
pub fn needs_confirmation(name: &str) -> bool {
    matches!(name, "run_command" | "write_file" | "open")
}

// ---------- Разбор вызовов инструментов из ответа модели ----------

const TOOL_TAGS: &[&str] = &[
    "tool",
    "tool_call",
    "tool-call",
    "function",
    "function_call",
    "function-call",
    "invoke",
    "action",
];

fn is_tool_tag(tag: &str) -> bool {
    let t = tag.trim().to_lowercase();
    TOOL_TAGS.contains(&t.as_str())
}

fn is_json_tag(tag: &str) -> bool {
    matches!(tag.trim().to_lowercase().as_str(), "json" | "jsonc" | "")
}

fn tidy(s: &str) -> String {
    let mut out = String::new();
    let mut blank = 0usize;
    for line in s.lines() {
        if line.trim().is_empty() {
            blank += 1;
            if blank <= 1 && !out.is_empty() {
                out.push('\n');
            }
        } else {
            blank = 0;
            out.push_str(line.trim_end());
            out.push('\n');
        }
    }
    out.trim().to_owned()
}

fn normalize_args(name: &str, args: Value) -> Value {
    match args {
        Value::Object(m) => Value::Object(m),
        Value::String(s) => {
            let key = match name {
                "run_command" => "command",
                "open" => "target",
                "read_file" | "write_file" | "list_dir" => "path",
                _ => "value",
            };
            let mut m = Map::new();
            m.insert(key.to_owned(), Value::String(s));
            Value::Object(m)
        }
        Value::Null => Value::Object(Map::new()),
        other => other,
    }
}

fn call_from_object(v: &Value) -> Option<ToolCall> {
    let obj = v.as_object()?;
    // OpenAI/Ollama-подобный формат: {"function": {"name": "...", "arguments": {...}}}
    if let Some(f) = obj.get("function") {
        if f.is_object() {
            if let Some(call) = call_from_object(f) {
                return Some(call);
            }
        }
    }
    let name_raw = obj
        .get("tool")
        .or_else(|| obj.get("name"))
        .or_else(|| obj.get("tool_name"))
        .or_else(|| obj.get("action"))
        .and_then(|x| x.as_str())?;
    let canonical = canonical_tool(name_raw)?;

    let mut args = obj
        .get("args")
        .or_else(|| obj.get("arguments"))
        .or_else(|| obj.get("parameters"))
        .or_else(|| obj.get("params"))
        .or_else(|| obj.get("input"))
        .cloned()
        .unwrap_or(Value::Null);

    if args.is_null() || args.as_object().map(|m| m.is_empty()).unwrap_or(false) {
        let mut m = Map::new();
        for (k, val) in obj {
            if !matches!(
                k.as_str(),
                "tool"
                    | "name"
                    | "tool_name"
                    | "action"
                    | "function"
                    | "args"
                    | "arguments"
                    | "parameters"
                    | "params"
                    | "input"
            ) {
                m.insert(k.clone(), val.clone());
            }
        }
        if !m.is_empty() {
            args = Value::Object(m);
        }
    }
    if let Value::String(s) = &args {
        if let Ok(parsed) = serde_json::from_str::<Value>(s) {
            args = parsed;
        }
    }
    Some(ToolCall {
        name: canonical.to_owned(),
        args: normalize_args(canonical, args),
    })
}

fn collect_calls(v: &Value, out: &mut Vec<ToolCall>) {
    match v {
        Value::Array(items) => {
            for it in items {
                collect_calls(it, out);
            }
        }
        Value::Object(_) => {
            if let Some(call) = call_from_object(v) {
                out.push(call);
            }
        }
        _ => {}
    }
}

fn parse_calls_from_text(body: &str) -> Vec<ToolCall> {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let mut parsed = Vec::new();
    if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
        collect_calls(&v, &mut parsed);
    } else if let (Some(a), Some(b)) = (trimmed.find('{'), trimmed.rfind('}')) {
        if b > a {
            if let Ok(v) = serde_json::from_str::<Value>(&trimmed[a..=b]) {
                collect_calls(&v, &mut parsed);
            }
        }
    }
    parsed
}

/// Выделяет из текста ответа вызовы инструментов и возвращает
/// (очищенный текст без блоков tool, список вызовов).
pub fn parse_tool_calls(text: &str) -> (String, Vec<ToolCall>) {
    let mut calls: Vec<ToolCall> = Vec::new();
    let mut kept: Vec<String> = Vec::new();

    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0usize;
    while i < lines.len() {
        let trimmed = lines[i].trim();
        if let Some(rest) = trimmed.strip_prefix("```") {
            let tag = rest
                .trim()
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_lowercase();
            let is_tool = is_tool_tag(&tag);
            let is_json = is_json_tag(&tag);

            let mut j = i + 1;
            while j < lines.len() && !lines[j].trim().starts_with("```") {
                j += 1;
            }
            let closed = j < lines.len();
            if (is_tool || is_json) && closed {
                let body = lines[i + 1..j].join("\n");
                let parsed = parse_calls_from_text(&body);
                if !parsed.is_empty() {
                    calls.extend(parsed);
                    i = j + 1;
                    continue;
                }
            }
            // Обычный код-блок — оставляем как есть.
            kept.push(lines[i].to_owned());
            i += 1;
            let end = if closed { j + 1 } else { lines.len() };
            while i < end {
                kept.push(lines[i].to_owned());
                i += 1;
            }
            continue;
        }
        kept.push(lines[i].to_owned());
        i += 1;
    }

    let mut clean = kept.join("\n");

    // XML-подобные теги: <tool_call>{...}</tool_call> и <tool>{...}</tool>
    for tag in ["tool_call", "tool"] {
        let open = format!("<{tag}>");
        let close = format!("</{tag}>");
        loop {
            let Some(start) = clean.find(&open) else {
                break;
            };
            let Some(rel_end) = clean[start + open.len()..].find(&close) else {
                break;
            };
            let body_start = start + open.len();
            let body_end = body_start + rel_end;
            let body = clean[body_start..body_end].to_owned();
            let parsed = parse_calls_from_text(&body);
            if parsed.is_empty() {
                break;
            }
            calls.extend(parsed);
            let end = body_end + close.len();
            clean.replace_range(start..end, "");
        }
    }

    (tidy(&clean), calls)
}

/// Текст, который можно показывать во время стриминга: обрезаем всё,
/// начиная с открывающего блока tool (он может быть ещё не дописан).
pub fn stream_display_text(raw: &str) -> &str {
    if let Some(pos) = raw.find("<tool_call>") {
        return &raw[..pos];
    }
    let mut offset = 0usize;
    for line in raw.split_inclusive('\n') {
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix("```") {
            let tag = rest.trim().to_lowercase();
            let tool_like = tag.is_empty()
                || ["tool", "function", "invoke", "action"]
                    .iter()
                    .any(|p| p.starts_with(tag.as_str()) || tag.starts_with(p));
            if tool_like {
                return &raw[..offset];
            }
        }
        offset += line.len();
    }
    raw
}

// ---------- Аргументы ----------

fn first_string(args: &Value, keys: &[&str]) -> Option<String> {
    let obj = args.as_object()?;
    for k in keys {
        if let Some(s) = obj.get(*k).and_then(|v| v.as_str()) {
            let t = s.trim();
            if !t.is_empty() {
                return Some(t.to_owned());
            }
        }
    }
    None
}

fn longest_string(args: &Value) -> Option<String> {
    let obj = args.as_object()?;
    obj.values()
        .filter_map(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .max_by_key(|s| s.len())
        .map(|s| s.to_owned())
}

fn command_of(args: &Value) -> Option<String> {
    first_string(
        args,
        &[
            "command",
            "cmd",
            "script",
            "powershell",
            "ps",
            "shell",
            "команда",
            "запрос",
        ],
    )
    .or_else(|| longest_string(args))
}

fn path_of(args: &Value) -> Option<String> {
    first_string(
        args,
        &[
            "path",
            "file",
            "file_path",
            "filepath",
            "filename",
            "dir",
            "directory",
            "folder",
            "путь",
            "файл",
            "папка",
        ],
    )
    .or_else(|| longest_string(args))
}

fn content_of(args: &Value) -> Option<&str> {
    let obj = args.as_object()?;
    for k in ["content", "text", "data", "body", "содержимое", "текст", "контент"] {
        if let Some(s) = obj.get(k).and_then(|v| v.as_str()) {
            return Some(s);
        }
    }
    None
}

fn target_of(args: &Value) -> Option<String> {
    first_string(
        args,
        &[
            "target", "url", "uri", "path", "app", "file", "href", "ссылка", "цель",
        ],
    )
    .or_else(|| longest_string(args))
}

pub fn summarize(name: &str, args: &Value) -> String {
    let s = match name {
        "run_command" => command_of(args).unwrap_or_else(|| "(команда не указана)".to_owned()),
        "read_file" | "write_file" | "list_dir" => path_of(args).unwrap_or_else(|| ".".to_owned()),
        "open" => target_of(args).unwrap_or_else(|| "(не указано)".to_owned()),
        "system_info" => "сведения о системе".to_owned(),
        _ => args.to_string(),
    };
    cap_chars(&s, 400)
}

// ---------- Пути и декодирование ----------

pub fn home_dir() -> PathBuf {
    #[cfg(windows)]
    let home = std::env::var_os("USERPROFILE");
    #[cfg(not(windows))]
    let home = std::env::var_os("HOME");
    home.map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn desktop_dir() -> PathBuf {
    let home = home_dir();
    #[cfg(windows)]
    {
        let direct = home.join("Desktop");
        if direct.is_dir() {
            return direct;
        }
        for var in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
            if let Ok(od) = std::env::var(var) {
                let p = PathBuf::from(od).join("Desktop");
                if p.is_dir() {
                    return p;
                }
            }
        }
        return direct;
    }
    #[cfg(not(windows))]
    {
        // XDG user dirs (~/.config/user-dirs.dirs), затем обычные варианты.
        if let Ok(text) = fs::read_to_string(home.join(".config").join("user-dirs.dirs")) {
            for line in text.lines() {
                let line = line.trim();
                if let Some(rest) = line.strip_prefix("XDG_DESKTOP_DIR=") {
                    let raw = rest.trim().trim_matches('"');
                    let p = PathBuf::from(raw.replace("$HOME", &home.display().to_string()));
                    if p.is_dir() {
                        return p;
                    }
                }
            }
        }
        for name in ["Desktop", "Рабочий стол"] {
            let p = home.join(name);
            if p.is_dir() {
                return p;
            }
        }
        home.join("Desktop")
    }
}

fn expand_env_vars(input: &str) -> String {
    #[cfg(windows)]
    {
        let mut out = String::new();
        let mut rest = input;
        while let Some(start) = rest.find('%') {
            out.push_str(&rest[..start]);
            let after = &rest[start + 1..];
            if let Some(end) = after.find('%') {
                let name = &after[..end];
                if !name.is_empty() && !name.contains(char::is_whitespace) {
                    if let Ok(val) = std::env::var(name) {
                        out.push_str(&val);
                    } else {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                    rest = &after[end + 1..];
                    continue;
                }
            }
            out.push('%');
            rest = after;
        }
        out.push_str(rest);
        out
    }
    #[cfg(not(windows))]
    {
        // Linux: $VAR и ${VAR}. Неизвестные переменные оставляем как есть.
        let chars: Vec<char> = input.chars().collect();
        let mut out = String::new();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c == '$' && i + 1 < chars.len() {
                if chars[i + 1] == '{' {
                    if let Some(rel_end) = chars[i + 2..].iter().position(|&x| x == '}') {
                        let end = i + 2 + rel_end;
                        let name: String = chars[i + 2..end].iter().collect();
                        if let Ok(val) = std::env::var(&name) {
                            out.push_str(&val);
                        } else {
                            out.extend(&chars[i..=end]);
                        }
                        i = end + 1;
                        continue;
                    }
                } else if chars[i + 1].is_ascii_alphabetic() || chars[i + 1] == '_' {
                    let mut end = i + 1;
                    while end < chars.len() && (chars[end].is_ascii_alphanumeric() || chars[end] == '_') {
                        end += 1;
                    }
                    let name: String = chars[i + 1..end].iter().collect();
                    if let Ok(val) = std::env::var(&name) {
                        out.push_str(&val);
                    } else {
                        out.extend(&chars[i..end]);
                    }
                    i = end;
                    continue;
                }
            }
            out.push(c);
            i += 1;
        }
        out
    }
}

fn resolve_path(raw: &str, base: &Path) -> PathBuf {
    let s = raw.trim().trim_matches('"').trim_matches('\'');
    let s = if s.is_empty() { "." } else { s };
    let expanded = expand_env_vars(s);
    if let Some(rest) = expanded
        .strip_prefix("~/")
        .or_else(|| expanded.strip_prefix("~\\"))
    {
        return base.join(rest);
    }
    if expanded == "~" {
        return base.to_path_buf();
    }
    let p = PathBuf::from(&expanded);
    if p.is_absolute() {
        p
    } else {
        base.join(p)
    }
}

#[cfg(windows)]
fn cp866_char(b: u8) -> char {
    const UPPER: [char; 32] = [
        'А', 'Б', 'В', 'Г', 'Д', 'Е', 'Ж', 'З', 'И', 'Й', 'К', 'Л', 'М', 'Н', 'О', 'П', 'Р',
        'С', 'Т', 'У', 'Ф', 'Х', 'Ц', 'Ч', 'Ш', 'Щ', 'Ъ', 'Ы', 'Ь', 'Э', 'Ю', 'Я',
    ];
    const LOWER1: [char; 16] = [
        'а', 'б', 'в', 'г', 'д', 'е', 'ж', 'з', 'и', 'й', 'к', 'л', 'м', 'н', 'о', 'п',
    ];
    const LOWER2: [char; 16] = [
        'р', 'с', 'т', 'у', 'ф', 'х', 'ц', 'ч', 'ш', 'щ', 'ъ', 'ы', 'ь', 'э', 'ю', 'я',
    ];
    match b {
        0x80..=0x9F => UPPER[(b - 0x80) as usize],
        0xA0..=0xAF => LOWER1[(b - 0xA0) as usize],
        0xE0..=0xEF => LOWER2[(b - 0xE0) as usize],
        0xB0..=0xDF => ' ',
        0xF0 => 'Ё',
        0xF1 => 'ё',
        0xF8 => '°',
        0xFB => '√',
        0xFC => '№',
        _ => '?',
    }
}

#[cfg(windows)]
fn decode_windows_bytes(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        Err(_) => {
            let mut out = String::with_capacity(bytes.len());
            for &b in bytes {
                if b < 0x80 {
                    out.push(b as char);
                } else {
                    out.push(cp866_char(b));
                }
            }
            out
        }
    }
}

/// Декодирует вывод процессов/файлов: Windows — UTF-8 с фолбэком на CP866
/// (консольная кодировка), Linux — UTF-8 с заменой битых байтов.
fn decode_output(bytes: &[u8]) -> String {
    #[cfg(windows)]
    {
        decode_windows_bytes(bytes)
    }
    #[cfg(not(windows))]
    {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

fn cap_chars(s: &str, max_chars: usize) -> String {
    let total = s.chars().count();
    if total <= max_chars {
        return s.to_owned();
    }
    let cut: String = s.chars().take(max_chars).collect();
    format!("{cut}\n… (сокращено, всего {total} символов)")
}

fn human_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} Б")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} КБ", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} МБ", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.1} ГБ", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

// ---------- Запуск процессов ----------

#[allow(unused_mut)]
fn hidden_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn shell_label() -> &'static str {
    if cfg!(windows) {
        "PowerShell"
    } else {
        "bash"
    }
}

/// Запускает неинтерактивную оболочку с командой и скрытыми потоками.
fn spawn_shell(command: &str, cwd: &Path) -> std::io::Result<Child> {
    #[cfg(windows)]
    let mut cmd = {
        let script = format!(
            "[Console]::OutputEncoding=[System.Text.UTF8Encoding]::new($false); $OutputEncoding=[Console]::OutputEncoding; $ProgressPreference='SilentlyContinue'; $ErrorActionPreference='Continue';\n{command}\nif ($LASTEXITCODE -ne $null -and $LASTEXITCODE -ne 0) {{ exit $LASTEXITCODE }}"
        );
        let mut cmd = hidden_command("powershell.exe");
        cmd.args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &script,
        ]);
        cmd
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let mut cmd = hidden_command("bash");
        cmd.args(["-c", command]);
        cmd
    };
    #[cfg(not(windows))]
    {
        // Без ANSI-раскрасок и с UTF-8 локалью, чтобы вывод был читаемым.
        cmd.env("NO_COLOR", "1")
            .env("CLICOLOR", "0")
            .env("TERM", "dumb")
            .env("LANG", "C.UTF-8");
    }
    cmd.current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    match cmd.spawn() {
        #[cfg(not(windows))]
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // На минимальных системах может не быть bash — пробуем sh.
            let mut sh = hidden_command("sh");
            sh.args(["-c", command])
                .env("NO_COLOR", "1")
                .env("CLICOLOR", "0")
                .env("TERM", "dumb")
                .env("LANG", "C.UTF-8")
                .current_dir(cwd)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            sh.spawn()
        }
        other => other,
    }
}

fn spawn_reader<R: Read + Send + 'static>(
    mut pipe: R,
    buf: Arc<Mutex<Vec<u8>>>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut chunk = [0u8; 8192];
        loop {
            match pipe.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => {
                    if let Ok(mut guard) = buf.lock() {
                        if guard.len() < MAX_COMMAND_OUTPUT_BYTES {
                            let room = MAX_COMMAND_OUTPUT_BYTES - guard.len();
                            guard.extend_from_slice(&chunk[..n.min(room)]);
                        }
                    }
                }
                Err(_) => break,
            }
        }
    })
}

fn exec_command(command: &str, cwd: &Path, timeout: Duration) -> (ToolStatus, String) {
    let command = command.trim();
    if command.is_empty() {
        return (ToolStatus::Error, "Пустая команда.".to_owned());
    }
    let mut child = match spawn_shell(command, cwd) {
        Ok(c) => c,
        Err(e) => {
            return (
                ToolStatus::Error,
                format!("Не удалось запустить {}: {e}", shell_label()),
            )
        }
    };
    let out_buf = Arc::new(Mutex::new(Vec::new()));
    let err_buf = Arc::new(Mutex::new(Vec::new()));
    let t_out = child.stdout.take().map(|p| spawn_reader(p, out_buf.clone()));
    let t_err = child.stderr.take().map(|p| spawn_reader(p, err_buf.clone()));

    let started = Instant::now();
    let mut timed_out = false;
    let mut exit_code: Option<i32> = None;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                exit_code = status.code();
                break;
            }
            Ok(None) => {
                if started.elapsed() >= timeout {
                    timed_out = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
                thread::sleep(Duration::from_millis(35));
            }
            Err(e) => {
                let _ = child.kill();
                return (ToolStatus::Error, format!("Ошибка ожидания процесса: {e}"));
            }
        }
    }
    if let Some(t) = t_out {
        let _ = t.join();
    }
    if let Some(t) = t_err {
        let _ = t.join();
    }

    let stdout = decode_output(&out_buf.lock().map(|g| g.clone()).unwrap_or_default());
    let stderr = decode_output(&err_buf.lock().map(|g| g.clone()).unwrap_or_default());

    let mut parts: Vec<String> = Vec::new();
    if timed_out {
        parts.push(format!("Команда прервана по таймауту ({} с).", timeout.as_secs()));
    }
    parts.push(format!(
        "exit_code: {}",
        exit_code
            .map(|c| c.to_string())
            .unwrap_or_else(|| "—".to_owned())
    ));
    let out_trim = stdout.trim_end();
    if !out_trim.is_empty() {
        parts.push(format!("stdout:\n{out_trim}"));
    }
    let err_trim = stderr.trim_end();
    if !err_trim.is_empty() {
        parts.push(format!("stderr:\n{err_trim}"));
    }
    let text = cap_chars(&parts.join("\n"), MAX_TOOL_UI_CHARS);
    let ok = !timed_out && exit_code == Some(0);
    (if ok { ToolStatus::Ok } else { ToolStatus::Error }, text)
}

// ---------- Инструменты ----------

fn read_file(raw_path: &str, base: &Path) -> (ToolStatus, String) {
    let path = resolve_path(raw_path, base);
    let meta = match fs::metadata(&path) {
        Ok(m) => m,
        Err(e) => {
            return (
                ToolStatus::Error,
                format!("Не удалось открыть файл {}: {e}", path.display()),
            )
        }
    };
    if meta.is_dir() {
        return (
            ToolStatus::Error,
            format!(
                "Это папка, а не файл: {}. Используйте list_dir.",
                path.display()
            ),
        );
    }
    if meta.len() > MAX_READ_FILE_BYTES {
        return (
            ToolStatus::Error,
            format!(
                "Файл слишком большой ({}). Максимум {}.",
                human_size(meta.len()),
                human_size(MAX_READ_FILE_BYTES)
            ),
        );
    }
    let bytes = match fs::read(&path) {
        Ok(b) => b,
        Err(e) => {
            return (
                ToolStatus::Error,
                format!("Не удалось прочитать {}: {e}", path.display()),
            )
        }
    };
    if bytes.iter().take(4096).any(|&b| b == 0) {
        return (
            ToolStatus::Error,
            format!("Похоже, это бинарный файл: {}", path.display()),
        );
    }
    let text = decode_output(&bytes);
    (ToolStatus::Ok, cap_chars(&text, MAX_TOOL_UI_CHARS))
}

fn write_file(args: &Value, base: &Path) -> (ToolStatus, String) {
    let Some(raw_path) = path_of(args) else {
        return (ToolStatus::Error, "Не указан путь к файлу.".to_owned());
    };
    let Some(content) = content_of(args) else {
        return (
            ToolStatus::Error,
            "Не указан параметр content (содержимое файла).".to_owned(),
        );
    };
    let path = resolve_path(&raw_path, base);
    if path.is_dir() {
        return (ToolStatus::Error, format!("Это папка: {}", path.display()));
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            if let Err(e) = fs::create_dir_all(parent) {
                return (
                    ToolStatus::Error,
                    format!("Не удалось создать папку {}: {e}", parent.display()),
                );
            }
        }
    }
    match fs::write(&path, content.as_bytes()) {
        Ok(_) => (
            ToolStatus::Ok,
            format!(
                "Файл сохранён: {} ({} байт)",
                path.display(),
                content.len()
            ),
        ),
        Err(e) => (
            ToolStatus::Error,
            format!("Не удалось записать {}: {e}", path.display()),
        ),
    }
}

fn list_dir(raw_path: &str, base: &Path) -> (ToolStatus, String) {
    let path = resolve_path(raw_path, base);
    let rd = match fs::read_dir(&path) {
        Ok(r) => r,
        Err(e) => {
            return (
                ToolStatus::Error,
                format!("Не удалось прочитать папку {}: {e}", path.display()),
            )
        }
    };
    let mut dirs: Vec<String> = Vec::new();
    let mut files: Vec<(String, u64)> = Vec::new();
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        match entry.metadata() {
            Ok(m) if m.is_dir() => dirs.push(name),
            Ok(m) => files.push((name, m.len())),
            Err(_) => files.push((name, 0)),
        }
    }
    dirs.sort_by_key(|s| s.to_lowercase());
    files.sort_by_key(|(s, _)| s.to_lowercase());
    let total = dirs.len() + files.len();
    let mut lines = vec![format!(
        "Папка: {} (папок: {}, файлов: {})",
        path.display(),
        dirs.len(),
        files.len()
    )];
    let mut shown = 0usize;
    for d in &dirs {
        if shown >= 200 {
            break;
        }
        lines.push(format!("[DIR ] {d}"));
        shown += 1;
    }
    for (n, s) in &files {
        if shown >= 200 {
            break;
        }
        lines.push(format!("[FILE] {n}  ({})", human_size(*s)));
        shown += 1;
    }
    if total > shown {
        lines.push(format!("… показаны первые {shown} из {total}"));
    }
    (ToolStatus::Ok, cap_chars(&lines.join("\n"), MAX_TOOL_UI_CHARS))
}

fn env_user() -> String {
    #[cfg(windows)]
    {
        std::env::var("USERNAME").unwrap_or_else(|_| "?".into())
    }
    #[cfg(not(windows))]
    {
        std::env::var("USER")
            .or_else(|_| std::env::var("LOGNAME"))
            .unwrap_or_else(|_| "?".into())
    }
}

fn env_host() -> String {
    #[cfg(windows)]
    {
        std::env::var("COMPUTERNAME").unwrap_or_else(|_| "?".into())
    }
    #[cfg(not(windows))]
    {
        fs::read_to_string("/etc/hostname")
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .or_else(|| std::env::var("HOSTNAME").ok())
            .unwrap_or_else(|| "?".into())
    }
}

fn system_info(base: &Path) -> (ToolStatus, String) {
    let mut lines = Vec::new();
    lines.push(format!("Пользователь: {}", env_user()));
    lines.push(format!("Компьютер: {}", env_host()));
    lines.push(format!(
        "Архитектура: {} ({})",
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
    lines.push(format!("Домашняя папка: {}", base.display()));
    lines.push(format!("Рабочий стол: {}", desktop_dir().display()));
    if let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) {
        lines.push(format!("Unix time: {}", now.as_secs()));
    }
    #[cfg(windows)]
    {
        let ps = r#"[Console]::OutputEncoding=[System.Text.UTF8Encoding]::new($false); $os = Get-CimInstance Win32_OperatingSystem; "Версия ОС: $($os.Caption) $($os.Version)"; "ОЗУ: {0:N1} ГБ всего, {1:N1} ГБ свободно" -f ($os.TotalVisibleMemorySize/1MB), ($os.FreePhysicalMemory/1MB); Get-PSDrive -PSProvider FileSystem | Where-Object { $_.Used -ne $null } | ForEach-Object { "Диск {0}: свободно {1:N1} ГБ из {2:N1} ГБ" -f $_.Name, ($_.Free/1GB), (($_.Used+$_.Free)/1GB) }"#;
        let (_, out) = exec_command(ps, base, Duration::from_secs(25));
        if !out.trim().is_empty() {
            lines.push(out);
        }
    }
    #[cfg(not(windows))]
    {
        let sh = r#"( . /etc/os-release 2>/dev/null && echo "ОС: $PRETTY_NAME" ); echo "Ядро: $(uname -sr)"; if command -v free >/dev/null 2>&1; then free -h 2>/dev/null | awk 'NR==2{print "ОЗУ: всего "$2", доступно "$7}'; fi; df -h -x tmpfs -x devtmpfs -x overlay -x squashfs 2>/dev/null | awk 'NR>1{print "Диск "$1" ("$6"): свободно "$4" из "$2}' | head -n 8"#;
        let (_, out) = exec_command(sh, base, Duration::from_secs(25));
        if !out.trim().is_empty() {
            lines.push(out);
        }
    }
    (ToolStatus::Ok, cap_chars(&lines.join("\n"), MAX_TOOL_UI_CHARS))
}

fn open_target(raw: &str, base: &Path) -> (ToolStatus, String) {
    let t = raw.trim().trim_matches('"');
    if t.is_empty() {
        return (ToolStatus::Error, "Пустая цель.".to_owned());
    }
    let lower = t.to_lowercase();
    let is_url = lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("mailto:");
    let target = if is_url {
        t.to_owned()
    } else {
        let p = resolve_path(t, base);
        if p.exists() {
            p.to_string_lossy().to_string()
        } else {
            t.to_owned()
        }
    };
    #[cfg(windows)]
    let spawned = {
        let mut cmd = hidden_command("cmd.exe");
        cmd.args(["/C", "start", "", &target]);
        cmd.spawn()
    };
    #[cfg(not(windows))]
    let spawned = {
        let mut cmd = hidden_command("xdg-open");
        cmd.arg(&target)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        cmd.spawn()
    };
    match spawned {
        Ok(_) => (ToolStatus::Ok, format!("Открыто: {target}")),
        Err(e) => (ToolStatus::Error, format!("Не удалось открыть {target}: {e}")),
    }
}

fn timeout_of(args: &Value) -> u64 {
    args.get("timeout_sec")
        .or_else(|| args.get("timeout"))
        .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())))
        .unwrap_or(60)
        .clamp(1, 600)
}

/// Выполняет инструмент. Возвращает статус и текстовый вывод.
pub fn execute(name: &str, args: &Value, base: &Path) -> (ToolStatus, String) {
    match name {
        "run_command" => match command_of(args) {
            Some(cmd) => exec_command(&cmd, base, Duration::from_secs(timeout_of(args))),
            None => (
                ToolStatus::Error,
                format!(
                    "Не указан параметр command с командой {}.",
                    shell_label()
                ),
            ),
        },
        "read_file" => match path_of(args) {
            Some(p) => read_file(&p, base),
            None => (ToolStatus::Error, "Не указан путь к файлу.".to_owned()),
        },
        "write_file" => write_file(args, base),
        "list_dir" => list_dir(&path_of(args).unwrap_or_else(|| ".".to_owned()), base),
        "system_info" => system_info(base),
        "open" => match target_of(args) {
            Some(t) => open_target(&t, base),
            None => (ToolStatus::Error, "Не указано, что открыть.".to_owned()),
        },
        other => (
            ToolStatus::Error,
            format!("Неизвестный инструмент: {other}"),
        ),
    }
}

// ---------- Сообщения для модели ----------

pub fn feedback_message(name: &str, summary: &str, status: ToolStatus, output: &str) -> String {
    let status_line = match status {
        ToolStatus::Ok => "успешно",
        ToolStatus::Denied => "отклонено пользователем",
        ToolStatus::Error => "ошибка",
        ToolStatus::Pending => "не выполнено",
    };
    let body = if status == ToolStatus::Denied {
        "Пользователь отклонил вызов инструмента. Не повторяй этот вызов; предложи другой способ или спроси пользователя.".to_owned()
    } else {
        cap_chars(output.trim(), MAX_TOOL_LLM_CHARS)
    };
    let short_summary = cap_chars(summary.trim(), 200).replace('\n', " ");
    let header = if name == "system_info" {
        "[Результат инструмента: system_info]".to_owned()
    } else {
        format!("[Результат инструмента: {name} | {short_summary}]")
    };
    format!("{header}\nСтатус: {status_line}\n{body}")
}

/// Системный промпт для запроса к Atlas API (передаётся в поле `system`).
pub fn system_prompt(agent_enabled: bool, base: &Path) -> String {
    let user = env_user();
    let host = env_host();
    let os_name = if cfg!(windows) { "Windows" } else { "Linux" };
    let mut p = String::new();
    p.push_str(&format!(
        "Ты — Atlas, локальный ИИ-агент на компьютере пользователя ({os_name}). Отвечай кратко, по делу и понятно.\n\n"
    ));
    p.push_str("ЯЗЫК: всегда отвечай на языке последнего сообщения пользователя. Если пользователь пишет по-русски — отвечай ТОЛЬКО на русском. Никогда не отвечай на китайском языке, даже коротко.\n\n");
    if agent_enabled {
        p.push_str("У тебя есть инструменты для работы с этим компьютером. Вызывай их, когда нужны реальные данные или действия (файлы, команды, система, открыть что-либо).\n\n");
        p.push_str("ИНСТРУМЕНТЫ:\n");
        if cfg!(windows) {
            p.push_str("- run_command: выполнить команду Windows PowerShell (неинтерактивную, завершающуюся саму). args: {\"command\": \"...\"}\n");
        } else {
            p.push_str("- run_command: выполнить команду bash (Linux, неинтерактивную, завершающуюся саму). args: {\"command\": \"...\"}\n");
        }
        p.push_str("- list_dir: список файлов и папок. args: {\"path\": \"...\"}\n");
        p.push_str("- read_file: прочитать текстовый файл. args: {\"path\": \"...\"}\n");
        p.push_str("- write_file: создать или перезаписать текстовый файл. args: {\"path\": \"...\", \"content\": \"...\"}\n");
        p.push_str("- system_info: сведения о системе (ОС, память, диски, папки). args: {}\n");
        p.push_str("- open: открыть файл, папку, ссылку или программу. args: {\"target\": \"...\"}\n\n");
        if cfg!(windows) {
            p.push_str("ФОРМАТ ВЫЗОВА — блок кода с меткой tool и JSON внутри:\n```tool\n{\"tool\": \"run_command\", \"args\": {\"command\": \"Get-ChildItem\"}}\n```\n\n");
        } else {
            p.push_str("ФОРМАТ ВЫЗОВА — блок кода с меткой tool и JSON внутри:\n```tool\n{\"tool\": \"run_command\", \"args\": {\"command\": \"ls -la\"}}\n```\n\n");
        }
        p.push_str("ПРАВИЛА:\n1. В одном ответе вызывай только один инструмент. Перед блоком коротко напиши, что делаешь.\n2. После вызова остановись и жди: клиент пришлёт сообщение «[Результат инструмента ...]» с выводом.\n3. Не выдумывай результат — опирайся только на вывод инструмента.\n4. Если инструмент не нужен (обычный вопрос, объяснение, пример кода) — просто ответь текстом БЕЗ блока tool.\n5. Команды не должны требовать ввода (никаких notepad, pause, Read-Host; на Linux — vim, nano, less, top). Для открытия программ используй open.\n6. Пути указывай абсолютные или относительные от рабочей папки.\n7. Пользователь может отклонить вызов — тогда вежливо сообщи об этом и не повторяй вызов.\n\n");
        p.push_str(&format!(
            "ОКРУЖЕНИЕ: пользователь {user}, компьютер {host}, рабочая папка {base}, рабочий стол {desktop}.\n",
            base = base.display(),
            desktop = desktop_dir().display()
        ));
    } else {
        p.push_str("Доступ к инструментам и компьютеру пользователя сейчас отключён. Не выводи блоки tool — просто отвечай текстом.\n");
    }
    p
}
