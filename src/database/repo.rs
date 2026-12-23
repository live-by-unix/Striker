use crate::email::model::{
    Account, AttachmentMeta, Contact, Draft, DraftAttachment, Identity, Mailbox, Message,
    OutgoingMessage, SearchHit,
};
use crate::utils::{now_rfc3339, parse_dt, EmailAddress, Result, StrikerError};
use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};
use uuid::Uuid;

fn jvec_addrs(v: &[EmailAddress]) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "[]".into())
}

fn jvec_str(v: &[String]) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "[]".into())
}

fn parse_addrs(json: &str) -> Vec<EmailAddress> {
    serde_json::from_str(json).unwrap_or_default()
}

fn parse_strs(json: &str) -> Vec<String> {
    serde_json::from_str(json).unwrap_or_default()
}

fn row_dt(row: &SqliteRow, col: &str) -> Option<DateTime<Utc>> {
    row.get::<Option<String>, _>(col)
        .and_then(|s| parse_dt(&Some(s)))
}

// ---------- Accounts ----------

pub async fn insert_account(pool: &SqlitePool, a: &Account) -> Result<()> {
    sqlx::query(
        "INSERT INTO accounts (id,name,email,display_name,protocol,incoming_host,incoming_port,incoming_tls,outgoing_host,outgoing_port,outgoing_tls,username,auth_method,oauth_provider,enabled,sync_interval_secs,created_at,last_sync_at)
         VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
    )
    .bind(&a.id).bind(&a.name).bind(&a.email).bind(&a.display_name)
    .bind(&a.protocol).bind(&a.incoming_host).bind(a.incoming_port).bind(&a.incoming_tls)
    .bind(&a.outgoing_host).bind(a.outgoing_port).bind(&a.outgoing_tls)
    .bind(&a.username).bind(&a.auth_method).bind(&a.oauth_provider)
    .bind(a.enabled as i64).bind(a.sync_interval_secs as i64)
    .bind(&a.created_at).bind(&a.last_sync_at)
    .execute(pool).await?;
    Ok(())
}

pub async fn update_account(pool: &SqlitePool, a: &Account) -> Result<()> {
    sqlx::query(
        "UPDATE accounts SET name=?,email=?,display_name=?,protocol=?,incoming_host=?,incoming_port=?,incoming_tls=?,outgoing_host=?,outgoing_port=?,outgoing_tls=?,username=?,auth_method=?,oauth_provider=?,enabled=?,sync_interval_secs=?,last_sync_at=? WHERE id=?",
    )
    .bind(&a.name).bind(&a.email).bind(&a.display_name)
    .bind(&a.protocol).bind(&a.incoming_host).bind(a.incoming_port).bind(&a.incoming_tls)
    .bind(&a.outgoing_host).bind(a.outgoing_port).bind(&a.outgoing_tls)
    .bind(&a.username).bind(&a.auth_method).bind(&a.oauth_provider)
    .bind(a.enabled as i64).bind(a.sync_interval_secs as i64)
    .bind(&a.last_sync_at).bind(&a.id)
    .execute(pool).await?;
    Ok(())
}

pub async fn delete_account(pool: &SqlitePool, id: &str) -> Result<()> {
    sqlx::query("DELETE FROM accounts WHERE id=?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

fn account_from_row(row: &SqliteRow) -> Account {
    Account {
        id: row.get("id"),
        name: row.get("name"),
        email: row.get("email"),
        display_name: row.get("display_name"),
        protocol: row.get("protocol"),
        incoming_host: row.get("incoming_host"),
        incoming_port: row.get::<i64, _>("incoming_port") as u16,
        incoming_tls: row.get("incoming_tls"),
        outgoing_host: row.get("outgoing_host"),
        outgoing_port: row.get::<i64, _>("outgoing_port") as u16,
        outgoing_tls: row.get("outgoing_tls"),
        username: row.get("username"),
        auth_method: row.get("auth_method"),
        oauth_provider: row.get("oauth_provider"),
        enabled: row.get::<i64, _>("enabled") != 0,
        sync_interval_secs: row.get::<i64, _>("sync_interval_secs") as u64,
        created_at: row.get("created_at"),
        last_sync_at: row.get("last_sync_at"),
    }
}

pub async fn list_accounts(pool: &SqlitePool) -> Result<Vec<Account>> {
    let rows = sqlx::query("SELECT * FROM accounts ORDER BY created_at")
        .fetch_all(pool)
        .await?;
    Ok(rows.iter().map(account_from_row).collect())
}

pub async fn get_account(pool: &SqlitePool, id: &str) -> Result<Account> {
    let row = sqlx::query("SELECT * FROM accounts WHERE id=?")
        .bind(id)
        .fetch_one(pool)
        .await
        .map_err(|_| StrikerError::NotFound(format!("account {}", id)))?;
    Ok(account_from_row(&row))
}

pub async fn touch_account_sync(pool: &SqlitePool, id: &str) -> Result<()> {
    sqlx::query("UPDATE accounts SET last_sync_at=? WHERE id=?")
        .bind(now_rfc3339())
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

// ---------- Identities ----------

pub async fn upsert_identity(pool: &SqlitePool, idn: &Identity) -> Result<()> {
    sqlx::query(
        "INSERT INTO identities (id,account_id,name,email,is_default) VALUES (?,?,?,?,?)
         ON CONFLICT(id) DO UPDATE SET name=excluded.name,email=excluded.email,is_default=excluded.is_default",
    )
    .bind(&idn.id)
    .bind(&idn.account_id)
    .bind(&idn.name)
    .bind(&idn.email)
    .bind(idn.is_default as i64)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn list_identities(pool: &SqlitePool, account_id: &str) -> Result<Vec<Identity>> {
    let rows =
        sqlx::query("SELECT * FROM identities WHERE account_id=? ORDER BY is_default DESC, email")
            .bind(account_id)
            .fetch_all(pool)
            .await?;
    Ok(rows
        .iter()
        .map(|r| Identity {
            id: r.get("id"),
            account_id: r.get("account_id"),
            name: r.get("name"),
            email: r.get("email"),
            is_default: r.get::<i64, _>("is_default") != 0,
        })
        .collect())
}

pub async fn default_identity(pool: &SqlitePool, account_id: &str) -> Result<Identity> {
    let rows = list_identities(pool, account_id).await?;
    rows.into_iter()
        .find(|i| i.is_default)
        .or({
            // fall back handled by caller
            None
        })
        .ok_or_else(|| StrikerError::NotFound("default identity".into()))
}

pub async fn delete_identity(pool: &SqlitePool, id: &str) -> Result<()> {
    sqlx::query("DELETE FROM identities WHERE id=?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

// ---------- Mailboxes ----------

pub async fn upsert_mailbox(pool: &SqlitePool, mb: &Mailbox) -> Result<()> {
    sqlx::query(
        "INSERT INTO mailboxes (id,account_id,name,path,delimiter,attributes,unread_count,total_count,uid_validity,uid_next,highest_mod_seq,role,parent_path,last_sync_at)
         VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?)
         ON CONFLICT(account_id,path) DO UPDATE SET
           name=excluded.name, delimiter=excluded.delimiter, attributes=excluded.attributes,
           uid_validity=excluded.uid_validity, uid_next=excluded.uid_next,
           highest_mod_seq=excluded.highest_mod_seq, role=excluded.role, parent_path=excluded.parent_path",
    )
    .bind(&mb.id)
    .bind(&mb.account_id)
    .bind(&mb.name)
    .bind(&mb.path)
    .bind(&mb.delimiter)
    .bind(jvec_str(&mb.attributes))
    .bind(mb.unread_count as i64)
    .bind(mb.total_count as i64)
    .bind(mb.uid_validity.map(|v| v as i64))
    .bind(mb.uid_next.map(|v| v as i64))
    .bind(mb.highest_mod_seq.map(|v| v as i64))
    .bind(&mb.role)
    .bind(&mb.parent_path)
    .bind(now_rfc3339())
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn list_mailboxes(pool: &SqlitePool, account_id: &str) -> Result<Vec<Mailbox>> {
    let rows = sqlx::query("SELECT * FROM mailboxes WHERE account_id=? ORDER BY path")
        .bind(account_id)
        .fetch_all(pool)
        .await?;
    Ok(rows.iter().map(mailbox_from_row).collect())
}

pub async fn list_all_mailboxes(pool: &SqlitePool) -> Result<Vec<Mailbox>> {
    let rows = sqlx::query("SELECT * FROM mailboxes ORDER BY account_id, path")
        .fetch_all(pool)
        .await?;
    Ok(rows.iter().map(mailbox_from_row).collect())
}

pub async fn get_mailbox(pool: &SqlitePool, id: &str) -> Result<Mailbox> {
    let row = sqlx::query("SELECT * FROM mailboxes WHERE id=?")
        .bind(id)
        .fetch_one(pool)
        .await
        .map_err(|_| StrikerError::NotFound(format!("mailbox {}", id)))?;
    Ok(mailbox_from_row(&row))
}

pub async fn mailbox_by_path(
    pool: &SqlitePool,
    account_id: &str,
    path: &str,
) -> Result<Option<Mailbox>> {
    let row = sqlx::query("SELECT * FROM mailboxes WHERE account_id=? AND path=?")
        .bind(account_id)
        .bind(path)
        .fetch_optional(pool)
        .await?;
    Ok(row.as_ref().map(mailbox_from_row))
}

fn mailbox_from_row(row: &SqliteRow) -> Mailbox {
    Mailbox {
        id: row.get("id"),
        account_id: row.get("account_id"),
        name: row.get("name"),
        path: row.get("path"),
        delimiter: row.get("delimiter"),
        attributes: parse_strs(&row.get::<String, _>("attributes")),
        unread_count: row.get::<i64, _>("unread_count") as u32,
        total_count: row.get::<i64, _>("total_count") as u32,
        uid_validity: row.get::<Option<i64>, _>("uid_validity").map(|v| v as u64),
        uid_next: row.get::<Option<i64>, _>("uid_next").map(|v| v as u64),
        highest_mod_seq: row
            .get::<Option<i64>, _>("highest_mod_seq")
            .map(|v| v as u64),
        role: row.get("role"),
        parent_path: row.get("parent_path"),
    }
}

pub async fn update_mailbox_counts(
    pool: &SqlitePool,
    id: &str,
    unread: u32,
    total: u32,
) -> Result<()> {
    sqlx::query("UPDATE mailboxes SET unread_count=?, total_count=? WHERE id=?")
        .bind(unread as i64)
        .bind(total as i64)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn delete_mailbox(pool: &SqlitePool, id: &str) -> Result<()> {
    sqlx::query("DELETE FROM mailboxes WHERE id=?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

// ---------- Messages ----------

pub async fn upsert_message(pool: &SqlitePool, m: &Message) -> Result<()> {
    let now = now_rfc3339();
    let to = jvec_addrs(&m.to);
    let cc = jvec_addrs(&m.cc);
    let bcc = jvec_addrs(&m.bcc);
    let reply_to = jvec_addrs(&m.reply_to);
    let flags = jvec_str(&m.flags);
    let date = m.date.map(|d| d.to_rfc3339());
    let sort_key = date.clone().unwrap_or_default();

    // Find existing row by (account, mailbox, uid) or message_id to keep id stable.
    let existing: Option<(String, i64)> = if let Some(uid) = m.uid {
        sqlx::query("SELECT id, rowid FROM messages WHERE account_id=? AND mailbox_id=? AND uid=?")
            .bind(&m.account_id)
            .bind(&m.mailbox_id)
            .bind(uid as i64)
            .fetch_optional(pool)
            .await?
            .map(|r| (r.get::<String, _>("id"), r.get::<i64, _>("rowid")))
    } else if let Some(mid) = &m.message_id {
        sqlx::query(
            "SELECT id, rowid FROM messages WHERE account_id=? AND mailbox_id=? AND message_id=?",
        )
        .bind(&m.account_id)
        .bind(&m.mailbox_id)
        .bind(mid)
        .fetch_optional(pool)
        .await?
        .map(|r| (r.get::<String, _>("id"), r.get::<i64, _>("rowid")))
    } else {
        None
    };

    let (_id, rowid) = match existing {
        Some((eid, erid)) => {
            sqlx::query(
                "UPDATE messages SET message_id=?,thread_id=?,subject=?,from_name=?,from_email=?,to_addresses=?,cc_addresses=?,bcc_addresses=?,reply_to=?,date=?,snippet=?,has_attachments=?,is_read=?,is_starred=?,is_draft=?,is_answered=?,flags=?,size=?,body_text=?,body_html=?,raw_headers=?,in_reply_to=?,references_header=?,sort_key=?,updated_at=? WHERE id=?",
            )
            .bind(&m.message_id).bind(&m.thread_id).bind(&m.subject)
            .bind(&m.from.name).bind(&m.from.email)
            .bind(&to).bind(&cc).bind(&bcc).bind(&reply_to)
            .bind(&date).bind(&m.snippet).bind(m.has_attachments as i64)
            .bind(m.is_read as i64).bind(m.is_starred as i64)
            .bind(m.is_draft as i64).bind(m.is_answered as i64)
            .bind(&flags).bind(m.size as i64)
            .bind(&m.body_text).bind(&m.body_html).bind(Option::<String>::None)
            .bind(&m.in_reply_to).bind(jvec_str(&m.references))
            .bind(&sort_key).bind(&now).bind(&eid)
            .execute(pool).await?;
            // refresh FTS
            sqlx::query("DELETE FROM messages_fts WHERE rowid=?")
                .bind(erid)
                .execute(pool)
                .await?;
            (eid, erid)
        }
        None => {
            let nid = if m.id.is_empty() {
                Uuid::new_v4().to_string()
            } else {
                m.id.clone()
            };
            let res = sqlx::query(
                "INSERT INTO messages (id,account_id,mailbox_id,uid,message_id,thread_id,subject,from_name,from_email,to_addresses,cc_addresses,bcc_addresses,reply_to,date,snippet,has_attachments,is_read,is_starred,is_draft,is_answered,flags,size,body_text,body_html,raw_headers,in_reply_to,references_header,sort_key,created_at,updated_at,deleted_locally)
                 VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,0)",
            )
            .bind(&nid).bind(&m.account_id).bind(&m.mailbox_id).bind(m.uid.map(|u| u as i64))
            .bind(&m.message_id).bind(&m.thread_id).bind(&m.subject)
            .bind(&m.from.name).bind(&m.from.email)
            .bind(&to).bind(&cc).bind(&bcc).bind(&reply_to)
            .bind(&date).bind(&m.snippet).bind(m.has_attachments as i64)
            .bind(m.is_read as i64).bind(m.is_starred as i64)
            .bind(m.is_draft as i64).bind(m.is_answered as i64)
            .bind(&flags).bind(m.size as i64)
            .bind(&m.body_text).bind(&m.body_html).bind(Option::<String>::None)
            .bind(&m.in_reply_to).bind(jvec_str(&m.references))
            .bind(&sort_key).bind(&now).bind(&now)
            .execute(pool).await?;
            (nid, res.last_insert_rowid())
        }
    };

    // FTS index
    let fts_body = m.body_text.clone().unwrap_or_default();
    sqlx::query(
        "INSERT INTO messages_fts (rowid, subject, body, sender, recipients) VALUES (?,?,?,?,?)",
    )
    .bind(rowid)
    .bind(&m.subject)
    .bind(&fts_body)
    .bind(format!("{} {}", m.from.name, m.from.email))
    .bind(format!("{} {}", to_summary(&m.to), to_summary(&m.cc)))
    .execute(pool)
    .await?;

    Ok(())
}

fn to_summary(addrs: &[EmailAddress]) -> String {
    addrs
        .iter()
        .map(|a| a.display())
        .collect::<Vec<_>>()
        .join(" ")
}

pub async fn get_message(pool: &SqlitePool, id: &str) -> Result<Message> {
    let row = sqlx::query("SELECT * FROM messages WHERE id=?")
        .bind(id)
        .fetch_one(pool)
        .await
        .map_err(|_| StrikerError::NotFound(format!("message {}", id)))?;
    Ok(message_from_row(&row))
}

pub async fn message_by_uid(
    pool: &SqlitePool,
    account_id: &str,
    mailbox_id: &str,
    uid: u32,
) -> Result<Option<Message>> {
    let row = sqlx::query("SELECT * FROM messages WHERE account_id=? AND mailbox_id=? AND uid=?")
        .bind(account_id)
        .bind(mailbox_id)
        .bind(uid as i64)
        .fetch_optional(pool)
        .await?;
    Ok(row.as_ref().map(message_from_row))
}

pub async fn list_messages(
    pool: &SqlitePool,
    mailbox_id: &str,
    limit: i64,
    offset: i64,
    starred_only: bool,
    unread_only: bool,
) -> Result<Vec<Message>> {
    let mut sql = String::from("SELECT * FROM messages WHERE mailbox_id=? AND deleted_locally=0");
    if starred_only {
        sql.push_str(" AND is_starred=1");
    }
    if unread_only {
        sql.push_str(" AND is_read=0");
    }
    sql.push_str(" ORDER BY date DESC LIMIT ? OFFSET ?");
    let rows = sqlx::query(&sql)
        .bind(mailbox_id)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await?;
    Ok(rows.iter().map(message_from_row).collect())
}

pub async fn list_unified_inbox(
    pool: &SqlitePool,
    roles: &[&str],
    limit: i64,
) -> Result<Vec<Message>> {
    // roles like Inbox; we union mailboxes with role IN (...) across accounts
    let placeholders = roles.iter().map(|_| "?").collect::<Vec<_>>().join(",");
    let sql = format!(
        "SELECT m.* FROM messages m JOIN mailboxes mb ON m.mailbox_id=mb.id
         WHERE m.deleted_locally=0 AND m.is_draft=0 AND mb.role IN ({})
         ORDER BY m.date DESC LIMIT ?",
        placeholders
    );
    let mut q = sqlx::query(&sql);
    for r in roles {
        q = q.bind(*r);
    }
    let rows = q.bind(limit).fetch_all(pool).await?;
    Ok(rows.iter().map(message_from_row).collect())
}

pub async fn thread_messages(pool: &SqlitePool, thread_id: &str) -> Result<Vec<Message>> {
    let rows = sqlx::query(
        "SELECT * FROM messages WHERE thread_id=? AND deleted_locally=0 ORDER BY date ASC",
    )
    .bind(thread_id)
    .fetch_all(pool)
    .await?;
    Ok(rows.iter().map(message_from_row).collect())
}

pub async fn set_flag(pool: &SqlitePool, id: &str, flag: &str, value: bool) -> Result<()> {
    match flag {
        "read" => {
            sqlx::query("UPDATE messages SET is_read=?, updated_at=? WHERE id=?")
                .bind(value as i64)
                .bind(now_rfc3339())
                .bind(id)
                .execute(pool)
                .await?
        }
        "starred" => {
            sqlx::query("UPDATE messages SET is_starred=?, updated_at=? WHERE id=?")
                .bind(value as i64)
                .bind(now_rfc3339())
                .bind(id)
                .execute(pool)
                .await?
        }
        "answered" => {
            sqlx::query("UPDATE messages SET is_answered=?, updated_at=? WHERE id=?")
                .bind(value as i64)
                .bind(now_rfc3339())
                .bind(id)
                .execute(pool)
                .await?
        }
        "draft" => {
            sqlx::query("UPDATE messages SET is_draft=?, updated_at=? WHERE id=?")
                .bind(value as i64)
                .bind(now_rfc3339())
                .bind(id)
                .execute(pool)
                .await?
        }
        _ => return Err(StrikerError::InvalidInput(format!("unknown flag {}", flag))),
    };
    Ok(())
}

pub async fn move_message(pool: &SqlitePool, id: &str, mailbox_id: &str) -> Result<()> {
    sqlx::query("UPDATE messages SET mailbox_id=?, updated_at=? WHERE id=?")
        .bind(mailbox_id)
        .bind(now_rfc3339())
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn delete_message_local(pool: &SqlitePool, id: &str) -> Result<()> {
    sqlx::query("UPDATE messages SET deleted_locally=1, updated_at=? WHERE id=?")
        .bind(now_rfc3339())
        .bind(id)
        .execute(pool)
        .await?;
    sqlx::query("DELETE FROM messages_fts WHERE rowid IN (SELECT rowid FROM messages WHERE id=?)")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn delete_message_permanent(pool: &SqlitePool, id: &str) -> Result<()> {
    sqlx::query("DELETE FROM messages WHERE id=?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn count_unread(pool: &SqlitePool, mailbox_id: &str) -> Result<u32> {
    let row = sqlx::query(
        "SELECT COUNT(*) as c FROM messages WHERE mailbox_id=? AND is_read=0 AND deleted_locally=0 AND is_draft=0",
    )
    .bind(mailbox_id)
    .fetch_one(pool)
    .await?;
    Ok(row.get::<i64, _>("c") as u32)
}

pub async fn count_mailbox(pool: &SqlitePool, mailbox_id: &str) -> Result<u32> {
    let row = sqlx::query(
        "SELECT COUNT(*) as c FROM messages WHERE mailbox_id=? AND deleted_locally=0 AND is_draft=0",
    )
    .bind(mailbox_id)
    .fetch_one(pool)
    .await?;
    Ok(row.get::<i64, _>("c") as u32)
}

pub async fn refresh_mailbox_counts(pool: &SqlitePool, mailbox_id: &str) -> Result<()> {
    let unread = count_unread(pool, mailbox_id).await?;
    let total = count_mailbox(pool, mailbox_id).await?;
    update_mailbox_counts(pool, mailbox_id, unread, total).await
}

pub async fn known_message_ids(
    pool: &SqlitePool,
    account_id: &str,
) -> Result<std::collections::HashSet<String>> {
    let rows = sqlx::query(
        "SELECT message_id FROM messages WHERE account_id=? AND message_id IS NOT NULL",
    )
    .bind(account_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| r.get::<String, _>("message_id"))
        .collect())
}

pub async fn mailbox_uids(pool: &SqlitePool, mailbox_id: &str) -> Result<Vec<u32>> {
    let rows = sqlx::query("SELECT uid FROM messages WHERE mailbox_id=? AND uid IS NOT NULL")
        .bind(mailbox_id)
        .fetch_all(pool)
        .await?;
    Ok(rows.iter().map(|r| r.get::<i64, _>("uid") as u32).collect())
}

fn message_from_row(row: &SqliteRow) -> Message {
    Message {
        id: row.get("id"),
        account_id: row.get("account_id"),
        mailbox_id: row.get("mailbox_id"),
        uid: row.get::<Option<i64>, _>("uid").map(|v| v as u32),
        message_id: row.get("message_id"),
        thread_id: row.get("thread_id"),
        subject: row.get("subject"),
        from: EmailAddress {
            name: row.get("from_name"),
            email: row.get("from_email"),
        },
        to: parse_addrs(&row.get::<String, _>("to_addresses")),
        cc: parse_addrs(&row.get::<String, _>("cc_addresses")),
        bcc: parse_addrs(&row.get::<String, _>("bcc_addresses")),
        reply_to: parse_addrs(&row.get::<String, _>("reply_to")),
        date: row_dt(row, "date"),
        snippet: row.get("snippet"),
        has_attachments: row.get::<i64, _>("has_attachments") != 0,
        is_read: row.get::<i64, _>("is_read") != 0,
        is_starred: row.get::<i64, _>("is_starred") != 0,
        is_draft: row.get::<i64, _>("is_draft") != 0,
        is_answered: row.get::<i64, _>("is_answered") != 0,
        flags: parse_strs(&row.get::<String, _>("flags")),
        size: row.get::<i64, _>("size") as u64,
        body_text: row.get("body_text"),
        body_html: row.get("body_html"),
        in_reply_to: row.get("in_reply_to"),
        references: parse_strs(&row.get::<String, _>("references_header")),
    }
}

pub async fn insert_attachments(
    pool: &SqlitePool,
    message_id: &str,
    atts: &[AttachmentMeta],
) -> Result<()> {
    for (i, a) in atts.iter().enumerate() {
        let id = a.id.clone().unwrap_or_else(|| Uuid::new_v4().to_string());
        sqlx::query(
            "INSERT INTO message_attachments (id,message_id,filename,content_type,size,content_id,is_inline,stored_path,part_index) VALUES (?,?,?,?,?,?,?,?,?)",
        )
        .bind(&id).bind(message_id).bind(&a.filename).bind(&a.content_type)
        .bind(a.size as i64).bind(&a.content_id).bind(a.is_inline as i64)
        .bind(&a.stored_path).bind(a.part_index as i64 + i as i64)
        .execute(pool).await?;
    }
    Ok(())
}

pub async fn attachments_for_message(
    pool: &SqlitePool,
    message_id: &str,
) -> Result<Vec<AttachmentMeta>> {
    let rows =
        sqlx::query("SELECT * FROM message_attachments WHERE message_id=? ORDER BY part_index")
            .bind(message_id)
            .fetch_all(pool)
            .await?;
    Ok(rows
        .iter()
        .map(|r| AttachmentMeta {
            id: Some(r.get("id")),
            filename: r.get("filename"),
            content_type: r.get("content_type"),
            size: r.get::<i64, _>("size") as u64,
            content_id: r.get("content_id"),
            is_inline: r.get::<i64, _>("is_inline") != 0,
            stored_path: r.get("stored_path"),
            part_index: r.get::<i64, _>("part_index") as usize,
        })
        .collect())
}

pub async fn delete_attachments_for_message(pool: &SqlitePool, message_id: &str) -> Result<()> {
    sqlx::query("DELETE FROM message_attachments WHERE message_id=?")
        .bind(message_id)
        .execute(pool)
        .await?;
    Ok(())
}

// ---------- Search ----------

pub async fn search(pool: &SqlitePool, query: &str, limit: i64) -> Result<Vec<SearchHit>> {
    // FTS5 MATCH with fallback: quote each term.
    let fts_query = sanitize_fts_query(query);
    let rows = sqlx::query(
        "SELECT m.id, m.account_id, m.mailbox_id, m.subject, m.from_name, m.from_email, m.snippet, m.date,
                bm25(messages_fts) as rank
         FROM messages_fts f
         JOIN messages m ON m.rowid = f.rowid
         WHERE messages_fts MATCH ? AND m.deleted_locally=0
         ORDER BY rank
         LIMIT ?",
    )
    .bind(&fts_query)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| SearchHit {
            message_id: r.get("id"),
            account_id: r.get("account_id"),
            mailbox_id: r.get("mailbox_id"),
            subject: r.get("subject"),
            from: {
                let n: String = r.get("from_name");
                let e: String = r.get("from_email");
                if n.is_empty() {
                    e
                } else {
                    format!("{} <{}>", n, e)
                }
            },
            snippet: r.get("snippet"),
            date: row_dt(r, "date"),
            rank: r.get::<f64, _>("rank"),
        })
        .collect())
}

fn sanitize_fts_query(q: &str) -> String {
    // Support simple "term term" and quoted phrases; escape FTS operators.
    let mut out = String::new();
    for tok in q.split_whitespace() {
        if tok.starts_with('"') && tok.ends_with('"') && tok.len() > 1 {
            out.push_str(tok);
            out.push(' ');
        } else {
            let cleaned: String = tok
                .chars()
                .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            if !cleaned.is_empty() {
                out.push_str(&cleaned);
                out.push(' ');
            }
        }
    }
    out.trim().to_string()
}

// ---------- Drafts ----------

pub async fn save_draft(pool: &SqlitePool, d: &Draft) -> Result<()> {
    let to = jvec_addrs(&d.to);
    let cc = jvec_addrs(&d.cc);
    let bcc = jvec_addrs(&d.bcc);
    let atts: Vec<Value> = d
        .attachments
        .iter()
        .map(|a| serde_json::json!({"filename":a.filename,"path":a.path,"content_type":a.content_type,"size":a.size}))
        .collect();
    sqlx::query(
        "INSERT INTO drafts (id,account_id,identity_id,to_addresses,cc_addresses,bcc_addresses,subject,body_text,body_html,in_reply_to,references_header,attachments,updated_at)
         VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?)
         ON CONFLICT(id) DO UPDATE SET identity_id=excluded.identity_id,to_addresses=excluded.to_addresses,cc_addresses=excluded.cc_addresses,bcc_addresses=excluded.bcc_addresses,subject=excluded.subject,body_text=excluded.body_text,body_html=excluded.body_html,in_reply_to=excluded.in_reply_to,references_header=excluded.references_header,attachments=excluded.attachments,updated_at=excluded.updated_at",
    )
    .bind(&d.id).bind(&d.account_id).bind(&d.identity_id)
    .bind(&to).bind(&cc).bind(&bcc)
    .bind(&d.subject).bind(&d.body_text).bind(&d.body_html)
    .bind(&d.in_reply_to).bind(jvec_str(&d.references))
    .bind(serde_json::to_string(&atts)?)
    .bind(&d.updated_at)
    .execute(pool).await?;
    Ok(())
}

pub async fn get_draft(pool: &SqlitePool, id: &str) -> Result<Draft> {
    let row = sqlx::query("SELECT * FROM drafts WHERE id=?")
        .bind(id)
        .fetch_one(pool)
        .await
        .map_err(|_| StrikerError::NotFound(format!("draft {}", id)))?;
    Ok(draft_from_row(&row))
}

pub async fn list_drafts(pool: &SqlitePool, account_id: Option<&str>) -> Result<Vec<Draft>> {
    let rows = if let Some(aid) = account_id {
        sqlx::query("SELECT * FROM drafts WHERE account_id=? ORDER BY updated_at DESC")
            .bind(aid)
            .fetch_all(pool)
            .await?
    } else {
        sqlx::query("SELECT * FROM drafts ORDER BY updated_at DESC")
            .fetch_all(pool)
            .await?
    };
    Ok(rows.iter().map(draft_from_row).collect())
}

pub async fn delete_draft(pool: &SqlitePool, id: &str) -> Result<()> {
    sqlx::query("DELETE FROM drafts WHERE id=?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

fn draft_from_row(row: &SqliteRow) -> Draft {
    let atts_json: String = row.get("attachments");
    let attachments: Vec<DraftAttachment> = serde_json::from_str(&atts_json).unwrap_or_default();
    Draft {
        id: row.get("id"),
        account_id: row.get("account_id"),
        identity_id: row.get("identity_id"),
        to: parse_addrs(&row.get::<String, _>("to_addresses")),
        cc: parse_addrs(&row.get::<String, _>("cc_addresses")),
        bcc: parse_addrs(&row.get::<String, _>("bcc_addresses")),
        subject: row.get("subject"),
        body_text: row.get("body_text"),
        body_html: row.get("body_html"),
        in_reply_to: row.get("in_reply_to"),
        references: parse_strs(&row.get::<String, _>("references_header")),
        attachments,
        updated_at: row.get("updated_at"),
    }
}

// ---------- Outbox ----------

pub async fn enqueue_outgoing(
    pool: &SqlitePool,
    msg: &OutgoingMessage,
    account_id: &str,
    identity_id: Option<&str>,
) -> Result<String> {
    let id = Uuid::new_v4().to_string();
    let to = jvec_addrs(&msg.to);
    let cc = jvec_addrs(&msg.cc);
    let bcc = jvec_addrs(&msg.bcc);
    let atts: Vec<Value> = msg
        .attachments
        .iter()
        .map(|a| serde_json::json!({"filename":a.filename,"path":a.path,"content_type":a.content_type,"size":a.size}))
        .collect();
    sqlx::query(
        "INSERT INTO outbox (id,account_id,identity_id,draft_id,to_addresses,cc_addresses,bcc_addresses,subject,body_text,body_html,in_reply_to,references_header,attachments,status,attempts,last_error,created_at,sent_at)
         VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?, 'queued', 0, NULL, ?, NULL)",
    )
    .bind(&id).bind(account_id).bind(identity_id).bind(Option::<String>::None)
    .bind(&to).bind(&cc).bind(&bcc)
    .bind(&msg.subject).bind(&msg.body_text).bind(&msg.body_html)
    .bind(&msg.in_reply_to).bind(jvec_str(&msg.references))
    .bind(serde_json::to_string(&atts)?)
    .bind(now_rfc3339())
    .execute(pool).await?;
    Ok(id)
}

/// A queued outgoing message with its routing metadata.
#[derive(Debug, Clone)]
pub struct OutboxItem {
    pub id: String,
    pub account_id: String,
    pub identity_id: Option<String>,
    pub message: OutgoingMessage,
    pub status: String,
    pub attempts: i64,
}

pub async fn list_outbox_items(pool: &SqlitePool, status: Option<&str>) -> Result<Vec<OutboxItem>> {
    let rows = if let Some(s) = status {
        sqlx::query("SELECT * FROM outbox WHERE status=? ORDER BY created_at")
            .bind(s)
            .fetch_all(pool)
            .await?
    } else {
        sqlx::query("SELECT * FROM outbox ORDER BY created_at")
            .fetch_all(pool)
            .await?
    };
    Ok(rows.iter().map(outbox_item_from_row).collect())
}

fn outbox_item_from_row(r: &SqliteRow) -> OutboxItem {
    let atts_json: String = r.get("attachments");
    OutboxItem {
        id: r.get("id"),
        account_id: r.get("account_id"),
        identity_id: r.get("identity_id"),
        message: OutgoingMessage {
            to: parse_addrs(&r.get::<String, _>("to_addresses")),
            cc: parse_addrs(&r.get::<String, _>("cc_addresses")),
            bcc: parse_addrs(&r.get::<String, _>("bcc_addresses")),
            subject: r.get("subject"),
            body_text: r.get("body_text"),
            body_html: r.get("body_html"),
            attachments: serde_json::from_str(&atts_json).unwrap_or_default(),
            in_reply_to: r.get("in_reply_to"),
            references: parse_strs(&r.get::<String, _>("references_header")),
        },
        status: r.get("status"),
        attempts: r.get("attempts"),
    }
}

pub async fn mark_outbox_sent(pool: &SqlitePool, id: &str) -> Result<()> {
    sqlx::query("UPDATE outbox SET status='sent', sent_at=? WHERE id=?")
        .bind(now_rfc3339())
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn mark_outbox_failed(pool: &SqlitePool, id: &str, error: &str) -> Result<()> {
    sqlx::query("UPDATE outbox SET status='failed', last_error=?, attempts=attempts+1 WHERE id=?")
        .bind(error)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn delete_outbox_item(pool: &SqlitePool, id: &str) -> Result<()> {
    sqlx::query("DELETE FROM outbox WHERE id=?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn requeue_sending(pool: &SqlitePool) -> Result<()> {
    sqlx::query("UPDATE outbox SET status='queued' WHERE status='sending'")
        .execute(pool)
        .await?;
    Ok(())
}

// ---------- Contacts ----------

pub async fn upsert_contact(
    pool: &SqlitePool,
    name: &str,
    email: &str,
    source: &str,
    account_id: Option<&str>,
) -> Result<()> {
    let now = now_rfc3339();
    sqlx::query(
        "INSERT INTO contacts (id,name,email,source,account_id,created_at,last_seen_at) VALUES (?,?,?,?,?,?,?)
         ON CONFLICT(email) DO UPDATE SET name=CASE WHEN excluded.name != '' THEN excluded.name ELSE contacts.name END, last_seen_at=excluded.last_seen_at",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(name).bind(email).bind(source).bind(account_id)
    .bind(&now).bind(&now)
    .execute(pool).await?;
    Ok(())
}

pub async fn search_contacts(pool: &SqlitePool, query: &str, limit: i64) -> Result<Vec<Contact>> {
    let rows = sqlx::query(
        "SELECT * FROM contacts WHERE email LIKE ? OR name LIKE ? ORDER BY last_seen_at DESC LIMIT ?",
    )
    .bind(format!("%{}%", query)).bind(format!("%{}%", query)).bind(limit)
    .fetch_all(pool).await?;
    Ok(rows
        .iter()
        .map(|r| Contact {
            id: r.get("id"),
            name: r.get("name"),
            email: r.get("email"),
            source: r.get("source"),
            account_id: r.get("account_id"),
            last_seen_at: r.get("last_seen_at"),
        })
        .collect())
}

// ---------- Rules ----------

#[allow(clippy::too_many_arguments)]
pub async fn insert_rule(
    pool: &SqlitePool,
    name: &str,
    match_field: &str,
    match_op: &str,
    match_value: &str,
    action: &str,
    action_value: &str,
    account_id: Option<&str>,
) -> Result<String> {
    let id = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO rules (id,name,enabled,match_field,match_op,match_value,action,action_value,account_id,created_at) VALUES (?,?,1,?,?,?,?,?,?,?)")
        .bind(&id).bind(name).bind(match_field).bind(match_op).bind(match_value).bind(action).bind(action_value).bind(account_id).bind(now_rfc3339())
        .execute(pool).await?;
    Ok(id)
}

pub async fn list_rules(
    pool: &SqlitePool,
) -> Result<
    Vec<(
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        Option<String>,
    )>,
> {
    let rows = sqlx::query("SELECT * FROM rules ORDER BY created_at")
        .fetch_all(pool)
        .await?;
    Ok(rows
        .iter()
        .map(|r| {
            (
                r.get("id"),
                r.get("name"),
                r.get("match_field"),
                r.get("match_op"),
                r.get("match_value"),
                r.get("action"),
                r.get("action_value"),
                r.get("account_id"),
            )
        })
        .collect())
}

// ---------- Sync state / settings KV ----------

pub async fn kv_get(pool: &SqlitePool, key: &str) -> Result<Option<String>> {
    let row = sqlx::query("SELECT value FROM sync_state WHERE key=?")
        .bind(key)
        .fetch_optional(pool)
        .await?;
    Ok(row.map(|r| r.get::<String, _>("value")))
}

pub async fn kv_set(pool: &SqlitePool, key: &str, value: &str) -> Result<()> {
    sqlx::query(
        "INSERT INTO sync_state (key,value,updated_at) VALUES (?,?,?)
         ON CONFLICT(key) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
    )
    .bind(key)
    .bind(value)
    .bind(now_rfc3339())
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn settings_get(pool: &SqlitePool, key: &str) -> Result<Option<String>> {
    kv_get(pool, &format!("setting:{}", key)).await
}

pub async fn settings_set(pool: &SqlitePool, key: &str, value: &str) -> Result<()> {
    kv_set(pool, &format!("setting:{}", key), value).await
}
