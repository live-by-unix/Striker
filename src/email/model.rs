use crate::utils::EmailAddress;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id: String,
    pub account_id: String,
    pub mailbox_id: String,
    pub uid: Option<u32>,
    pub message_id: Option<String>,
    pub thread_id: Option<String>,
    pub subject: String,
    pub from: EmailAddress,
    pub to: Vec<EmailAddress>,
    pub cc: Vec<EmailAddress>,
    pub bcc: Vec<EmailAddress>,
    pub reply_to: Vec<EmailAddress>,
    pub date: Option<DateTime<Utc>>,
    pub snippet: String,
    pub has_attachments: bool,
    pub is_read: bool,
    pub is_starred: bool,
    pub is_draft: bool,
    pub is_answered: bool,
    pub flags: Vec<String>,
    pub size: u64,
    pub body_text: Option<String>,
    pub body_html: Option<String>,
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttachmentMeta {
    pub id: Option<String>,
    pub filename: String,
    pub content_type: String,
    pub size: u64,
    pub content_id: Option<String>,
    pub is_inline: bool,
    pub stored_path: Option<String>,
    pub part_index: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mailbox {
    pub id: String,
    pub account_id: String,
    pub name: String,
    pub path: String,
    pub delimiter: String,
    pub attributes: Vec<String>,
    pub unread_count: u32,
    pub total_count: u32,
    pub uid_validity: Option<u64>,
    pub uid_next: Option<u64>,
    pub highest_mod_seq: Option<u64>,
    pub role: Option<String>,
    pub parent_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub email: String,
    pub display_name: String,
    pub protocol: String,
    pub incoming_host: String,
    pub incoming_port: u16,
    pub incoming_tls: String,
    pub outgoing_host: String,
    pub outgoing_port: u16,
    pub outgoing_tls: String,
    pub username: String,
    pub auth_method: String,
    pub oauth_provider: Option<String>,
    pub enabled: bool,
    pub sync_interval_secs: u64,
    pub created_at: String,
    pub last_sync_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Identity {
    pub id: String,
    pub account_id: String,
    pub name: String,
    pub email: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Draft {
    pub id: String,
    pub account_id: String,
    pub identity_id: Option<String>,
    pub to: Vec<EmailAddress>,
    pub cc: Vec<EmailAddress>,
    pub bcc: Vec<EmailAddress>,
    pub subject: String,
    pub body_text: String,
    pub body_html: Option<String>,
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
    pub attachments: Vec<DraftAttachment>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DraftAttachment {
    pub filename: String,
    pub path: String,
    pub content_type: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutgoingMessage {
    pub to: Vec<EmailAddress>,
    pub cc: Vec<EmailAddress>,
    pub bcc: Vec<EmailAddress>,
    pub subject: String,
    pub body_text: String,
    pub body_html: Option<String>,
    pub attachments: Vec<DraftAttachment>,
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Contact {
    pub id: String,
    pub name: String,
    pub email: String,
    pub source: String,
    pub account_id: Option<String>,
    pub last_seen_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub message_id: String,
    pub account_id: String,
    pub mailbox_id: String,
    pub subject: String,
    pub from: String,
    pub snippet: String,
    pub date: Option<DateTime<Utc>>,
    pub rank: f64,
}

impl Message {
    pub fn display_date(&self) -> String {
        crate::utils::time::format_display(&self.date)
    }

    pub fn sender_display(&self) -> String {
        if self.from.name.is_empty() {
            self.from.email.clone()
        } else {
            format!("{} <{}>", self.from.name, self.from.email)
        }
    }
}

pub fn snippet_of(text: &str, max: usize) -> String {
    let collapsed: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.len() <= max {
        collapsed
    } else {
        let mut end = max;
        while !collapsed.is_char_boundary(end) {
            end -= 1;
        }
        format!("{}…", &collapsed[..end])
    }
}

pub fn strip_html_basic(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    let mut tag_buf = String::new();
    for c in html.chars() {
        match c {
            '<' => {
                in_tag = true;
                tag_buf.clear();
            }
            '>' if in_tag => {
                in_tag = false;
                let t = tag_buf.trim().to_lowercase();
                if t.starts_with("br")
                    || t.starts_with("/p")
                    || t.starts_with("/div")
                    || t.starts_with("/li")
                {
                    out.push(' ');
                }
            }
            _ if in_tag => tag_buf.push(c),
            _ => out.push(c),
        }
    }
    html_escape::decode_html_entities(&out).into_owned()
}

/// Derive a stable conversation/thread id from In-Reply-To/References headers.
pub fn derive_thread_id(
    message_id: Option<&str>,
    in_reply_to: Option<&str>,
    references: &[String],
) -> String {
    if let Some(first) = references.first() {
        return normalize_msgid(first);
    }
    if let Some(ir) = in_reply_to {
        return normalize_msgid(ir);
    }
    message_id.map(normalize_msgid).unwrap_or_default()
}

pub fn normalize_msgid(id: &str) -> String {
    id.trim()
        .trim_start_matches('<')
        .trim_end_matches('>')
        .to_string()
}
