use crate::email::model::{Mailbox, Message};
use crate::utils::{now_rfc3339, parse_dt, EmailAddress, Result, StrikerError};
use serde_json::{json, Value};
use std::collections::HashMap;

/// A JMAP session discovered from /.well-known/jmap.
pub struct JmapSession {
    pub api_url: String,
    pub upload_url: String,
    pub download_url: String,
    pub primary_accounts: HashMap<String, String>, // capability -> account id
    pub username: Option<String>,
    pub state: Option<String>,
}

#[derive(Debug, Clone)]
pub struct JmapCredentials {
    pub access_token: String,
}

fn client() -> reqwest::Client {
    reqwest::Client::new()
}

/// Discover the JMAP session for a server (e.g. https://jmap.fastmail.com/).
/// `server_url` may be the API root; we try `/.well-known/jmap` under its origin
/// and also treat the URL itself as a session resource.
pub async fn discover(server_url: &str, bearer: Option<&str>) -> Result<JmapSession> {
    let base = server_url.trim_end_matches('/');
    // Candidate session URLs.
    let origin = origin_of(base);
    let candidates = vec![
        format!("{}/.well-known/jmap", origin),
        format!("{}/jmap/session", origin),
        base.to_string(),
    ];

    for url in candidates {
        let mut req = client().get(&url);
        if let Some(t) = bearer {
            req = req.bearer_auth(t);
        }
        if let Ok(resp) = req.send().await {
            if resp.status().is_success() {
                if let Ok(json) = resp.json::<Value>().await {
                    if let Some(session) = parse_session(&json) {
                        return Ok(session);
                    }
                }
            }
        }
    }
    Err(StrikerError::Jmap(format!(
        "could not discover JMAP session at {}",
        server_url
    )))
}

fn origin_of(url: &str) -> String {
    if let Ok(u) = url::Url::parse(url) {
        format!("{}://{}", u.scheme(), u.host_str().unwrap_or(""))
    } else {
        url.trim_end_matches('/').to_string()
    }
}

fn parse_session(json: &Value) -> Option<JmapSession> {
    let api_url = json["apiUrl"].as_str()?.to_string();
    let accounts = json["accounts"].as_object()?;
    let mut primary = HashMap::new();
    let mut username = None;
    for (id, acc) in accounts {
        if acc["isPrimary"].as_bool().unwrap_or(false) {
            username = acc["name"].as_str().map(|s| s.to_string());
            if let Some(caps) = acc["capabilities"].as_object() {
                for cap in caps.keys() {
                    primary.insert(cap.clone(), id.clone());
                }
            }
        }
    }
    Some(JmapSession {
        api_url,
        upload_url: json["uploadUrl"].as_str().unwrap_or("").to_string(),
        download_url: json["downloadUrl"].as_str().unwrap_or("").to_string(),
        primary_accounts: primary,
        username,
        state: json["state"].as_str().map(|s| s.to_string()),
    })
}

/// Call the JMAP API with a list of method calls; returns "method responses" array.
pub async fn call(
    session: &JmapSession,
    creds: &JmapCredentials,
    using: &[&str],
    calls: Vec<Value>,
) -> Result<Vec<Value>> {
    let account_id = session
        .primary_accounts
        .values()
        .next()
        .cloned()
        .ok_or_else(|| StrikerError::Jmap("no primary account in session".into()))?;

    let body = json!({
        "using": using,
        "methodCalls": calls,
    });
    let resp = client()
        .post(&session.api_url)
        .header("Authorization", format!("Bearer {}", creds.access_token))
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await?
        .error_for_status()
        .map_err(|e| StrikerError::Jmap(e.to_string()))?;
    let json: Value = resp.json().await?;
    let _ = account_id;
    json["methodResponses"]
        .as_array()
        .cloned()
        .ok_or_else(|| StrikerError::Jmap("malformed JMAP response".into()))
}

/// List mailboxes via Mailbox/query + Mailbox/get.
pub async fn list_mailboxes(
    session: &JmapSession,
    creds: &JmapCredentials,
) -> Result<Vec<Mailbox>> {
    let calls = vec![
        json!(["Mailbox/query", {"accountId": primary_account(session)}, ["id"]]),
        json!(["Mailbox/get", {"accountId": primary_account(session)}, ["id","name","parentId","role","sortOrder","totalEmails","unreadEmails"]]),
    ];
    let responses = call(
        session,
        creds,
        &["urn:ietf:params:jmap:core", "urn:ietf:params:jmap:mail"],
        calls,
    )
    .await?;
    let mut out = Vec::new();
    if let Some(boxes) = responses
        .get(1)
        .and_then(|r| r.get("list"))
        .and_then(|l| l.as_array())
    {
        for b in boxes {
            let name = b["name"].as_str().unwrap_or("").to_string();
            let role = b["role"].as_str().map(|s| s.to_string());
            let id = b["id"].as_str().unwrap_or("").to_string();
            out.push(Mailbox {
                id,
                account_id: String::new(), // filled by caller
                name: name.clone(),
                path: name,
                delimiter: "/".into(),
                attributes: vec![],
                unread_count: b["unreadEmails"].as_u64().unwrap_or(0) as u32,
                total_count: b["totalEmails"].as_u64().unwrap_or(0) as u32,
                uid_validity: None,
                uid_next: None,
                highest_mod_seq: b["state"].as_str().and_then(|s| s.parse().ok()),
                role,
                parent_path: b["parentId"].as_str().map(|s| s.to_string()),
            });
        }
    }
    Ok(out)
}

fn primary_account(session: &JmapSession) -> String {
    session
        .primary_accounts
        .values()
        .next()
        .cloned()
        .unwrap_or_default()
}

/// Query email IDs in a mailbox, optionally filtered.
pub async fn email_query(
    session: &JmapSession,
    creds: &JmapCredentials,
    filter: Value,
    position: u32,
    limit: u32,
) -> Result<(Vec<String>, Option<String>)> {
    let calls = vec![json!(["Email/query", {
            "accountId": primary_account(session),
            "filter": filter,
            "sort": [{"property":"receivedAt","isAscending":false}],
            "position": position,
            "limit": limit
        }, ["id"]])];
    let responses = call(
        session,
        creds,
        &["urn:ietf:params:jmap:core", "urn:ietf:params:jmap:mail"],
        calls,
    )
    .await?;
    let resp = responses.first().cloned().unwrap_or(json!({}));
    if let Some(err) = resp.get("type").and_then(|t| t.as_str()) {
        if err == "error" {
            return Err(StrikerError::Jmap(format!(
                "Email/query: {}",
                resp["description"]
            )));
        }
    }
    let ids: Vec<String> = resp["ids"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    let total = resp["total"].as_u64();
    Ok((ids, total.map(|t| t.to_string())))
}

/// Fetch full Email objects.
pub async fn email_get(
    session: &JmapSession,
    creds: &JmapCredentials,
    ids: &[String],
) -> Result<Vec<Value>> {
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let calls = vec![json!(["Email/get", {
        "accountId": primary_account(session),
        "ids": ids,
        "properties": ["id","threadId","mailboxIds","keywords","size","receivedAt","subject","from","to","cc","bcc","replyTo","messageId","inReplyTo","references","bodyStructure","textBody","htmlBody","attachments","preview"]
    }])];
    let responses = call(
        session,
        creds,
        &["urn:ietf:params:jmap:core", "urn:ietf:params:jmap:mail"],
        calls,
    )
    .await?;
    let list = responses
        .first()
        .and_then(|r| r.get("list"))
        .and_then(|l| l.as_array())
        .cloned()
        .unwrap_or_default();
    Ok(list)
}

/// Download a blob body part.
pub async fn download_blob(
    session: &JmapSession,
    creds: &JmapCredentials,
    account_id: &str,
    blob_id: &str,
    type_: &str,
) -> Result<Vec<u8>> {
    let url = if session.download_url.is_empty() {
        format!(
            "{}/jmap/download/{}/{}/{}",
            session.api_url, account_id, blob_id, type_
        )
    } else {
        format!(
            "{}?accountId={}&blobId={}&type={}",
            session.download_url, account_id, blob_id, type_
        )
    };
    let resp = client()
        .get(&url)
        .header("Authorization", format!("Bearer {}", creds.access_token))
        .send()
        .await?
        .error_for_status()
        .map_err(|e| StrikerError::Jmap(e.to_string()))?;
    Ok(resp.bytes().await?.to_vec())
}

/// Convert a JMAP Email object into our Message model.
pub fn email_to_message(e: &Value, account_id: &str, mailbox_id: &str) -> Option<Message> {
    let id = e["id"].as_str()?.to_string();
    let subject = e["subject"].as_str().unwrap_or("").to_string();
    let from = e["from"]
        .as_array()
        .and_then(|a| a.first())
        .map(addr)
        .unwrap_or_default();
    let to = e["to"]
        .as_array()
        .map(|a| a.iter().filter_map(addr_opt).collect())
        .unwrap_or_default();
    let cc = e["cc"]
        .as_array()
        .map(|a| a.iter().filter_map(addr_opt).collect())
        .unwrap_or_default();
    let bcc = e["bcc"]
        .as_array()
        .map(|a| a.iter().filter_map(addr_opt).collect())
        .unwrap_or_default();
    let reply_to = e["replyTo"]
        .as_array()
        .map(|a| a.iter().filter_map(addr_opt).collect())
        .unwrap_or_default();
    let date = parse_dt(&e["receivedAt"].as_str().map(|s| s.to_string()));
    let message_id = e["messageId"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|v| v.as_str())
        .map(String::from);
    let in_reply_to = e["inReplyTo"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|v| v.as_str())
        .map(String::from);
    let references: Vec<String> = e["references"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();

    let keywords = e["keywords"].as_object();
    let is_read = keywords.map(|k| k.contains_key("$seen")).unwrap_or(false);
    let is_starred = keywords
        .map(|k| k.contains_key("$flagged"))
        .unwrap_or(false);
    let is_draft = keywords.map(|k| k.contains_key("$draft")).unwrap_or(false);
    let is_answered = keywords
        .map(|k| k.contains_key("$answered"))
        .unwrap_or(false);

    let thread_id = crate::email::model::derive_thread_id(
        message_id.as_deref(),
        in_reply_to.as_deref(),
        &references,
    );
    let thread_id = if thread_id.is_empty() {
        e["threadId"].as_str().map(String::from)
    } else {
        Some(thread_id)
    };

    let preview = e["preview"].as_str().unwrap_or("").to_string();
    let has_attachments = e["attachments"]
        .as_array()
        .map(|a| !a.is_empty())
        .unwrap_or(false);
    let size = e["size"].as_u64().unwrap_or(0);

    // Text body if inline.
    let mut body_text = e["textBody"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|p| p["text"].as_str().map(String::from));
    if body_text.is_none() {
        body_text = Some(preview.clone());
    }
    let body_html = e["htmlBody"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|p| p["html"].as_str().map(String::from));

    Some(Message {
        id: format!("jmap-{}", id),
        account_id: account_id.to_string(),
        mailbox_id: mailbox_id.to_string(),
        uid: None,
        message_id,
        thread_id,
        subject,
        from,
        to,
        cc,
        bcc,
        reply_to,
        date,
        snippet: crate::email::model::snippet_of(&preview, 200),
        has_attachments,
        is_read,
        is_starred,
        is_draft,
        is_answered,
        flags: vec![],
        size,
        body_text,
        body_html,
        in_reply_to,
        references,
    })
}

fn addr(v: &Value) -> EmailAddress {
    addr_opt(v).unwrap_or_default()
}

fn addr_opt(v: &Value) -> Option<EmailAddress> {
    let email = v["email"].as_str()?;
    if email.is_empty() {
        return None;
    }
    Some(EmailAddress::new(
        v["name"].as_str().unwrap_or("").to_string(),
        email.to_string(),
    ))
}

/// Submit an email for delivery via EmailSubmission/set (basic support).
pub async fn submit_email(
    session: &JmapSession,
    creds: &JmapCredentials,
    identity_id: &str,
    to: &[EmailAddress],
    subject: &str,
    text: &str,
) -> Result<String> {
    let email_id = format!("out-{}", uuid::Uuid::new_v4());
    let calls = vec![
        json!(["Email/set", {
            "accountId": primary_account(session),
            "create": {
                email_id.clone(): {
                    "mailboxIds": {"sent": true},
                    "keywords": {"$draft": false},
                    "to": to.iter().map(|a| json!({"email": a.email, "name": a.name})).collect::<Vec<_>>(),
                    "subject": subject,
                    "bodyValues": {"body": {"value": text}},
                    "textBody": [{"partId": "1", "type": "text/plain"}],
                    "identityId": identity_id
                }
            }
        }]),
        json!(["EmailSubmission/set", {
            "accountId": primary_account(session),
            "create": {
                "sub1": {
                    "emailId": email_id,
                    "identityId": identity_id
                }
            }
        }]),
    ];
    let responses = call(
        session,
        creds,
        &[
            "urn:ietf:params:jmap:core",
            "urn:ietf:params:jmap:submission",
            "urn:ietf:params:jmap:mail",
        ],
        calls,
    )
    .await?;
    let sub = responses.get(1).cloned().unwrap_or(json!({}));
    if let Some(created) = sub["created"].as_object() {
        if let Some(first) = created.values().next() {
            if let Some(id) = first["id"].as_str() {
                return Ok(id.to_string());
            }
        }
    }
    Err(StrikerError::Jmap(format!("submission failed: {}", sub)))
}

/// Update message keywords (read/starred) via Email/set.
pub async fn set_keywords(
    session: &JmapSession,
    creds: &JmapCredentials,
    email_id: &str,
    keywords: Value,
) -> Result<()> {
    let calls = vec![json!(["Email/set", {
        "accountId": primary_account(session),
        "update": { email_id: { "keywords": keywords } }
    }])];
    call(
        session,
        creds,
        &["urn:ietf:params:jmap:core", "urn:ietf:params:jmap:mail"],
        calls,
    )
    .await?;
    Ok(())
}

/// Move a message to another mailbox.
pub async fn move_message(
    session: &JmapSession,
    creds: &JmapCredentials,
    email_id: &str,
    from_mailbox: &str,
    to_mailbox: &str,
) -> Result<()> {
    let calls = vec![json!(["Email/set", {
        "accountId": primary_account(session),
        "update": { email_id: {
            "mailboxIds": { from_mailbox: null, to_mailbox: true }
        } }
    }])];
    call(
        session,
        creds,
        &["urn:ietf:params:jmap:core", "urn:ietf:params:jmap:mail"],
        calls,
    )
    .await?;
    Ok(())
}

/// Sync state token for a mailbox (for incremental sync).
pub async fn mailbox_state(
    session: &JmapSession,
    creds: &JmapCredentials,
    mailbox_id: &str,
) -> Result<Option<String>> {
    let calls = vec![json!(["Mailbox/get", {
        "accountId": primary_account(session),
        "ids": [mailbox_id]
    }, ["id","state"]])];
    let responses = call(
        session,
        creds,
        &["urn:ietf:params:jmap:core", "urn:ietf:params:jmap:mail"],
        calls,
    )
    .await?;
    Ok(responses
        .first()
        .and_then(|r| r.get("list"))
        .and_then(|l| l.as_array())
        .and_then(|a| a.first())
        .and_then(|m| m["state"].as_str())
        .map(String::from))
}

pub fn stamp() -> String {
    now_rfc3339()
}
