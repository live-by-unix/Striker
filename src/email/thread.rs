use crate::email::model::Message;
use std::collections::HashMap;

/// Group messages into conversations.
/// Returns a map thread_id -> messages sorted by date ascending.
pub fn thread_messages(messages: &[Message]) -> Vec<(String, Vec<Message>)> {
    let mut map: HashMap<String, Vec<Message>> = HashMap::new();
    for m in messages {
        let key = m.thread_id.clone().unwrap_or_else(|| m.id.clone());
        map.entry(key).or_default().push(m.clone());
    }
    let mut out: Vec<(String, Vec<Message>)> = map.into_iter().collect();
    for (_, msgs) in out.iter_mut() {
        msgs.sort_by_key(|m| m.date);
    }
    out.sort_by(|a, b| {
        let da = a.1.last().and_then(|m| m.date);
        let db = b.1.last().and_then(|m| m.date);
        db.cmp(&da)
    });
    out
}

/// Find the best thread_id for a new incoming message by matching
/// In-Reply-To/References against known message_ids in the DB.
/// Returns None when no parent is known.
pub fn match_parent_thread(
    in_reply_to: Option<&str>,
    references: &[String],
    known: &std::collections::HashSet<String>,
) -> Option<String> {
    if let Some(ir) = in_reply_to {
        let norm = crate::email::model::normalize_msgid(ir);
        if known.contains(&norm) {
            return Some(norm);
        }
    }
    for r in references {
        let norm = crate::email::model::normalize_msgid(r);
        if known.contains(&norm) {
            return Some(norm);
        }
    }
    None
}

pub fn thread_root_subject(subject: &str) -> String {
    let mut s = subject.trim().to_string();
    loop {
        let lower = s.to_lowercase();
        let stripped = if lower.starts_with("re:") {
            Some(s[3..].trim_start().to_string())
        } else if lower.starts_with("fwd:") {
            Some(s[4..].trim_start().to_string())
        } else if lower.starts_with("fw:") {
            Some(s[3..].trim_start().to_string())
        } else {
            None
        };
        match stripped {
            Some(rest) if rest != s => {
                s = rest;
            }
            _ => break,
        }
    }
    if s.is_empty() {
        "(no subject)".to_string()
    } else {
        s
    }
}
