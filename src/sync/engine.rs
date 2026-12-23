use crate::database::repo;
use crate::email::model::{Account, Mailbox};
use crate::protocols::{imap, jmap, smtp};
use crate::settings::AppSettings;
use crate::utils::{now_rfc3339, AuthMethod, Result, StrikerError, TlsMode};
use sqlx::SqlitePool;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Outcome of syncing one account.
#[derive(Debug, Clone, Default)]
pub struct SyncReport {
    pub account_id: String,
    pub mailboxes_synced: usize,
    pub messages_added: usize,
    pub messages_updated: usize,
    pub errors: Vec<String>,
    pub offline: bool,
}

pub struct SyncEngine {
    pool: SqlitePool,
    pub settings: Arc<tokio::sync::RwLock<AppSettings>>,
    pub cancelled: Arc<AtomicBool>,
}

impl SyncEngine {
    pub fn new(pool: SqlitePool, settings: Arc<tokio::sync::RwLock<AppSettings>>) -> Self {
        Self {
            pool,
            settings,
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// Sync a single account (IMAP or JMAP depending on account.protocol).
    pub async fn sync_account(&self, account: &Account) -> Result<SyncReport> {
        let mut report = SyncReport {
            account_id: account.id.clone(),
            ..Default::default()
        };
        if !account.enabled {
            return Ok(report);
        }
        let result = if account.protocol == "jmap" {
            self.sync_jmap_account(account, &mut report).await
        } else {
            self.sync_imap_account(account, &mut report).await
        };
        match result {
            Ok(()) => {
                repo::touch_account_sync(&self.pool, &account.id).await?;
            }
            Err(e) => {
                report.errors.push(e.to_string());
                // Offline tolerance: don't treat sync failure as fatal; local data stays.
            }
        }
        Ok(report)
    }

    async fn sync_imap_account(&self, account: &Account, report: &mut SyncReport) -> Result<()> {
        let auth = AuthMethod::parse(&account.auth_method);
        let mut imap = imap::connect(
            &account.incoming_host,
            account.incoming_port,
            TlsMode::parse(&account.incoming_tls),
            &account.username,
            auth,
            &account.id,
            account.oauth_provider.as_deref(),
        )
        .await
        .inspect_err(|e| {
            if is_offline_error(&e.to_string()) {
                report.offline = true;
            }
        })?;

        // 1. Mailbox list.
        let remote_boxes = imap::list_mailboxes(&mut imap.session, &account.id).await?;
        for b in &remote_boxes {
            repo::upsert_mailbox(&self.pool, b).await?;
        }
        report.mailboxes_synced = remote_boxes.len();
        let local_boxes = repo::list_mailboxes(&self.pool, &account.id).await?;

        // 2. Sync each mailbox.
        let has_move = imap::has_capability(&imap.capabilities, "MOVE");
        let _ = has_move;
        let max_per_box = {
            let s = self.settings.read().await;
            s.max_cached_messages_per_folder
        };

        for mb in local_boxes {
            if self.cancelled.load(Ordering::SeqCst) {
                break;
            }
            if let Err(e) = self
                .sync_mailbox(&mut imap.session, account, &mb, max_per_box, report)
                .await
            {
                report.errors.push(format!("{}: {}", mb.path, e));
            }
        }

        let _ = imap.session.logout().await;
        Ok(())
    }

    async fn sync_mailbox(
        &self,
        session: &mut async_imap::Session<imap::ImapIo>,
        account: &Account,
        mb: &Mailbox,
        max_msgs: u32,
        report: &mut SyncReport,
    ) -> Result<()> {
        // Select mailbox read-only (EXAMINE) — we don't want to set \Seen.
        let selected = session
            .examine(&mb.path)
            .await
            .map_err(|e| StrikerError::Imap(e.to_string()))?;
        let _ = selected;

        // UIDVALIDITY change => resync everything in this mailbox.
        let uid_validity = kv_get_u64(&self.pool, &format!("uidvalidity:{}", mb.id)).await?;
        let server_validity = session
            .status(&mb.path, "(UIDVALIDITY UIDNEXT MESSAGES UNSEEN)")
            .await
            .ok()
            .and_then(|m| m.uid_validity.map(|v| v as u64));

        let last_uid = kv_get_u64(&self.pool, &format!("lastuid:{}", mb.id))
            .await?
            .unwrap_or(0);

        let uid_next = session
            .status(&mb.path, "(UIDNEXT)")
            .await
            .ok()
            .and_then(|m| m.uid_next.map(|v| v as u64))
            .unwrap_or(0);

        let resync = match (uid_validity, server_validity) {
            (Some(old), Some(new)) => old != new,
            _ => false,
        };
        if resync {
            // Delete local messages for this mailbox; they will be re-fetched.
            sqlx::query("DELETE FROM messages WHERE mailbox_id=?")
                .bind(&mb.id)
                .execute(&self.pool)
                .await?;
            kv_set_u64(&self.pool, &format!("lastuid:{}", mb.id), 0).await?;
        }

        // Determine UID range to fetch: everything above last_uid up to a cap.
        let mut from_uid = if resync {
            1
        } else {
            last_uid.saturating_add(1)
        };
        if from_uid == 0 {
            from_uid = 1;
        }
        if uid_next > 0 && uid_next <= from_uid {
            // Nothing new; still refresh counts below.
        } else {
            // Cap the number of new messages fetched per sync to stay responsive.
            let end_uid = if uid_next > 0 {
                uid_next - 1
            } else {
                from_uid + 499
            };
            let capped_end = std::cmp::min(end_uid, from_uid + max_msgs.saturating_sub(1) as u64);
            let _range = format!("{}:{}", from_uid, capped_end.max(from_uid));

            // Fetch in batches of 100.
            let mut cursor = from_uid;
            while cursor <= capped_end {
                if self.cancelled.load(Ordering::SeqCst) {
                    break;
                }
                let batch_end = std::cmp::min(cursor + 99, capped_end);
                let metas =
                    imap::fetch_metadata(session, &format!("{}:{}", cursor, batch_end)).await?;
                for meta in metas {
                    let uid = meta.uid.unwrap_or(0);
                    // Fetch full message.
                    if let Ok(raw) = imap::fetch_raw(session, uid).await {
                        if let Ok(parsed) = imap::parse_raw(&raw, &account.id, &mb.id, Some(uid)) {
                            // Preserve local-only flags (read state) for messages we already have.
                            if let Ok(Some(existing)) =
                                repo::message_by_uid(&self.pool, &account.id, &mb.id, uid)
                                    .await
                            {
                                let mut m = parsed.message;
                                m.is_read = existing.is_read || m.is_read;
                                m.is_starred = existing.is_starred || m.is_starred;
                                repo::upsert_message(&self.pool, &m).await?;
                                report.messages_updated += 1;
                            } else {
                                imap::store_parsed(&self.pool, &parsed).await?;
                                report.messages_added += 1;
                                // Notify on new unread inbound mail.
                                maybe_notify(&self.settings, account, &parsed.message)
                                    .await;
                            }
                        }
                    }
                }
                cursor = batch_end + 1;
            }
            kv_set_u64(&self.pool, &format!("lastuid:{}", mb.id), capped_end).await?;
        }

        if let Some(v) = server_validity {
            kv_set_u64(&self.pool, &format!("uidvalidity:{}", mb.id), v).await?;
        }
        if uid_next > 0 {
            kv_set_u64(&self.pool, &format!("uidnext:{}", mb.id), uid_next).await?;
        }

        // Refresh mailbox counts from server STATUS.
        if let Ok(status) = session.status(&mb.path, "(MESSAGES UNSEEN)").await {
            let total = status.exists;
            let unseen = match status.unseen {
                Some(u) => u,
                None => repo::count_unread(&self.pool, &mb.id).await.unwrap_or(0),
            };
            repo::update_mailbox_counts(&self.pool, &mb.id, unseen, total).await?;
        }
        repo::refresh_mailbox_counts(&self.pool, &mb.id).await.ok();

        Ok(())
    }

    async fn sync_jmap_account(&self, account: &Account, report: &mut SyncReport) -> Result<()> {
        let token = jmap_token(account).await?;
        let session = jmap::discover(&account.incoming_host, Some(&token)).await?;
        let creds = jmap::JmapCredentials {
            access_token: token,
        };

        let remote_boxes = jmap::list_mailboxes(&session, &creds).await?;
        // Map remote mailbox ids to local mailbox records (path = name).
        let mut local_boxes: Vec<Mailbox> = Vec::new();
        for mut b in remote_boxes.iter().cloned() {
            b.account_id = account.id.clone();
            b.path = b.name.clone();
            // Preserve stable local id by upserting on (account_id,path).
            repo::upsert_mailbox(&self.pool, &b).await?;
            if let Some(existing) = repo::mailbox_by_path(&self.pool, &account.id, &b.path).await? {
                local_boxes.push(existing);
            } else {
                local_boxes.push(b);
            }
        }
        report.mailboxes_synced = local_boxes.len();

        for mb in local_boxes {
            if self.cancelled.load(Ordering::SeqCst) {
                break;
            }
            // JMAP mailbox id == path we stored? We stored path=name; the JMAP id
            // is in remote list — match by name.
            let remote = remote_boxes.iter().find(|r| r.name == mb.path);
            let jmap_id = remote
                .map(|r| r.id.clone())
                .unwrap_or_else(|| mb.path.clone());
            let filter = json_filter(&jmap_id);
            match jmap::email_query(&session, &creds, filter, 0, 200).await {
                Ok((ids, _)) => {
                    if let Ok(emails) = jmap::email_get(&session, &creds, &ids).await {
                        for e in emails {
                            if let Some(mut m) = jmap::email_to_message(&e, &account.id, &mb.id) {
                                m.mailbox_id = mb.id.clone();
                                match repo::upsert_message(&self.pool, &m).await {
                                    Ok(_) => report.messages_added += 1,
                                    Err(err) => report.errors.push(err.to_string()),
                                }
                            }
                        }
                    }
                }
                Err(e) => report.errors.push(format!("{}: {}", mb.path, e)),
            }
            repo::refresh_mailbox_counts(&self.pool, &mb.id).await.ok();
        }
        Ok(())
    }

    /// Flush queued outgoing messages.
    pub async fn flush_outbox(&self) -> Result<usize> {
        repo::requeue_sending(&self.pool).await?;
        // Include previously-failed items for retry (bounded attempts).
        let all = repo::list_outbox_items(&self.pool, None).await?;
        let items: Vec<_> = all
            .into_iter()
            .filter(|i| i.status == "queued" || (i.status == "failed" && i.attempts < 8))
            .collect();
        let mut sent = 0;
        for item in items {
            let account = match repo::get_account(&self.pool, &item.account_id).await {
                Ok(a) => a,
                Err(_) => {
                    repo::mark_outbox_failed(&self.pool, &item.id, "account missing").await?;
                    continue;
                }
            };
            // Resolve identity email.
            let identity = if let Some(iid) = &item.identity_id {
                repo::list_identities(&self.pool, &account.id)
                    .await?
                    .into_iter()
                    .find(|i| &i.id == iid)
            } else {
                repo::list_identities(&self.pool, &account.id)
                    .await?
                    .into_iter()
                    .find(|i| i.is_default)
            };
            let identity = match identity {
                Some(i) => i,
                None => {
                    repo::mark_outbox_failed(&self.pool, &item.id, "no identity").await?;
                    continue;
                }
            };
            let from = crate::utils::EmailAddress::new(&identity.name, &identity.email);
            match smtp::send_account(&account, &from, &item.message, &self.pool).await {
                Ok(()) => {
                    repo::mark_outbox_sent(&self.pool, &item.id).await?;
                    sent += 1;
                }
                Err(e) => {
                    repo::mark_outbox_failed(&self.pool, &item.id, &e.to_string()).await?;
                }
            }
        }
        Ok(sent)
    }

    /// Sync all enabled accounts sequentially (bounded concurrency = 2).
    pub async fn sync_all(&self) -> Vec<SyncReport> {
        let accounts = match repo::list_accounts(&self.pool).await {
            Ok(a) => a,
            Err(_) => return vec![],
        };
        let mut reports = Vec::new();
        for account in accounts.into_iter().filter(|a| a.enabled) {
            if self.cancelled.load(Ordering::SeqCst) {
                break;
            }
            match self.sync_account(&account).await {
                Ok(r) => reports.push(r),
                Err(e) => reports.push(SyncReport {
                    account_id: account.id,
                    errors: vec![e.to_string()],
                    ..Default::default()
                }),
            }
        }
        // Flush outbox after sync.
        let _ = self.flush_outbox().await;
        reports
    }
}

fn json_filter(mailbox_id: &str) -> serde_json::Value {
    serde_json::json!({"inMailbox": mailbox_id})
}

async fn jmap_token(account: &Account) -> Result<String> {
    let auth = AuthMethod::parse(&account.auth_method);
    if auth == AuthMethod::OAuth2 {
        let presets = crate::authentication::oauth2::presets();
        let cfg = presets
            .iter()
            .find(|p| {
                account
                    .oauth_provider
                    .as_deref()
                    .map(|n| p.name.contains(n) || n.contains(p.name.as_str()))
                    .unwrap_or(false)
            })
            .ok_or_else(|| StrikerError::Auth("unknown OAuth provider".into()))?;
        crate::authentication::oauth2::access_token(&account.id, cfg).await
    } else {
        crate::authentication::credentials::get_secret(
            &account.id,
            crate::authentication::credentials::KIND_PASSWORD,
        )?
        .ok_or_else(|| StrikerError::Auth("no credentials stored".into()))
    }
}

async fn kv_get_u64(pool: &SqlitePool, key: &str) -> Result<Option<u64>> {
    Ok(repo::kv_get(pool, key).await?.and_then(|v| v.parse().ok()))
}

async fn kv_set_u64(pool: &SqlitePool, key: &str, v: u64) -> Result<()> {
    repo::kv_set(pool, key, &v.to_string()).await
}

fn is_offline_error(msg: &str) -> bool {
    let m = msg.to_lowercase();
    m.contains("timed out")
        || m.contains("connection refused")
        || m.contains("network is unreachable")
        || m.contains("dns")
        || m.contains("no route to host")
}

async fn maybe_notify(
    settings: &Arc<tokio::sync::RwLock<AppSettings>>,
    account: &Account,
    msg: &crate::email::model::Message,
) {
    let s = settings.read().await;
    if !s.notifications_enabled {
        return;
    }
    if !s.notification_accounts.is_empty() && !s.notification_accounts.contains(&account.id) {
        return;
    }
    if msg.is_read || msg.is_draft {
        return;
    }
    let title = format!("{} — {}", account.name, msg.sender_display());
    let _ = crate::notifications::desktop::notify_new_email(
        "Striker",
        &title,
        &format!("{}\n{}", msg.subject, msg.snippet),
        s.privacy_hide_snippet,
    );
}

pub fn stamp() -> String {
    now_rfc3339()
}
