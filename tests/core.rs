use striker::email::build::build_message;
use striker::email::model::{
    derive_thread_id, strip_html_basic, DraftAttachment, Message, OutgoingMessage,
};
use striker::email::parse::parse_message;
use striker::email::thread::{match_parent_thread, thread_messages, thread_root_subject};
use striker::security::sanitize::{extract_links, is_safe_url, sanitize_html};
use striker::utils::EmailAddress;

const SIMPLE_EMAIL: &str = "From: Alice Example <alice@example.com>\r\n\
To: Bob <bob@example.org>\r\n\
Cc: Carol <carol@example.net>\r\n\
Subject: Hello there\r\n\
Message-ID: <msg-1@example.com>\r\n\
Date: Mon, 01 Jan 2024 10:00:00 +0000\r\n\
In-Reply-To: <parent@example.com>\r\n\
References: <root@example.com> <parent@example.com>\r\n\
MIME-Version: 1.0\r\n\
Content-Type: text/plain; charset=utf-8\r\n\
\r\n\
This is the body of the message.\r\n\
It has two lines.\r\n";

const MULTIPART_EMAIL: &str = "From: =?UTF-8?B?Sm9zw6k=?= <joe@example.com>\r\n\
To: team@example.com\r\n\
Subject: Multipart test\r\n\
Message-ID: <mp-1@example.com>\r\n\
MIME-Version: 1.0\r\n\
Content-Type: multipart/mixed; boundary=\"BOUNDARY42\"\r\n\
\r\n\
--BOUNDARY42\r\n\
Content-Type: text/plain; charset=utf-8\r\n\
\r\n\
Plain part body.\r\n\
--BOUNDARY42\r\n\
Content-Type: text/html; charset=utf-8\r\n\
\r\n\
<html><body><p>HTML part</p><script>alert(1)</script></body></html>\r\n\
--BOUNDARY42\r\n\
Content-Type: application/pdf; name=\"doc.pdf\"\r\n\
Content-Disposition: attachment; filename=\"doc.pdf\"\r\n\
Content-Transfer-Encoding: base64\r\n\
\r\n\
JVBERi0xLjQK\r\n\
--BOUNDARY42--\r\n";

#[test]
fn parse_simple_message() {
    let p = parse_message(SIMPLE_EMAIL.as_bytes(), "acc1", "mb1", Some(7)).unwrap();
    let m = &p.message;
    assert_eq!(m.subject, "Hello there");
    assert_eq!(m.from.email, "alice@example.com");
    assert_eq!(m.from.name, "Alice Example");
    assert_eq!(m.to.len(), 1);
    assert_eq!(m.to[0].email, "bob@example.org");
    assert_eq!(m.cc.len(), 1);
    assert_eq!(m.message_id.as_deref(), Some("msg-1@example.com"));
    assert_eq!(m.in_reply_to.as_deref(), Some("parent@example.com"));
    assert_eq!(m.references, vec!["root@example.com", "parent@example.com"]);
    assert_eq!(m.uid, Some(7));
    assert!(m.body_text.as_deref().unwrap().contains("two lines"));
}

#[test]
fn parse_thread_id_from_references() {
    let p = parse_message(SIMPLE_EMAIL.as_bytes(), "acc1", "mb1", None).unwrap();
    let tid = p.message.thread_id.clone().unwrap();
    assert!(!tid.is_empty());
}

#[test]
fn parse_multipart_with_attachment() {
    let p = parse_message(MULTIPART_EMAIL.as_bytes(), "acc1", "mb1", Some(3)).unwrap();
    let m = &p.message;
    assert_eq!(m.subject, "Multipart test");
    assert!(m.has_attachments);
    assert!(!p.attachments.is_empty());
    let att = &p.attachments[0];
    assert_eq!(att.meta.filename, "doc.pdf");
    assert!(att.body.starts_with(b"%PDF"));
}

#[test]
fn parse_malformed_does_not_panic() {
    let garbage = b"\x00\x01\x02 not an email \xff\xfe";
    let res = parse_message(garbage, "a", "m", None);
    // Either parses leniently or errors cleanly — must not panic.
    let _ = res;
}

#[test]
fn build_and_parse_roundtrip() {
    let from = EmailAddress::new("Alice", "alice@example.com");
    let msg = OutgoingMessage {
        to: vec![EmailAddress::new("Bob", "bob@example.org")],
        cc: vec![],
        bcc: vec![],
        subject: "Round trip".into(),
        body_text: "Hello Bob,\n\nThis is a test.".into(),
        body_html: Some("<p>Hello Bob</p>".into()),
        attachments: vec![],
        in_reply_to: Some("<orig@example.com>".into()),
        references: vec!["<root@example.com>".into()],
    };
    let raw = build_message(&from, &msg, "example.com").unwrap();
    let p = parse_message(&raw, "acc1", "mb1", None).unwrap();
    assert_eq!(p.message.subject, "Round trip");
    assert_eq!(p.message.from.email, "alice@example.com");
    assert_eq!(p.message.to[0].email, "bob@example.org");
    assert_eq!(p.message.in_reply_to.as_deref(), Some("orig@example.com"));
    assert!(p
        .message
        .body_text
        .as_deref()
        .unwrap()
        .contains("This is a test"));
}

#[test]
fn build_rejects_no_recipients() {
    let from = EmailAddress::new("", "a@b.com");
    let msg = OutgoingMessage {
        to: vec![],
        cc: vec![],
        bcc: vec![],
        subject: "x".into(),
        body_text: "y".into(),
        body_html: None,
        attachments: vec![],
        in_reply_to: None,
        references: vec![],
    };
    assert!(build_message(&from, &msg, "b.com").is_err());
}

#[test]
fn build_with_attachment() {
    let dir = std::env::temp_dir();
    let path = dir.join("striker_test_attach.txt");
    std::fs::write(&path, "attachment body contents").unwrap();
    let from = EmailAddress::new("", "a@b.com");
    let msg = OutgoingMessage {
        to: vec![EmailAddress::new("", "c@d.com")],
        cc: vec![],
        bcc: vec![],
        subject: "with file".into(),
        body_text: "see attached".into(),
        body_html: None,
        attachments: vec![DraftAttachment {
            filename: "note.txt".into(),
            path: path.to_string_lossy().to_string(),
            content_type: "text/plain".into(),
            size: 22,
        }],
        in_reply_to: None,
        references: vec![],
    };
    let raw = build_message(&from, &msg, "b.com").unwrap();
    let p = parse_message(&raw, "a", "m", None).unwrap();
    assert!(p.message.has_attachments);
    assert_eq!(p.attachments.len(), 1);
    assert_eq!(p.attachments[0].meta.filename, "note.txt");
    assert!(p.attachments[0].body.windows(4).any(|w| w == b"body"));
    let _ = std::fs::remove_file(&path);
}

fn sample_message(
    id: &str,
    thread: Option<&str>,
    subject: &str,
    in_reply: Option<&str>,
) -> Message {
    Message {
        id: id.into(),
        account_id: "a1".into(),
        mailbox_id: "m1".into(),
        uid: Some(1),
        message_id: Some(format!("<{}@x>", id)),
        thread_id: thread.map(|t| t.to_string()),
        subject: subject.into(),
        from: EmailAddress::new("", "a@b.com"),
        to: vec![],
        cc: vec![],
        bcc: vec![],
        reply_to: vec![],
        date: None,
        snippet: String::new(),
        has_attachments: false,
        is_read: false,
        is_starred: false,
        is_draft: false,
        is_answered: false,
        flags: vec![],
        size: 0,
        body_text: None,
        body_html: None,
        in_reply_to: in_reply.map(|s| s.to_string()),
        references: vec![],
    }
}

#[test]
fn threading_helpers() {
    let m1 = sample_message("1", Some("t1"), "Hello", None);
    let m2 = sample_message("2", Some("t1"), "Re: Hello", Some("<1@x>"));
    let threads = thread_messages(&[m1.clone(), m2.clone()]);
    assert_eq!(threads.len(), 1);
    assert_eq!(threads[0].1.len(), 2);

    assert_eq!(thread_root_subject("Re: Fwd: Hello"), "Hello");
    let known: std::collections::HashSet<String> = ["1@x".to_string()].into_iter().collect();
    assert_eq!(
        match_parent_thread(Some("<1@x>"), &[], &known).as_deref(),
        Some("1@x")
    );
    let _ = derive_thread_id(Some("<x@y>"), None, &[]);
    let _ = strip_html_basic("<p>hi</p>");
}

#[test]
fn sanitize_strips_scripts_and_tracks_remote() {
    let dirty = r#"<html><body><p onclick="x()">Hi</p><script>alert(1)</script><img src="https://evil.example/x.png"><a href="javascript:alert(1)">bad</a></body></html>"#;
    let out = sanitize_html(dirty, true);
    assert!(!out.html.contains("<script"));
    assert!(!out.html.contains("onclick"));
    assert!(!out.html.contains("javascript:"));
    assert!(!out.html.contains("<img"));
    assert!(out.html.contains("striker-blocked-img"));
    assert!(!out.remote_urls.is_empty());
}

#[test]
fn sanitize_allows_data_images() {
    let out = sanitize_html(r#"<img src="data:image/png;base64,AAAA">"#, false);
    assert!(out.html.contains("data:image"));
}

#[test]
fn link_extraction_and_url_safety() {
    let html = r#"<a href="https://example.com/path">x</a><a href="javascript:alert(1)">y</a>"#;
    let links = extract_links(html);
    assert!(links.iter().any(|l| l.contains("example.com")));
    assert!(is_safe_url("https://example.com"));
    assert!(!is_safe_url("javascript:alert(1)"));
    assert!(!is_safe_url("file:///etc/passwd"));
}
