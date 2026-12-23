use crate::database::repo;
use crate::email::model::SearchHit;
use crate::utils::Result;
use sqlx::SqlitePool;

/// Parse a user search string into (fts_query, filters).
/// Supports `from:`, `to:`, `subject:`, `has:attachment`, `is:unread`, `is:read`,
/// `is:starred`, `before:`, `after:`, `account:`.
#[derive(Debug, Default)]
pub struct SearchQuery {
    pub text: String,
    pub from: Option<String>,
    pub to: Option<String>,
    pub subject: Option<String>,
    pub has_attachment: Option<bool>,
    pub is_unread: Option<bool>,
    pub is_starred: Option<bool>,
    pub before: Option<String>,
    pub after: Option<String>,
    pub account_id: Option<String>,
}

pub fn parse(query: &str) -> SearchQuery {
    let mut q = SearchQuery::default();
    let mut text_terms = Vec::new();
    for tok in query.split_whitespace() {
        if let Some((k, v)) = tok.split_once(':') {
            match k.to_lowercase().as_str() {
                "from" => q.from = Some(v.to_string()),
                "to" | "cc" => q.to = Some(v.to_string()),
                "subject" => q.subject = Some(v.to_string()),
                "has" => q.has_attachment = Some(v == "attachment" || v == "attachments"),
                "is" => match v {
                    "unread" => q.is_unread = Some(true),
                    "read" => q.is_unread = Some(false),
                    "starred" => q.is_starred = Some(true),
                    _ => {}
                },
                "before" => q.before = Some(v.to_string()),
                "after" => q.after = Some(v.to_string()),
                "account" => q.account_id = Some(v.to_string()),
                _ => text_terms.push(tok.to_string()),
            }
        } else {
            text_terms.push(tok.to_string());
        }
    }
    q.text = text_terms.join(" ");
    q
}

/// Execute a search. Combines FTS (when text present) with SQL filters.
pub async fn search(pool: &SqlitePool, query: &str, limit: i64) -> Result<Vec<SearchHit>> {
    let q = parse(query);

    // If there is FTS text, start from FTS results; otherwise list recent and filter.
    let mut hits = if q.text.is_empty() {
        // No text: return recent messages matching filters via a broad query.
        recent_filtered(pool, &q, limit * 4).await?
    } else {
        repo::search(pool, &q.text, limit * 4).await?
    };

    // Apply structured filters.
    hits.retain(|h| {
        if let Some(f) = &q.from {
            if !h.from.to_lowercase().contains(&f.to_lowercase()) {
                return false;
            }
        }
        if let Some(acc) = &q.account_id {
            if &h.account_id != acc {
                return false;
            }
        }
        true
    });

    // Secondary filters requiring DB lookups.
    if q.to.is_some()
        || q.subject.is_some()
        || q.has_attachment.is_some()
        || q.is_unread.is_some()
        || q.is_starred.is_some()
        || q.before.is_some()
        || q.after.is_some()
    {
        let mut kept = Vec::new();
        for h in hits {
            if let Ok(m) = repo::get_message(pool, &h.message_id).await {
                if let Some(t) = &q.to {
                    let hay = format!(
                        "{} {}",
                        m.to.iter()
                            .chain(m.cc.iter())
                            .map(|a| a.display())
                            .collect::<Vec<_>>()
                            .join(" "),
                        m.bcc
                            .iter()
                            .map(|a| a.display())
                            .collect::<Vec<_>>()
                            .join(" ")
                    );
                    if !hay.to_lowercase().contains(&t.to_lowercase()) {
                        continue;
                    }
                }
                if let Some(s) = &q.subject {
                    if !m.subject.to_lowercase().contains(&s.to_lowercase()) {
                        continue;
                    }
                }
                if let Some(ha) = q.has_attachment {
                    if m.has_attachments != ha {
                        continue;
                    }
                }
                if let Some(unread) = q.is_unread {
                    if m.is_read == unread {
                        continue;
                    }
                }
                if let Some(starred) = q.is_starred {
                    if m.is_starred != starred {
                        continue;
                    }
                }
                if let Some(b) = &q.before {
                    if let (Some(d), Ok(limit_d)) =
                        (m.date, chrono::DateTime::parse_from_rfc3339(b))
                    {
                        if d > limit_d.with_timezone(&chrono::Utc) {
                            continue;
                        }
                    }
                }
                if let Some(a) = &q.after {
                    if let (Some(d), Ok(limit_d)) =
                        (m.date, chrono::DateTime::parse_from_rfc3339(a))
                    {
                        if d < limit_d.with_timezone(&chrono::Utc) {
                            continue;
                        }
                    }
                }
                kept.push(h);
            }
        }
        hits = kept;
    }

    hits.truncate(limit as usize);
    Ok(hits)
}

async fn recent_filtered(
    pool: &SqlitePool,
    _q: &SearchQuery,
    limit: i64,
) -> Result<Vec<SearchHit>> {
    // Simple approach: pull recent messages across all mailboxes and map to hits.
    let rows = sqlx::query(
        "SELECT id, account_id, mailbox_id, subject, from_name, from_email, snippet, date
         FROM messages WHERE deleted_locally=0 ORDER BY date DESC LIMIT ?",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;
    use sqlx::Row;
    Ok(rows
        .iter()
        .map(|r| {
            let n: String = r.get("from_name");
            let e: String = r.get("from_email");
            SearchHit {
                message_id: r.get("id"),
                account_id: r.get("account_id"),
                mailbox_id: r.get("mailbox_id"),
                subject: r.get("subject"),
                from: if n.is_empty() {
                    e
                } else {
                    format!("{} <{}>", n, e)
                },
                snippet: r.get("snippet"),
                date: crate::utils::parse_dt(&r.get::<Option<String>, _>("date")),
                rank: 0.0,
            }
        })
        .collect())
}
