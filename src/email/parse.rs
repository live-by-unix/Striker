use crate::email::model::{
    derive_thread_id, snippet_of, strip_html_basic, AttachmentMeta, Message,
};
use crate::utils::EmailAddress;
use chrono::{DateTime, Utc};
use mail_parser::{Address as MpAddress, MessageParser, MimeHeaders};

/// Parsed representation of a raw RFC 5322 message plus attachment metadata.
pub struct ParsedMessage {
    pub message: Message,
    pub attachments: Vec<ParsedAttachment>,
    /// Raw message bytes (kept for threading/debugging).
    pub raw: Vec<u8>,
}

pub struct ParsedAttachment {
    pub meta: AttachmentMeta,
    /// Decoded attachment bytes.
    pub body: Vec<u8>,
}

fn addr_iter<'a>(addr: Option<&'a MpAddress<'a>>) -> Box<dyn Iterator<Item = EmailAddress> + 'a> {
    match addr {
        Some(a) => Box::new(a.iter().map(|ad| {
            EmailAddress::new(
                ad.name.as_deref().unwrap_or_default(),
                ad.address.as_deref().unwrap_or_default(),
            )
        })),
        None => Box::new(std::iter::empty()),
    }
}

fn addr_list(addr: Option<&MpAddress>) -> Vec<EmailAddress> {
    addr_iter(addr).filter(|a| !a.email.is_empty()).collect()
}

impl Default for EmailAddress {
    fn default() -> Self {
        EmailAddress::new("", "")
    }
}

fn content_type_string(part: &mail_parser::MessagePart) -> String {
    match part.content_type() {
        Some(ct) => match &ct.c_subtype {
            Some(st) => format!("{}/{}", ct.c_type, st),
            None => ct.c_type.to_string(),
        },
        None => "application/octet-stream".to_string(),
    }
}

/// Parse a raw RFC822 message into our model.
/// `uid`/`mailbox_id`/`account_id` are filled in by the caller context.
pub fn parse_message(
    raw: &[u8],
    account_id: &str,
    mailbox_id: &str,
    uid: Option<u32>,
) -> crate::utils::Result<ParsedMessage> {
    let parsed = MessageParser::default()
        .parse(raw)
        .ok_or_else(|| crate::utils::StrikerError::Other("failed to parse message".into()))?;

    let subject = parsed.subject().unwrap_or_default().to_string();
    let message_id = parsed.message_id().map(|s| s.to_string());
    let in_reply_to = parsed
        .in_reply_to()
        .as_text_list()
        .map(|l| {
            l.iter()
                .flat_map(|s| s.split_whitespace())
                .map(crate::email::model::normalize_msgid)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|s| !s.is_empty());
    let references: Vec<String> = parsed
        .references()
        .as_text_list()
        .map(|l| {
            l.iter()
                .flat_map(|s| s.split_whitespace())
                .map(crate::email::model::normalize_msgid)
                .collect()
        })
        .unwrap_or_default();

    let from = addr_iter(parsed.from())
        .find(|a| !a.email.is_empty())
        .unwrap_or_default();
    let to = addr_list(parsed.to());
    let cc = addr_list(parsed.cc());
    let bcc = addr_list(parsed.bcc());
    let reply_to = addr_list(parsed.reply_to());

    let date: Option<DateTime<Utc>> = parsed
        .date()
        .map(|d| DateTime::from_timestamp(d.to_timestamp(), 0).unwrap_or_else(Utc::now));

    // Prefer plain text; fall back to stripped HTML.
    let mut body_text = parsed.body_text(0).map(|t| t.to_string());
    let body_html = parsed.body_html(0).map(|t| t.to_string());

    if body_text.is_none() {
        if let Some(html) = &body_html {
            body_text = Some(strip_html_basic(html));
        }
    }

    let snippet_source = body_text.clone().unwrap_or_default();
    let snippet = snippet_of(&snippet_source, 200);

    // Collect attachments via the parser's attachment iterator.
    let mut attachments = Vec::new();
    for att in parsed.attachments() {
        let body = att.contents().to_vec();
        let filename = att
            .attachment_name()
            .map(|s| s.to_string())
            .unwrap_or_else(|| "attachment".to_string());
        let content_type = content_type_string(att);
        let content_id = att.content_id().map(|s| s.to_string());
        let is_inline = att
            .content_disposition()
            .map(|cd| cd.is_inline())
            .unwrap_or(false);
        attachments.push(ParsedAttachment {
            meta: AttachmentMeta {
                id: None,
                filename,
                content_type,
                size: body.len() as u64,
                content_id,
                is_inline,
                stored_path: None,
                part_index: attachments.len(),
            },
            body,
        });
    }

    let has_attachments = !attachments.is_empty();
    // RFC822 carries no flags; the sync layer overlays IMAP/JMAP flags.
    let flags: Vec<String> = Vec::new();

    let thread_id = derive_thread_id(message_id.as_deref(), in_reply_to.as_deref(), &references);
    let thread_id = if thread_id.is_empty() {
        message_id.clone().unwrap_or_default()
    } else {
        thread_id
    };

    let msg = Message {
        id: uuid::Uuid::new_v4().to_string(),
        account_id: account_id.to_string(),
        mailbox_id: mailbox_id.to_string(),
        uid,
        message_id,
        thread_id: if thread_id.is_empty() {
            None
        } else {
            Some(thread_id)
        },
        subject,
        from,
        to,
        cc,
        bcc,
        reply_to,
        date,
        snippet,
        has_attachments,
        is_read: false,
        is_starred: false,
        is_draft: false,
        is_answered: false,
        flags,
        size: raw.len() as u64,
        body_text,
        body_html,
        in_reply_to,
        references,
    };

    Ok(ParsedMessage {
        message: msg,
        attachments,
        raw: raw.to_vec(),
    })
}

/// Generate a Message-ID header value.
pub fn new_message_id(domain: &str) -> String {
    format!("<{}@{}>", uuid::Uuid::new_v4(), domain)
}

/// Build plain-text snippet for list view from parsed message (used by DB layer).
pub fn body_to_search_text(msg: &Message) -> String {
    let mut s = String::new();
    s.push_str(&msg.subject);
    s.push(' ');
    s.push_str(&msg.from.display());
    s.push(' ');
    for a in msg.to.iter().chain(msg.cc.iter()) {
        s.push_str(&a.display());
        s.push(' ');
    }
    if let Some(b) = &msg.body_text {
        s.push_str(b);
    }
    s
}
