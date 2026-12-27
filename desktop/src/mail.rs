use serde::{Deserialize, Serialize};

#[derive(Clone, Debug)]
pub enum MailEvent {
    Inbox(Vec<MailMessage>),
    Sent,
    Error(String),
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct MailAccount {
    pub email: String,
    pub password: String,
    pub imap_host: String,
    pub imap_port: u16,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub display_name: String,
}

impl MailAccount {
    pub fn config_path() -> std::path::PathBuf {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return std::path::PathBuf::from(appdata).join("Atlas").join("mail_account.json");
        }
        if let Ok(home) = std::env::var("HOME") {
            return std::path::PathBuf::from(home).join(".config").join("atlas").join("mail_account.json");
        }
        std::path::PathBuf::from("mail_account.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Some(parent) = path.parent() { let _ = std::fs::create_dir_all(parent); }
        if let Ok(s) = serde_json::to_string_pretty(self) { let _ = std::fs::write(path, s); }
    }
}

#[derive(Clone, Debug, Default)]
pub struct MailMessage {
    pub uid: u32,
    pub from: String,
    pub subject: String,
    pub date: String,
    pub body: String,
    pub seen: bool,
}

#[derive(Clone, Debug, Default)]
pub struct MailState {
    pub account: MailAccount,
    pub inbox: Vec<MailMessage>,
    pub selected: Option<usize>,
    pub status: String,
    pub loading: bool,
    pub composing: bool,
    pub compose_to: String,
    pub compose_subject: String,
    pub compose_body: String,
    pub show_settings: bool,
}

fn decode_subject(raw: &str) -> String {
    // very small helper: return as-is (mailparse will handle most cases)
    raw.to_string()
}

pub fn fetch_inbox(account: &MailAccount, limit: usize) -> Result<Vec<MailMessage>, String> {
    let host = account.imap_host.trim();
    let port = if account.imap_port == 0 { 993 } else { account.imap_port };
    let email = account.email.trim();
    let pass = account.password.trim();
    if host.is_empty() || email.is_empty() || pass.is_empty() {
        return Err("Заполните IMAP-хост, email и пароль".to_owned());
    }

    let tls = native_tls::TlsConnector::builder()
        .build()
        .map_err(|e| format!("TLS: {e}"))?;
    let client = imap::connect((host, port), host, &tls)
        .map_err(|e| format!("IMAP connect: {e}"))?;
    let mut session = client
        .login(email, pass)
        .map_err(|(e, _)| format!("IMAP login: {e}"))?;

    session.select("INBOX").map_err(|e| format!("INBOX: {e}"))?;

    // get latest UIDs
    let uids = session.uid_search("ALL").map_err(|e| format!("SEARCH: {e}"))?;
    let mut uid_vec: Vec<u32> = uids.into_iter().collect();
    uid_vec.sort();
    let take = limit.min(uid_vec.len());
    let tail: Vec<u32> = uid_vec[uid_vec.len().saturating_sub(take)..].to_vec();
    if tail.is_empty() {
        let _ = session.logout();
        return Ok(Vec::new());
    }
    let set = tail.iter().map(|u| u.to_string()).collect::<Vec<_>>().join(",");
    let fetches = session
        .uid_fetch(&set, "(UID FLAGS RFC822.HEADER RFC822.TEXT)")
        .map_err(|e| format!("FETCH: {e}"))?;

    let mut out: Vec<MailMessage> = Vec::new();
    for f in fetches.iter() {
        let uid = f.uid.unwrap_or(0);
        let seen = f.flags().iter().any(|fl| matches!(fl, imap::types::Flag::Seen));
        let header_bytes = f.header().unwrap_or(b"");
        let body_bytes = f.text().unwrap_or(b"");
        let (from, subject, date) = parse_headers(header_bytes);
        let body = parse_body(body_bytes, header_bytes);
        out.push(MailMessage { uid, from, subject, date, body, seen });
    }
    out.sort_by(|a, b| b.uid.cmp(&a.uid));
    let _ = session.logout();
    Ok(out)
}

fn parse_headers(raw: &[u8]) -> (String, String, String) {
    let parsed = mailparse::parse_headers(raw).ok();
    if let Some((headers, _)) = parsed {
        let mut from = String::new();
        let mut subject = String::new();
        let mut date = String::new();
        for h in headers.iter() {
            let name = h.get_key().to_lowercase();
            let val = h.get_value();
            match name.as_str() {
                "from" => from = val,
                "subject" => subject = decode_subject(&val),
                "date" => date = val,
                _ => {}
            }
        }
        return (from, subject, date);
    }
    (String::new(), String::new(), String::new())
}

fn parse_body(body_bytes: &[u8], header_bytes: &[u8]) -> String {
    // Try to parse as a full message using headers + body
    let mut full = Vec::new();
    full.extend_from_slice(header_bytes);
    if !full.ends_with(b"\r\n\r\n") && !full.ends_with(b"\n\n") {
        full.extend_from_slice(b"\r\n");
    }
    full.extend_from_slice(body_bytes);

    if let Ok(parsed) = mailparse::parse_mail(&full) {
        return extract_text(&parsed);
    }
    // fallback: plain utf8 lossy
    let s = String::from_utf8_lossy(body_bytes).to_string();
    s.chars().take(8000).collect()
}

fn extract_text(mail: &mailparse::ParsedMail) -> String {
    if mail.subparts.is_empty() {
        let ctype = mail.ctype.mimetype.to_lowercase();
        if ctype == "text/plain" || ctype.starts_with("text/") {
            if let Ok(body) = mail.get_body() {
                return body.chars().take(8000).collect();
            }
        }
        if ctype == "text/html" {
            if let Ok(body) = mail.get_body() {
                return html_to_text(&body).chars().take(8000).collect();
            }
        }
        return String::new();
    }
    // prefer text/plain
    for p in &mail.subparts {
        let ctype = p.ctype.mimetype.to_lowercase();
        if ctype == "text/plain" {
            let t = extract_text(p);
            if !t.trim().is_empty() { return t; }
        }
    }
    for p in &mail.subparts {
        let t = extract_text(p);
        if !t.trim().is_empty() { return t; }
    }
    String::new()
}

fn html_to_text(html: &str) -> String {
    // very small sanitizer: strip tags
    let mut out = String::new();
    let mut in_tag = false;
    let mut last_space = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => { in_tag = false; if !last_space { out.push(' '); last_space = true; } }
            _ if !in_tag => {
                let c = if ch == '\n' || ch == '\r' || ch == '\t' { ' ' } else { ch };
                if c == ' ' {
                    if !last_space { out.push(' '); last_space = true; }
                } else {
                    out.push(c);
                    last_space = false;
                }
            }
            _ => {}
        }
    }
    out.trim().to_string()
}

pub fn send_mail(account: &MailAccount, to: &str, subject: &str, body: &str) -> Result<(), String> {
    use lettre::message::header::ContentType;
    use lettre::transport::smtp::authentication::Credentials;
    use lettre::{Message, SmtpTransport, Transport};

    let host = account.smtp_host.trim();
    let port = if account.smtp_port == 0 { 587 } else { account.smtp_port };
    let email = account.email.trim();
    let pass = account.password.trim();
    if host.is_empty() || email.is_empty() || pass.is_empty() {
        return Err("Заполните SMTP-хост, email и пароль".to_owned());
    }
    let from_name = if account.display_name.trim().is_empty() { email.to_owned() } else { account.display_name.trim().to_owned() };
    let from = format!("{} <{}>", from_name, email).parse().map_err(|e| format!("From: {e}"))?;
    let to_mailbox = to.trim().parse().map_err(|e| format!("To: {e}"))?;

    let email_msg = Message::builder()
        .from(from)
        .to(to_mailbox)
        .subject(subject)
        .header(ContentType::TEXT_PLAIN)
        .body(body.to_owned())
        .map_err(|e| format!("Message: {e}"))?;

    let creds = Credentials::new(email.to_owned(), pass.to_owned());
    let mailer = SmtpTransport::relay(host)
        .map_err(|e| format!("SMTP: {e}"))?
        .port(port)
        .credentials(creds)
        .build();

    mailer.send(&email_msg).map_err(|e| format!("Send: {e}"))?;
    Ok(())
}
