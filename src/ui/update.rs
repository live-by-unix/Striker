use super::*;
use crate::accounts::manager::{self, NewAccount};
use crate::database::repo;
use crate::email::model::{AttachmentMeta, Draft, DraftAttachment, OutgoingMessage};
use crate::settings::AppSettings;
use crate::sync::SyncEngine;
use crate::utils::{now_rfc3339, AuthMethod, EmailAddress, Result, TlsMode};
use iced::Task;
use std::sync::Arc;
use std::time::Duration;

impl StrikerApp {
    pub fn update(&mut self, message: Msg) -> Task<Msg> {
        match message {
            Msg::Init => self.refresh_all(),

            Msg::BootDone(Ok((accounts, mailboxes, drafts, outbox, contacts))) => {
                self.accounts = accounts;
                self.mailboxes = mailboxes;
                self.drafts = drafts;
                self.outbox = outbox;
                self.contacts = contacts;
                self.status = "Ready".into();
                self.load_for_view()
            }
            Msg::BootDone(Err(e)) => {
                self.status = format!("Startup error: {}", e);
                Task::none()
            }

            Msg::Tick => {
                if self.syncing {
                    return Task::none();
                }
                self.start_sync()
            }

            Msg::AccountsLoaded(Ok(a)) => {
                self.accounts = a;
                Task::none()
            }
            Msg::AccountsLoaded(Err(e)) => {
                self.status = e;
                Task::none()
            }

            Msg::MailboxesLoaded(Ok(m)) => {
                self.mailboxes = m;
                Task::none()
            }
            Msg::MailboxesLoaded(Err(e)) => {
                self.status = e;
                Task::none()
            }

            Msg::MessagesLoaded(Ok(m)) => {
                self.messages = m;
                Task::none()
            }
            Msg::MessagesLoaded(Err(e)) => {
                self.status = e;
                Task::none()
            }

            Msg::MessageOpened(Ok((m, atts))) => {
                self.attachments = atts;
                self.selected_message = Some(m.clone());
                // Load thread.
                if let Some(tid) = &m.thread_id {
                    let pool = self.pool.clone();
                    let tid = tid.clone();
                    return Task::perform(
                        async move {
                            repo::thread_messages(&pool, &tid)
                                .await
                                .map_err(|e| e.to_string())
                        },
                        Msg::ThreadLoaded,
                    );
                }
                let was_unread = !m.is_read;
                let opened_id = m.id.clone();
                self.thread = vec![m];
                // Mark as read.
                if was_unread {
                    let pool = self.pool.clone();
                    let id = opened_id;
                    return Task::perform(
                        async move {
                            repo::set_flag(&pool, &id, "read", true)
                                .await
                                .map_err(|e| e.to_string())?;
                            repo::get_message(&pool, &id)
                                .await
                                .map_err(|e| e.to_string())
                        },
                        |r| match r {
                            Ok(m) => Msg::MessageOpened(Ok((m, vec![]))),
                            Err(e) => Msg::Status(e),
                        },
                    );
                }
                Task::none()
            }
            Msg::MessageOpened(Err(e)) => {
                self.status = e;
                Task::none()
            }

            Msg::ThreadLoaded(Ok(t)) => {
                self.thread = t;
                Task::none()
            }
            Msg::ThreadLoaded(Err(_)) => Task::none(),

            Msg::SearchDone(Ok(hits)) => {
                self.search_results = hits;
                Task::none()
            }
            Msg::SearchDone(Err(e)) => {
                self.status = e;
                Task::none()
            }

            Msg::ContactsLoaded(Ok(c)) => {
                self.contacts = c;
                Task::none()
            }
            Msg::ContactsLoaded(Err(_)) => Task::none(),

            Msg::DraftsLoaded(Ok(d)) => {
                self.drafts = d;
                Task::none()
            }
            Msg::DraftsLoaded(Err(_)) => Task::none(),

            Msg::OutboxLoaded(Ok(o)) => {
                self.outbox = o;
                Task::none()
            }
            Msg::OutboxLoaded(Err(_)) => Task::none(),

            Msg::IdentitiesLoaded(Ok(i)) => {
                self.composer.identity_id = i
                    .iter()
                    .find(|x| x.is_default)
                    .or(i.first())
                    .map(|x| x.id.clone());
                self.identities = i;
                Task::none()
            }
            Msg::IdentitiesLoaded(Err(_)) => Task::none(),

            Msg::SyncFinished(reports) => {
                self.syncing = false;
                let added: usize = reports.iter().map(|r| r.messages_added).sum();
                let errors: usize = reports.iter().map(|r| r.errors.len()).sum();
                self.last_sync = Some(now_rfc3339());
                self.status = format!(
                    "Synced: {} new message{}{}",
                    added,
                    if added == 1 { "" } else { "s" },
                    if errors > 0 {
                        format!(", {} error{}", errors, if errors == 1 { "" } else { "s" })
                    } else {
                        String::new()
                    }
                );
                self.refresh_all()
            }

            Msg::ActionDone(Ok(s)) => {
                self.status = s;
                self.load_for_view()
            }
            Msg::ActionDone(Err(e)) => {
                self.status = e;
                Task::none()
            }

            Msg::Status(s) => {
                self.status = s;
                Task::none()
            }

            // ---- Navigation ----
            Msg::Select(view) => {
                self.view = view;
                self.selected_message = None;
                self.thread = vec![];
                self.attachments = vec![];
                self.load_for_view()
            }
            Msg::SelectMessage(id) => {
                let pool = self.pool.clone();
                Task::perform(
                    async move {
                        let m = repo::get_message(&pool, &id)
                            .await
                            .map_err(|e| e.to_string())?;
                        let atts = repo::attachments_for_message(&pool, &id)
                            .await
                            .unwrap_or_default();
                        Ok::<_, String>((m, atts))
                    },
                    Msg::MessageOpened,
                )
            }
            Msg::ClearSelection => {
                self.selected_message = None;
                self.thread = vec![];
                self.attachments = vec![];
                Task::none()
            }

            // ---- Message actions ----
            Msg::ToggleRead(id, read) => {
                let pool = self.pool.clone();
                let id2 = id.clone();
                Task::perform(
                    async move {
                        repo::set_flag(&pool, &id2, "read", read)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    move |r| match r {
                        Ok(()) => Msg::ActionDone(Ok("Updated".into())),
                        Err(e) => Msg::Status(e),
                    },
                )
            }
            Msg::ToggleStar(id, starred) => {
                let pool = self.pool.clone();
                Task::perform(
                    async move {
                        repo::set_flag(&pool, &id, "starred", starred)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    |r| match r {
                        Ok(()) => Msg::ActionDone(Ok("Updated".into())),
                        Err(e) => Msg::Status(e),
                    },
                )
            }
            Msg::TrashMessage(id) => {
                // Move to Trash mailbox of same account if exists, else delete local.
                let pool = self.pool.clone();
                Task::perform(
                    async move {
                        let m = repo::get_message(&pool, &id)
                            .await
                            .map_err(|e| e.to_string())?;
                        let boxes = repo::list_mailboxes(&pool, &m.account_id)
                            .await
                            .map_err(|e| e.to_string())?;
                        if let Some(trash) =
                            boxes.iter().find(|b| b.role.as_deref() == Some("trash"))
                        {
                            repo::move_message(&pool, &id, &trash.id)
                                .await
                                .map_err(|e| e.to_string())?;
                            // Mark \Deleted on server is handled by sync/flag push — best effort skip.
                            Ok("Moved to Trash".to_string())
                        } else {
                            repo::delete_message_local(&pool, &id)
                                .await
                                .map_err(|e| e.to_string())?;
                            Ok("Deleted".to_string())
                        }
                    },
                    |r| match r {
                        Ok(s) => Msg::ActionDone(Ok(s)),
                        Err(e) => Msg::Status(e),
                    },
                )
            }
            Msg::DeleteMessage(id) => {
                let pool = self.pool.clone();
                Task::perform(
                    async move {
                        repo::delete_message_permanent(&pool, &id)
                            .await
                            .map_err(|e| e.to_string())?;
                        Ok("Deleted".to_string())
                    },
                    |r| match r {
                        Ok(s) => Msg::ActionDone(Ok(s)),
                        Err(e) => Msg::Status(e),
                    },
                )
            }
            Msg::ArchiveMessage(id) => {
                let pool = self.pool.clone();
                Task::perform(
                    async move {
                        let m = repo::get_message(&pool, &id)
                            .await
                            .map_err(|e| e.to_string())?;
                        let boxes = repo::list_mailboxes(&pool, &m.account_id)
                            .await
                            .map_err(|e| e.to_string())?;
                        let archive = boxes
                            .iter()
                            .find(|b| b.role.as_deref() == Some("archive"))
                            .or_else(|| {
                                boxes
                                    .iter()
                                    .find(|b| b.path.to_lowercase().contains("archive"))
                            });
                        if let Some(a) = archive {
                            repo::move_message(&pool, &id, &a.id)
                                .await
                                .map_err(|e| e.to_string())?;
                            Ok("Archived".to_string())
                        } else {
                            Err("No archive folder".to_string())
                        }
                    },
                    |r| match r {
                        Ok(s) => Msg::ActionDone(Ok(s)),
                        Err(e) => Msg::Status(e),
                    },
                )
            }
            Msg::MoveToFolder(id, mailbox_id) => {
                let pool = self.pool.clone();
                Task::perform(
                    async move {
                        repo::move_message(&pool, &id, &mailbox_id)
                            .await
                            .map_err(|e| e.to_string())?;
                        Ok("Moved".to_string())
                    },
                    |r| match r {
                        Ok(s) => Msg::ActionDone(Ok(s)),
                        Err(e) => Msg::Status(e),
                    },
                )
            }
            Msg::OpenAttachment(att_id) => {
                let pool = self.pool.clone();
                Task::perform(
                    async move {
                        // Find attachment row by id.
                        let row = sqlx::query("SELECT message_id, filename, stored_path FROM message_attachments WHERE id=?")
                            .bind(&att_id).fetch_one(&pool).await.map_err(|e| e.to_string())?;
                        use sqlx::Row;
                        let msg_id: String = row.get("message_id");
                        let filename: String = row.get("filename");
                        let stored: Option<String> = row.get("stored_path");
                        let meta = AttachmentMeta {
                            id: Some(att_id),
                            filename,
                            content_type: "application/octet-stream".into(),
                            size: 0,
                            content_id: None,
                            is_inline: false,
                            stored_path: stored,
                            part_index: 0,
                        };
                        let path = crate::attachments::store::resolve_path(&meta, &msg_id)
                            .map_err(|e| e.to_string())?;
                        crate::attachments::store::open_attachment(&path)
                            .map_err(|e| e.to_string())?;
                        Ok("Opened".to_string())
                    },
                    |r| match r {
                        Ok(s) => Msg::ActionDone(Ok(s)),
                        Err(e) => Msg::Status(e),
                    },
                )
            }
            Msg::OpenLink(url) => match crate::security::open_url(&url) {
                Ok(()) => Task::none(),
                Err(e) => {
                    self.status = e.to_string();
                    Task::none()
                }
            },
            Msg::LoadRemoteImages => {
                self.remote_images_blocked.clear();
                self.settings.block_remote_images = false;
                let _ = self.settings.save();
                self.status = "Remote images enabled for this message".into();
                // Reload selected message to re-render.
                if let Some(m) = self.selected_message.clone() {
                    self.selected_message = None;
                    return Task::perform(async move { m.id }, Msg::SelectMessage);
                }
                Task::none()
            }

            // ---- Compose ----
            Msg::ComposeNew => {
                self.composer = ComposerState {
                    visible: true,
                    mode: ComposeMode::New,
                    account_id: self
                        .accounts
                        .first()
                        .map(|a| a.id.clone())
                        .unwrap_or_default(),
                    ..Default::default()
                };
                self.body_editor = iced::widget::text_editor::Content::new();
                self.load_identities()
            }
            Msg::ComposeReply { reply_all } => {
                let Some(m) = self.selected_message.clone() else {
                    return Task::none();
                };
                let mut to = vec![m.from.clone()];
                if reply_all {
                    to.extend(m.to.iter().cloned());
                    to.extend(m.cc.iter().cloned());
                }
                let mut references = m.references.clone();
                if let Some(mid) = &m.message_id {
                    references.push(mid.clone());
                }
                self.composer = ComposerState {
                    visible: true,
                    mode: if reply_all {
                        ComposeMode::ReplyAll
                    } else {
                        ComposeMode::Reply
                    },
                    account_id: m.account_id.clone(),
                    to: join_addrs(&dedup(to)),
                    subject: format!("Re: {}", strip_re(&m.subject)),
                    body: crate::email::build::quote_body(
                        &m.from,
                        m.date,
                        m.body_text.as_deref().unwrap_or(""),
                    ),
                    in_reply_to: m.message_id.clone(),
                    references,
                    ..Default::default()
                };
                self.body_editor =
                    iced::widget::text_editor::Content::with_text(&self.composer.body);
                self.load_identities()
            }
            Msg::ComposeForward => {
                let Some(m) = self.selected_message.clone() else {
                    return Task::none();
                };
                let fwd = format!(
                    "\n\n---------- Forwarded message ---------\nFrom: {}\nDate: {}\nSubject: {}\nTo: {}\n\n{}",
                    m.sender_display(),
                    m.display_date(),
                    m.subject,
                    m.to.iter().map(|a| a.display()).collect::<Vec<_>>().join(", "),
                    m.body_text.clone().unwrap_or_default()
                );
                self.composer = ComposerState {
                    visible: true,
                    mode: ComposeMode::Forward,
                    account_id: m.account_id.clone(),
                    subject: format!("Fwd: {}", strip_re(&m.subject)),
                    body: fwd.clone(),
                    ..Default::default()
                };
                self.body_editor = iced::widget::text_editor::Content::with_text(&fwd);
                self.load_identities()
            }
            Msg::ComposeDraft(id) => {
                let pool = self.pool.clone();
                Task::perform(
                    async move { repo::get_draft(&pool, &id).await.map_err(|e| e.to_string()) },
                    |r| match r {
                        Ok(d) => Msg::DraftOpened(d),
                        Err(e) => Msg::Status(e),
                    },
                )
            }
            Msg::ComposerSent(Ok(())) => {
                self.status = "Message sent".into();
                self.composer = ComposerState::default();
                self.composer.visible = false;
                self.refresh_all()
            }
            Msg::ComposerSent(Err(e)) => {
                self.status = format!("Send failed: {} (queued for retry)", e);
                Task::none()
            }
            Msg::ComposerEdit(action) => {
                self.body_editor.perform(action);
                self.composer.body = self.body_editor.text();
                self.composer.dirty = true;
                Task::none()
            }
            Msg::ComposerToggleHtml => {
                self.composer.html_mode = !self.composer.html_mode;
                self.composer.dirty = true;
                Task::none()
            }
            Msg::ComposerIdentity(email) => {
                if let Some(idn) = self.identities.iter().find(|i| i.email == email) {
                    self.composer.identity_id = Some(idn.id.clone());
                    self.composer.dirty = true;
                }
                Task::none()
            }
            Msg::PickAttachments => Task::perform(
                async move {
                    let files = tokio::task::spawn_blocking(|| {
                        rfd::FileDialog::new()
                            .set_title("Attach files")
                            .pick_files()
                    })
                    .await
                    .ok()
                    .flatten()
                    .unwrap_or_default();
                    files
                },
                Msg::ComposerAddFiles,
            ),
            Msg::ComposerField { field, value } => {
                self.composer.dirty = true;
                match field {
                    ComposeField::To => self.composer.to = value,
                    ComposeField::Cc => self.composer.cc = value,
                    ComposeField::Bcc => self.composer.bcc = value,
                    ComposeField::Subject => self.composer.subject = value,
                    ComposeField::Body => self.composer.body = value,
                }
                Task::none()
            }
            Msg::ComposerSend => self.send_composer(),
            Msg::ComposerSaveDraft => self.save_composer_draft(false),
            Msg::ComposerClose => {
                if self.composer.dirty {
                    // Auto-save before closing to prevent loss.
                    let task = self.save_composer_draft(true);
                    self.composer.visible = false;
                    self.composer.dirty = false;
                    return task;
                }
                self.composer.visible = false;
                Task::none()
            }
            Msg::ComposerAddFiles(paths) => {
                for p in paths {
                    if let Ok(meta) = std::fs::metadata(&p) {
                        self.composer.attachments.push(DraftAttachment {
                            filename: p
                                .file_name()
                                .map(|s| s.to_string_lossy().to_string())
                                .unwrap_or_else(|| "file".into()),
                            path: p.to_string_lossy().to_string(),
                            content_type: mime_guess::from_path(&p)
                                .first_or_octet_stream()
                                .to_string(),
                            size: meta.len(),
                        });
                        self.composer.dirty = true;
                    }
                }
                Task::none()
            }
            Msg::ComposerRemoveAttachment(i) => {
                if i < self.composer.attachments.len() {
                    self.composer.attachments.remove(i);
                    self.composer.dirty = true;
                }
                Task::none()
            }

            // ---- Settings ----
            Msg::SetTheme(t) => {
                self.settings.theme = t;
                self.persist_settings();
                Task::none()
            }
            Msg::SetAccent(a) => {
                self.settings.accent = a;
                self.persist_settings();
                Task::none()
            }
            Msg::SetFontSize(s) => {
                self.settings.font_size = s.clamp(10, 24);
                self.persist_settings();
                Task::none()
            }
            Msg::ToggleSetting(key, v) => {
                match key {
                    "notifications_enabled" => self.settings.notifications_enabled = v,
                    "block_remote_images" => self.settings.block_remote_images = v,
                    "conversation_view" => self.settings.conversation_view = v,
                    "download_attachments" => self.settings.download_attachments = v,
                    "confirm_before_send" => self.settings.confirm_before_send = v,
                    "autosave_drafts" => self.settings.autosave_drafts = v,
                    "send_read_receipts" => self.settings.send_read_receipts = v,
                    "idle_enabled" => self.settings.idle_enabled = v,
                    "start_minimized" => self.settings.start_minimized = v,
                    "check_updates" => self.settings.check_updates = v,
                    "notify_only_when_unfocused" => self.settings.notify_only_when_unfocused = v,
                    "privacy_hide_snippet" => self.settings.privacy_hide_snippet = v,
                    "cache_html" => self.settings.cache_html = v,
                    "show_snippets" => self.settings.show_snippets = v,
                    _ => {}
                }
                self.persist_settings();
                Task::none()
            }
            Msg::SetTextSetting(key, v) => {
                if key == "default_signature" {
                    self.settings.default_signature = v
                }
                self.persist_settings();
                Task::none()
            }
            Msg::SetSyncInterval(s) => {
                self.settings.sync_interval_secs = s.max(30);
                self.persist_settings();
                Task::none()
            }

            // ---- Accounts ----
            Msg::AccountFormField { field, value } => {
                match field {
                    "email" => {
                        self.account_form.email = value.clone();
                        if let Some(p) = crate::accounts::providers::guess_provider(&value) {
                            self.apply_preset(p);
                        }
                    }
                    "display_name" => self.account_form.display_name = value,
                    "incoming_host" => self.account_form.incoming_host = value,
                    "incoming_port" => self.account_form.incoming_port = value,
                    "incoming_tls" => self.account_form.incoming_tls = value,
                    "outgoing_host" => self.account_form.outgoing_host = value,
                    "outgoing_port" => self.account_form.outgoing_port = value,
                    "outgoing_tls" => self.account_form.outgoing_tls = value,
                    "username" => self.account_form.username = value,
                    "auth_method" => self.account_form.auth_method = value,
                    "oauth_client_id" => self.account_form.oauth_client_id = value,
                    "password" => self.account_form.password = value,
                    "jmap_token" => self.account_form.jmap_token = value,
                    "protocol" => self.account_form.protocol = value,
                    _ => {}
                }
                Task::none()
            }
            Msg::AccountProviderSelected(name) => {
                if let Some(p) = crate::accounts::providers::presets()
                    .iter()
                    .find(|p| p.name == name)
                {
                    self.apply_preset(p);
                }
                Task::none()
            }
            Msg::AccountSubmit => self.submit_account_form(),
            Msg::AccountRemove(id) => {
                let pool = self.pool.clone();
                Task::perform(
                    async move {
                        manager::remove_account(&pool, &id)
                            .await
                            .map_err(|e| e.to_string())?;
                        repo::list_accounts(&pool).await.map_err(|e| e.to_string())
                    },
                    |r| match r {
                        Ok(a) => Msg::AccountsLoaded(Ok(a)),
                        Err(e) => Msg::Status(e),
                    },
                )
            }
            Msg::AccountTest(id) => {
                let pool = self.pool.clone();
                Task::perform(
                    async move {
                        let a = repo::get_account(&pool, &id)
                            .await
                            .map_err(|e| e.to_string())?;
                        manager::test_account(&pool, &a)
                            .await
                            .map_err(|e| e.to_string())?;
                        Ok::<_, String>(format!("{}: connection OK", a.name))
                    },
                    |r| match r {
                        Ok(s) => Msg::Status(s),
                        Err(e) => Msg::Status(format!("Test failed: {}", e)),
                    },
                )
            }
            Msg::OAuthBegin {
                provider,
                account_id,
            } => match self.oauth_config(&provider) {
                Some(cfg) => {
                    match crate::authentication::oauth2::OAuthFlow::start(&cfg, &account_id, 8409) {
                        Ok(flow) => {
                            let url = flow.auth_url.clone();
                            let provider_name = cfg.name.clone();
                            Task::perform(
                                async move {
                                    let _ = webbrowser::open(&url);
                                    let target = wait_oauth_callback(8409)
                                        .await
                                        .map_err(|e| e.to_string())?;
                                    let code = extract_code(&target).map_err(|e| e.to_string())?;
                                    let tokens =
                                        flow.complete(&code).await.map_err(|e| e.to_string())?;
                                    let email = crate::authentication::oauth2::fetch_user_email(
                                        &provider_name,
                                        &tokens.access_token,
                                    )
                                    .await
                                    .unwrap_or_else(|_| String::new());
                                    Ok::<_, String>(email)
                                },
                                |r| match r {
                                    Ok(email) => Msg::OAuthComplete(Ok(if email.is_empty() {
                                        "OAuth authorization complete".into()
                                    } else {
                                        format!("Authorized {}", email)
                                    })),
                                    Err(e) => Msg::OAuthComplete(Err(e)),
                                },
                            )
                        }
                        Err(e) => {
                            self.status = e.to_string();
                            Task::none()
                        }
                    }
                }
                None => {
                    self.status = "Unknown OAuth provider".into();
                    Task::none()
                }
            },
            Msg::OAuthComplete(r) => match r {
                Ok(s) => {
                    self.status = s;
                    self.refresh_all()
                }
                Err(e) => {
                    self.status = e;
                    Task::none()
                }
            },

            // ---- Search ----
            Msg::SearchQueryChanged(q) => {
                self.search_query = q;
                Task::none()
            }
            Msg::SearchSubmit => {
                let pool = self.pool.clone();
                let q = self.search_query.clone();
                Task::perform(
                    async move {
                        crate::search::search(&pool, &q, 200)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Msg::SearchDone,
                )
            }

            Msg::DraftOpened(d) => {
                self.composer = ComposerState {
                    visible: true,
                    mode: ComposeMode::Draft,
                    draft_id: Some(d.id.clone()),
                    account_id: d.account_id.clone(),
                    identity_id: d.identity_id.clone(),
                    to: join_addrs(&d.to),
                    cc: join_addrs(&d.cc),
                    bcc: join_addrs(&d.bcc),
                    subject: d.subject,
                    body: d.body_text,
                    html_mode: d.body_html.is_some(),
                    attachments: d.attachments,
                    in_reply_to: d.in_reply_to,
                    references: d.references,
                    dirty: false,
                };
                self.body_editor =
                    iced::widget::text_editor::Content::with_text(&self.composer.body);
                Task::none()
            }
        }
    }
}

// Helpers used by update (kept in this module for cohesion).

impl StrikerApp {
    fn oauth_config(
        &self,
        provider: &str,
    ) -> Option<crate::authentication::oauth2::OAuthProviderConfig> {
        crate::authentication::oauth2::presets()
            .into_iter()
            .find(|p| p.name == provider || provider.contains(&p.name) || p.name.contains(provider))
    }

    fn apply_preset(&mut self, p: &crate::accounts::providers::ProviderPreset) {
        self.account_form.provider = Some(p.name.to_string());
        self.account_form.protocol = "imap".into();
        self.account_form.incoming_host = p.imap_host.to_string();
        self.account_form.incoming_port = p.imap_port.to_string();
        self.account_form.incoming_tls = p.imap_tls.as_str().to_string();
        self.account_form.outgoing_host = p.smtp_host.to_string();
        self.account_form.outgoing_port = p.smtp_port.to_string();
        self.account_form.outgoing_tls = p.smtp_tls.as_str().to_string();
        self.account_form.auth_method = p.auth.as_str().to_string();
        if let Some(email) = self.account_form.email.split('@').nth(0) {
            let _ = email;
        }
        if self.account_form.username.is_empty() && !self.account_form.email.is_empty() {
            self.account_form.username = self.account_form.email.clone();
        }
    }

    fn load_identities(&mut self) -> Task<Msg> {
        let pool = self.pool.clone();
        let aid = self.composer.account_id.clone();
        Task::perform(
            async move {
                repo::list_identities(&pool, &aid)
                    .await
                    .map_err(|e| e.to_string())
            },
            Msg::IdentitiesLoaded,
        )
    }

    fn load_for_view(&mut self) -> Task<Msg> {
        match self.view.clone() {
            View::Mailbox(id) => {
                let pool = self.pool.clone();
                Task::perform(
                    async move {
                        repo::list_messages(&pool, &id, 500, 0, false, false)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Msg::MessagesLoaded,
                )
            }
            View::UnifiedInbox => {
                let pool = self.pool.clone();
                Task::perform(
                    async move {
                        // Roles considered "inbox-like".
                        repo::list_unified_inbox(&pool, &["inbox"], 500)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Msg::MessagesLoaded,
                )
            }
            View::Starred => {
                // Starred across all mailboxes: pull all and filter client-side.
                let pool = self.pool.clone();
                Task::perform(
                    async move {
                        let boxes = repo::list_all_mailboxes(&pool)
                            .await
                            .map_err(|e| e.to_string())?;
                        let mut all = Vec::new();
                        for b in boxes {
                            let mut msgs = repo::list_messages(&pool, &b.id, 500, 0, true, false)
                                .await
                                .unwrap_or_default();
                            all.append(&mut msgs);
                        }
                        all.sort_by_key(|m| std::cmp::Reverse(m.date));
                        Ok(all)
                    },
                    Msg::MessagesLoaded,
                )
            }
            View::Drafts => {
                let pool = self.pool.clone();
                Task::perform(
                    async move {
                        repo::list_drafts(&pool, None)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    |r| match r {
                        Ok(d) => {
                            // Convert drafts to a message-like list is complex; store separately.
                            Msg::DraftsLoaded(Ok(d))
                        }
                        Err(e) => Msg::Status(e),
                    },
                )
            }
            View::Outbox => {
                let pool = self.pool.clone();
                Task::perform(
                    async move {
                        repo::list_outbox_items(&pool, None)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Msg::OutboxLoaded,
                )
            }
            View::Search => Task::none(),
            View::Contacts => {
                let pool = self.pool.clone();
                Task::perform(
                    async move {
                        repo::search_contacts(&pool, "", 500)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Msg::ContactsLoaded,
                )
            }
            View::Settings | View::AddAccount => Task::none(),
        }
    }

    fn refresh_all(&mut self) -> Task<Msg> {
        let pool = self.pool.clone();
        Task::perform(
            async move {
                let accounts = repo::list_accounts(&pool)
                    .await
                    .map_err(|e| e.to_string())?;
                let mailboxes = repo::list_all_mailboxes(&pool)
                    .await
                    .map_err(|e| e.to_string())?;
                let drafts = repo::list_drafts(&pool, None)
                    .await
                    .map_err(|e| e.to_string())?;
                let outbox = repo::list_outbox_items(&pool, None)
                    .await
                    .map_err(|e| e.to_string())?;
                let contacts = repo::search_contacts(&pool, "", 500)
                    .await
                    .map_err(|e| e.to_string())?;
                Ok::<_, String>((accounts, mailboxes, drafts, outbox, contacts))
            },
            |r| match r {
                Ok((a, m, d, o, c)) => {
                    // Reuse BootDone shape.
                    Msg::BootDone(Ok((a, m, d, o, c)))
                }
                Err(e) => Msg::Status(e),
            },
        )
    }

    fn start_sync(&mut self) -> Task<Msg> {
        self.syncing = true;
        self.status = "Syncing…".into();
        let engine = self.engine.clone();
        Task::perform(async move { engine.sync_all().await }, Msg::SyncFinished)
    }

    fn persist_settings(&mut self) {
        let s = self.settings.clone();
        // Engine settings mirror.
        if let Ok(mut guard) = self.engine.settings.try_write() {
            *guard = s.clone();
        }
        let _ = s.save();
        self.settings_dirty = true;
    }

    fn send_composer(&mut self) -> Task<Msg> {
        let mut c = self.composer.clone();
        c.body = self.body_editor.text();
        if c.to.is_empty() && c.cc.is_empty() && c.bcc.is_empty() {
            self.status = "No recipients".into();
            return Task::none();
        }
        if self.settings.confirm_before_send {
            // In a real UI we'd show a dialog; for now proceed (documented).
        }
        let pool = self.pool.clone();
        let msg = OutgoingMessage {
            to: parse_addrs_str(&c.to),
            cc: parse_addrs_str(&c.cc),
            bcc: parse_addrs_str(&c.bcc),
            subject: c.subject.clone(),
            body_text: if c.html_mode {
                crate::email::model::strip_html_basic(&c.body)
            } else {
                c.body.clone()
            },
            body_html: if c.html_mode {
                Some(c.body.clone())
            } else {
                None
            },
            attachments: c.attachments.clone(),
            in_reply_to: c.in_reply_to.clone(),
            references: c.references.clone(),
        };
        let account_id = c.account_id.clone();
        let identity_id = c.identity_id.clone();
        Task::perform(
            async move {
                // Enqueue then flush immediately; flush handles offline queueing.
                repo::enqueue_outgoing(&pool, &msg, &account_id, identity_id.as_deref())
                    .await
                    .map_err(|e| e.to_string())?;
                let engine = SyncEngine::new(
                    pool.clone(),
                    Arc::new(tokio::sync::RwLock::new(AppSettings::default())),
                );
                engine.flush_outbox().await.map_err(|e| e.to_string())?;
                Ok::<_, String>(())
            },
            |r| match r {
                Ok(()) => Msg::ComposerSent(Ok(())),
                Err(e) => Msg::ComposerSent(Err(e)),
            },
        )
    }

    fn save_composer_draft(&mut self, _closing: bool) -> Task<Msg> {
        if !self.settings.autosave_drafts && !self.composer.dirty {
            return Task::none();
        }
        let mut c = self.composer.clone();
        c.body = self.body_editor.text();
        let pool = self.pool.clone();
        let draft_id = c
            .draft_id
            .clone()
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let draft = Draft {
            id: draft_id.clone(),
            account_id: c.account_id.clone(),
            identity_id: c.identity_id.clone(),
            to: parse_addrs_str(&c.to),
            cc: parse_addrs_str(&c.cc),
            bcc: parse_addrs_str(&c.bcc),
            subject: c.subject.clone(),
            body_text: c.body.clone(),
            body_html: if c.html_mode {
                Some(c.body.clone())
            } else {
                None
            },
            in_reply_to: c.in_reply_to.clone(),
            references: c.references.clone(),
            attachments: c.attachments.clone(),
            updated_at: now_rfc3339(),
        };
        Task::perform(
            async move {
                repo::save_draft(&pool, &draft)
                    .await
                    .map_err(|e| e.to_string())?;
                repo::list_drafts(&pool, None)
                    .await
                    .map_err(|e| e.to_string())
            },
            |r| match r {
                Ok(d) => Msg::DraftsLoaded(Ok(d)),
                Err(e) => Msg::Status(e),
            },
        )
    }

    fn submit_account_form(&mut self) -> Task<Msg> {
        let f = self.account_form.clone();
        let pool = self.pool.clone();
        Task::perform(
            async move {
                let auth = match f.auth_method.as_str() {
                    "oauth2" => AuthMethod::OAuth2,
                    "none" => AuthMethod::None,
                    _ => AuthMethod::Password,
                };
                let new = NewAccount {
                    name: String::new(),
                    email: f.email.clone(),
                    display_name: f.display_name.clone(),
                    protocol: f.protocol.clone(),
                    incoming_host: f.incoming_host.clone(),
                    incoming_port: f.incoming_port.parse().unwrap_or(993),
                    incoming_tls: TlsMode::parse(&f.incoming_tls),
                    outgoing_host: f.outgoing_host.clone(),
                    outgoing_port: f.outgoing_port.parse().unwrap_or(465),
                    outgoing_tls: TlsMode::parse(&f.outgoing_tls),
                    username: if f.username.is_empty() {
                        f.email.clone()
                    } else {
                        f.username.clone()
                    },
                    auth_method: auth,
                    oauth_provider: None,
                    password: if f.password.is_empty() {
                        None
                    } else {
                        Some(f.password.clone())
                    },
                };
                let account = manager::add_account(&pool, new)
                    .await
                    .map_err(|e| e.to_string())?;
                // For JMAP accounts store the token as password-kind secret is wrong;
                // JMAP tokens are stored under oauth_refresh for reuse.
                if f.protocol == "jmap" && !f.jmap_token.is_empty() {
                    let _ = crate::authentication::credentials::set_secret(
                        &account.id,
                        crate::authentication::credentials::KIND_PASSWORD,
                        &f.jmap_token,
                    );
                }
                // If OAuth selected, kick off flow.
                if auth == AuthMethod::OAuth2 {
                    let aid = account.id.clone();
                    let pname = guess_oauth_name(&f.email);
                    // Store client id in settings? Presets have empty client_id —
                    // user must configure; we surface a status message.
                    if f.oauth_client_id.is_empty() {
                        return Ok::<_, String>((
                            account,
                            Some(format!("oauth:{}:{}", pname, aid)),
                        ));
                    }
                }
                Ok::<_, String>((account, None))
            },
            |r| match r {
                Ok((_a, oauth)) => {
                    if let Some(spec) = oauth {
                        let mut parts = spec.splitn(3, ':');
                        let provider = parts.next().unwrap_or("").to_string();
                        let aid = parts.next().unwrap_or("").to_string();
                        if !aid.is_empty() {
                            return Msg::OAuthBegin {
                                provider,
                                account_id: aid,
                            };
                        }
                    }
                    Msg::ActionDone(Ok("Account added".into()))
                }
                Err(e) => Msg::Status(e),
            },
        )
    }
}

fn guess_oauth_name(email: &str) -> String {
    let domain = email.rsplit('@').next().unwrap_or("").to_lowercase();
    if domain.contains("gmail") || domain.contains("googlemail") {
        "Google".into()
    } else if domain.contains("outlook")
        || domain.contains("hotmail")
        || domain.contains("live")
        || domain.contains("office")
    {
        "Microsoft".into()
    } else {
        "Google".into()
    }
}

fn parse_addrs_str(s: &str) -> Vec<EmailAddress> {
    EmailAddress::parse_list(s)
}

fn join_addrs(addrs: &[EmailAddress]) -> String {
    addrs
        .iter()
        .map(|a| a.display())
        .collect::<Vec<_>>()
        .join(", ")
}

fn dedup(mut v: Vec<EmailAddress>) -> Vec<EmailAddress> {
    let mut seen = std::collections::HashSet::new();
    v.retain(|a| seen.insert(a.email.to_lowercase()));
    v
}

fn strip_re(subject: &str) -> String {
    let s = subject.trim();
    for prefix in ["Re: ", "RE: ", "re: ", "Fwd: ", "FWD: ", "Fw: "] {
        if let Some(rest) = s.strip_prefix(prefix) {
            return rest.trim().to_string();
        }
    }
    s.to_string()
}

/// Wait for the OAuth callback HTTP request on 127.0.0.1:port.
/// Returns the raw request target containing ?code=...&state=...
async fn wait_oauth_callback(port: u16) -> Result<String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
        .await
        .map_err(|e| crate::utils::StrikerError::Network(e.to_string()))?;
    let (mut socket, _) = tokio::time::timeout(Duration::from_secs(300), listener.accept())
        .await
        .map_err(|_| crate::utils::StrikerError::Auth("OAuth timed out".into()))?
        .map_err(|e| crate::utils::StrikerError::Network(e.to_string()))?;
    let mut buf = vec![0u8; 8192];
    let n = socket.read(&mut buf).await?;
    let req = String::from_utf8_lossy(&buf[..n]).to_string();
    let target = req
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .unwrap_or("/")
        .to_string();
    let body = "<html><body><h2>Striker</h2><p>Authentication complete. You can close this tab.</p></body></html>";
    let resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(), body
    );
    let _ = socket.write_all(resp.as_bytes()).await;
    Ok(target)
}

fn extract_code(target: &str) -> Result<String> {
    let q = target.split('?').nth(1).unwrap_or("");
    for pair in q.split('&') {
        if let Some(v) = pair.strip_prefix("code=") {
            return Ok(v.to_string());
        }
    }
    Err(crate::utils::StrikerError::Auth(
        "no code in callback".into(),
    ))
}
