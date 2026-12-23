use chrono::Utc;
use sqlx::sqlite::SqlitePoolOptions;
use sqlx::SqlitePool;
use striker::database::repo;
use striker::email::model::{
    Account, AttachmentMeta, Draft, Identity, Mailbox, Message, OutgoingMessage,
};
use striker::utils::EmailAddress;

async fn test_pool() -> SqlitePool {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    pool
}

fn account(id: &str) -> Account {
    Account {
        id: id.into(),
        name: "Test".into(),
        email: "me@example.com".into(),
        display_name: "Me".into(),
        protocol: "imap".into(),
        incoming_host: "imap.example.com".into(),
        incoming_port: 993,
        incoming_tls: "implicit".into(),
        outgoing_host: "smtp.example.com".into(),
        outgoing_port: 465,
        outgoing_tls: "implicit".into(),
        username: "me@example.com".into(),
        auth_method: "password".into(),
        oauth_provider: None,
        enabled: true,
        sync_interval_secs: 300,
        created_at: "2024-01-01T00:00:00Z".into(),
        last_sync_at: None,
    }
}

fn mailbox(id: &str, account_id: &str, path: &str, role: &str) -> Mailbox {
    Mailbox {
        id: id.into(),
        account_id: account_id.into(),
        name: path.into(),
        path: path.into(),
        delimiter: "/".into(),
        attributes: vec![],
        unread_count: 0,
        total_count: 0,
        uid_validity: Some(1),
        uid_next: Some(1),
        highest_mod_seq: None,
        role: Some(role.into()),
        parent_path: None,
    }
}

fn message(
    id: &str,
    account_id: &str,
    mailbox_id: &str,
    uid: u32,
    subject: &str,
    body: &str,
) -> Message {
    Message {
        id: id.into(),
        account_id: account_id.into(),
        mailbox_id: mailbox_id.into(),
        uid: Some(uid),
        message_id: Some(format!("<{}@x>", id)),
        thread_id: Some(format!("thread-{}", id)),
        subject: subject.into(),
        from: EmailAddress::new("Sender", "sender@example.com"),
        to: vec![EmailAddress::new("", "me@example.com")],
        cc: vec![],
        bcc: vec![],
        reply_to: vec![],
        date: Some(Utc::now()),
        snippet: subject.into(),
        has_attachments: false,
        is_read: false,
        is_starred: false,
        is_draft: false,
        is_answered: false,
        flags: vec![],
        size: 100,
        body_text: Some(body.into()),
        body_html: None,
        in_reply_to: None,
        references: vec![],
    }
}

#[tokio::test]
async fn account_and_mailbox_crud() {
    let pool = test_pool().await;
    repo::insert_account(&pool, &account("a1")).await.unwrap();
    let accs = repo::list_accounts(&pool).await.unwrap();
    assert_eq!(accs.len(), 1);
    assert_eq!(
        repo::get_account(&pool, "a1").await.unwrap().email,
        "me@example.com"
    );

    repo::upsert_mailbox(&pool, &mailbox("mb1", "a1", "INBOX", "inbox"))
        .await
        .unwrap();
    repo::upsert_mailbox(&pool, &mailbox("mb2", "a1", "Sent", "sent"))
        .await
        .unwrap();
    let mbs = repo::list_mailboxes(&pool, "a1").await.unwrap();
    assert_eq!(mbs.len(), 2);
    assert!(repo::mailbox_by_path(&pool, "a1", "INBOX")
        .await
        .unwrap()
        .is_some());

    repo::update_mailbox_counts(&pool, "mb1", 3, 10)
        .await
        .unwrap();
    let mb = repo::get_mailbox(&pool, "mb1").await.unwrap();
    assert_eq!(mb.unread_count, 3);
    assert_eq!(mb.total_count, 10);

    repo::delete_account(&pool, "a1").await.unwrap();
    assert!(repo::list_accounts(&pool).await.unwrap().is_empty());
}

#[tokio::test]
async fn identity_crud() {
    let pool = test_pool().await;
    repo::insert_account(&pool, &account("a1")).await.unwrap();
    let idn = Identity {
        id: "i1".into(),
        account_id: "a1".into(),
        name: "Me".into(),
        email: "me@example.com".into(),
        is_default: true,
    };
    repo::upsert_identity(&pool, &idn).await.unwrap();
    let ids = repo::list_identities(&pool, "a1").await.unwrap();
    assert_eq!(ids.len(), 1);
    let def = repo::default_identity(&pool, "a1").await.unwrap();
    assert_eq!(def.email, "me@example.com");
}

#[tokio::test]
async fn message_store_flags_move_search() {
    let pool = test_pool().await;
    repo::insert_account(&pool, &account("a1")).await.unwrap();
    repo::upsert_mailbox(&pool, &mailbox("mb1", "a1", "INBOX", "inbox"))
        .await
        .unwrap();
    repo::upsert_mailbox(&pool, &mailbox("mb2", "a1", "Archive", "archive"))
        .await
        .unwrap();

    let m1 = message(
        "m1",
        "a1",
        "mb1",
        1,
        "Quarterly report",
        "revenue grew 20 percent",
    );
    let m2 = message("m2", "a1", "mb1", 2, "Lunch?", "want to get lunch tomorrow");
    repo::upsert_message(&pool, &m1).await.unwrap();
    repo::upsert_message(&pool, &m2).await.unwrap();

    // Dedup: upsert same uid again should not duplicate.
    let mut m1b = m1.clone();
    m1b.is_read = true;
    repo::upsert_message(&pool, &m1b).await.unwrap();

    let msgs = repo::list_messages(&pool, "mb1", 50, 0, false, false)
        .await
        .unwrap();
    assert_eq!(msgs.len(), 2);
    assert!(msgs.iter().any(|m| m.is_read));

    // Flags.
    repo::set_flag(&pool, "m2", "starred", true).await.unwrap();
    let starred = repo::list_messages(&pool, "mb1", 50, 0, true, false)
        .await
        .unwrap();
    assert_eq!(starred.len(), 1);
    assert_eq!(starred[0].id, "m2");

    // Move.
    repo::move_message(&pool, "m2", "mb2").await.unwrap();
    assert_eq!(
        repo::list_messages(&pool, "mb1", 50, 0, false, false)
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        repo::list_messages(&pool, "mb2", 50, 0, false, false)
            .await
            .unwrap()
            .len(),
        1
    );

    // Search (FTS5).
    let hits = repo::search(&pool, "revenue", 10).await.unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].subject, "Quarterly report");
    let hits2 = repo::search(&pool, "lunch", 10).await.unwrap();
    assert_eq!(hits2.len(), 1);

    // Unread count refresh: mb1's only message is read; mb2 holds the unread one.
    repo::refresh_mailbox_counts(&pool, "mb1").await.unwrap();
    repo::refresh_mailbox_counts(&pool, "mb2").await.unwrap();
    let mb1 = repo::get_mailbox(&pool, "mb1").await.unwrap();
    let mb2 = repo::get_mailbox(&pool, "mb2").await.unwrap();
    assert_eq!(mb1.unread_count, 0);
    assert_eq!(mb2.unread_count, 1);
}

#[tokio::test]
async fn attachments_and_drafts() {
    let pool = test_pool().await;
    repo::insert_account(&pool, &account("a1")).await.unwrap();
    repo::upsert_mailbox(&pool, &mailbox("mb1", "a1", "INBOX", "inbox"))
        .await
        .unwrap();
    let m = message("m1", "a1", "mb1", 1, "Files", "attached");
    repo::upsert_message(&pool, &m).await.unwrap();

    let atts = vec![AttachmentMeta {
        id: None,
        filename: "a.pdf".into(),
        content_type: "application/pdf".into(),
        size: 1234,
        content_id: None,
        is_inline: false,
        stored_path: None,
        part_index: 0,
    }];
    repo::insert_attachments(&pool, "m1", &atts).await.unwrap();
    let got = repo::attachments_for_message(&pool, "m1").await.unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].filename, "a.pdf");

    let draft = Draft {
        id: "d1".into(),
        account_id: "a1".into(),
        identity_id: None,
        to: vec![EmailAddress::new("", "x@y.com")],
        cc: vec![],
        bcc: vec![],
        subject: "Draft subj".into(),
        body_text: "draft body".into(),
        body_html: None,
        in_reply_to: None,
        references: vec![],
        attachments: vec![],
        updated_at: "2024-01-01T00:00:00Z".into(),
    };
    repo::save_draft(&pool, &draft).await.unwrap();
    let drafts = repo::list_drafts(&pool, Some("a1")).await.unwrap();
    assert_eq!(drafts.len(), 1);
    repo::delete_draft(&pool, "d1").await.unwrap();
    assert!(repo::list_drafts(&pool, None).await.unwrap().is_empty());
}

#[tokio::test]
async fn outbox_roundtrip() {
    let pool = test_pool().await;
    repo::insert_account(&pool, &account("a1")).await.unwrap();
    let msg = OutgoingMessage {
        to: vec![EmailAddress::new("", "to@x.com")],
        cc: vec![],
        bcc: vec![],
        subject: "queued".into(),
        body_text: "body".into(),
        body_html: None,
        attachments: vec![],
        in_reply_to: None,
        references: vec![],
    };
    let id = repo::enqueue_outgoing(&pool, &msg, "a1", Some("ident1"))
        .await
        .unwrap();
    let items = repo::list_outbox_items(&pool, Some("queued"))
        .await
        .unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].id, id);
    assert_eq!(items[0].message.subject, "queued");
    repo::mark_outbox_sent(&pool, &id).await.unwrap();
    assert!(repo::list_outbox_items(&pool, Some("queued"))
        .await
        .unwrap()
        .is_empty());
    assert_eq!(
        repo::list_outbox_items(&pool, Some("sent"))
            .await
            .unwrap()
            .len(),
        1
    );
}
