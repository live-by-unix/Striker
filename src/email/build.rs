use crate::email::model::OutgoingMessage;
use crate::email::parse::new_message_id;
use crate::utils::{EmailAddress, Result, StrikerError};
use mail_builder::MessageBuilder;
use std::path::Path;

fn addr_arg(a: &EmailAddress) -> mail_builder::headers::address::Address<'static> {
    if a.name.is_empty() {
        a.email.clone().into()
    } else {
        (a.name.clone(), a.email.clone()).into()
    }
}

/// Build a raw RFC822 message from an OutgoingMessage.
/// `from` is the identity to send as. Returns the raw bytes.
pub fn build_message(from: &EmailAddress, msg: &OutgoingMessage, domain: &str) -> Result<Vec<u8>> {
    if msg.to.is_empty() && msg.cc.is_empty() && msg.bcc.is_empty() {
        return Err(StrikerError::InvalidInput(
            "message has no recipients".into(),
        ));
    }

    let mut builder = MessageBuilder::new()
        .from(addr_arg(from))
        .subject(msg.subject.clone())
        .message_id(new_message_id(domain));

    for a in &msg.to {
        builder = builder.to(addr_arg(a));
    }
    for a in &msg.cc {
        builder = builder.cc(addr_arg(a));
    }
    for a in &msg.bcc {
        builder = builder.bcc(addr_arg(a));
    }
    if let Some(ir) = &msg.in_reply_to {
        builder = builder.in_reply_to(ir.clone());
    }
    if !msg.references.is_empty() {
        builder = builder.references(msg.references.clone());
    }

    if !msg.body_text.is_empty() {
        builder = builder.text_body(msg.body_text.clone());
    }
    if let Some(html) = &msg.body_html {
        if !html.is_empty() {
            builder = builder.html_body(html.clone());
        }
    }

    for att in &msg.attachments {
        let path = Path::new(&att.path);
        let data = std::fs::read(path).map_err(|e| {
            StrikerError::Io(std::io::Error::new(
                e.kind(),
                format!("cannot read attachment {}: {}", att.filename, e),
            ))
        })?;
        builder = builder.attachment(att.content_type.clone(), att.filename.clone(), data);
    }

    let raw = builder
        .write_to_vec()
        .map_err(|e| StrikerError::Other(format!("failed to build message: {}", e)))?;
    Ok(raw)
}

/// Build a reply/forward-prefixed plain text body.
pub fn quote_body(
    original_from: &EmailAddress,
    original_date: Option<chrono::DateTime<chrono::Utc>>,
    original_text: &str,
) -> String {
    let date_str = original_date
        .map(|d| d.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default();
    format!(
        "\n\nOn {}, {} wrote:\n{}",
        date_str,
        original_from.display(),
        indent_quote(original_text)
    )
}

fn indent_quote(text: &str) -> String {
    text.lines()
        .map(|l| format!("> {}", l))
        .collect::<Vec<_>>()
        .join("\n")
}
