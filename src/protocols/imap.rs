use crate::authentication::{self, credentials};
use crate::email::model::{Mailbox, Message};
use crate::email::parse::parse_message;
use crate::utils::{now_rfc3339, AuthMethod, Result, StrikerError, TlsMode};
use async_imap::imap_proto::Address as ProtoAddress;
use async_imap::types::{Fetch, Flag};
use async_imap::{Client, Session};
use futures::StreamExt;
use std::fmt;
use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

/// A connected, authenticated IMAP session.
pub struct ImapSession {
    pub session: Session<ImapIo>,
    pub capabilities: Vec<String>,
}

/// Unified IO stream: TLS-wrapped or plaintext TCP (tokio AsyncRead/AsyncWrite).
pub enum ImapIo {
    Tls(Box<tokio_rustls::client::TlsStream<TcpStream>>),
    Plain(TcpStream),
}

impl fmt::Debug for ImapIo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImapIo::Tls(_) => f.write_str("ImapIo::Tls"),
            ImapIo::Plain(_) => f.write_str("ImapIo::Plain"),
        }
    }
}

impl AsyncRead for ImapIo {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.get_mut() {
            ImapIo::Tls(s) => Pin::new(&mut **s).poll_read(cx, buf),
            ImapIo::Plain(s) => Pin::new(s).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for ImapIo {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            ImapIo::Tls(s) => Pin::new(&mut **s).poll_write(cx, buf),
            ImapIo::Plain(s) => Pin::new(s).poll_write(cx, buf),
        }
    }
    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            ImapIo::Tls(s) => Pin::new(&mut **s).poll_flush(cx),
            ImapIo::Plain(s) => Pin::new(s).poll_flush(cx),
        }
    }
    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            ImapIo::Tls(s) => Pin::new(&mut **s).poll_shutdown(cx),
            ImapIo::Plain(s) => Pin::new(s).poll_shutdown(cx),
        }
    }
}

fn rustls_config() -> Result<Arc<rustls::ClientConfig>> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let cfg = rustls::ClientConfig::builder_with_provider(std::sync::Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|e| StrikerError::Network(format!("TLS config: {}", e)))?
    .with_root_certificates(roots)
    .with_no_client_auth();
    Ok(Arc::new(cfg))
}

async fn tls_connect(host: &str, port: u16) -> Result<tokio_rustls::client::TlsStream<TcpStream>> {
    let tcp = TcpStream::connect((host, port))
        .await
        .map_err(|e| StrikerError::Network(format!("connect {}:{}: {}", host, port, e)))?;
    tls_connect_stream(tcp, host).await
}

async fn tls_connect_stream(
    tcp: TcpStream,
    host: &str,
) -> Result<tokio_rustls::client::TlsStream<TcpStream>> {
    let server_name = rustls::pki_types::ServerName::try_from(host.to_string())
        .map_err(|_| StrikerError::InvalidInput(format!("invalid server name {}", host)))?;
    let connector = TlsConnector::from(rustls_config()?);
    connector
        .connect(server_name, tcp)
        .await
        .map_err(|e| StrikerError::Network(format!("TLS handshake with {}: {}", host, e)))
}

async fn plain_connect(host: &str, port: u16) -> Result<TcpStream> {
    TcpStream::connect((host, port))
        .await
        .map_err(|e| StrikerError::Network(format!("connect {}:{}: {}", host, port, e)))
}

/// Connect to an IMAP server and authenticate.
pub async fn connect(
    host: &str,
    port: u16,
    tls: TlsMode,
    username: &str,
    auth: AuthMethod,
    account_id: &str,
    oauth_provider: Option<&str>,
) -> Result<ImapSession> {
    match tls {
        TlsMode::Implicit => {
            let tls_stream = tls_connect(host, port).await?;
            let mut client = Client::new(ImapIo::Tls(Box::new(tls_stream)));
            read_greeting(&mut client).await?;
            let session = authenticate(client, username, auth, account_id, oauth_provider).await?;
            finish(session).await
        }
        TlsMode::StartTls => {
            let tcp = plain_connect(host, port).await?;
            let mut client = Client::new(ImapIo::Plain(tcp));
            read_greeting(&mut client).await?;
            client
                .run_command_and_check_ok("STARTTLS", None)
                .await
                .map_err(|e| StrikerError::Imap(format!("STARTTLS failed: {}", e)))?;
            let io = client.into_inner();
            let tcp = match io {
                ImapIo::Plain(t) => t,
                ImapIo::Tls(_) => unreachable!(),
            };
            let tls_stream = tls_connect_stream(tcp, host).await?;
            let client = Client::new(ImapIo::Tls(Box::new(tls_stream)));
            // No greeting is sent after STARTTLS; go straight to authentication.
            let session = authenticate(client, username, auth, account_id, oauth_provider).await?;
            finish(session).await
        }
        TlsMode::None => {
            let tcp = plain_connect(host, port).await?;
            let mut client = Client::new(ImapIo::Plain(tcp));
            read_greeting(&mut client).await?;
            let session = authenticate(client, username, auth, account_id, oauth_provider).await?;
            finish(session).await
        }
    }
}

async fn read_greeting(client: &mut Client<ImapIo>) -> Result<()> {
    client
        .read_response()
        .await
        .map_err(|e| StrikerError::Imap(e.to_string()))?
        .ok_or_else(|| StrikerError::Imap("server closed connection".into()))?;
    Ok(())
}

async fn finish(mut session: Session<ImapIo>) -> Result<ImapSession> {
    let caps = session
        .capabilities()
        .await
        .map(|c| c.iter().map(|cap| format!("{:?}", cap)).collect())
        .unwrap_or_default();
    Ok(ImapSession {
        session,
        capabilities: caps,
    })
}

struct XOAuth2 {
    user: String,
    token: String,
    sent: bool,
}

impl async_imap::Authenticator for XOAuth2 {
    type Response = Vec<u8>;
    fn process(&mut self, _challenge: &[u8]) -> Self::Response {
        if self.sent {
            return Vec::new();
        }
        self.sent = true;
        format!("user={}\x01auth=Bearer {}\x01\x01", self.user, self.token).into_bytes()
    }
}

async fn authenticate(
    client: Client<ImapIo>,
    username: &str,
    auth: AuthMethod,
    account_id: &str,
    oauth_provider: Option<&str>,
) -> Result<Session<ImapIo>> {
    match auth {
        AuthMethod::OAuth2 => {
            let provider_name = oauth_provider.unwrap_or("");
            let presets = authentication::oauth2::presets();
            let cfg = presets
                .iter()
                .find(|p| provider_name.contains(&p.name) || p.name.contains(provider_name))
                .ok_or_else(|| StrikerError::Auth("unknown OAuth provider".into()))?;
            let token = authentication::oauth2::access_token(account_id, cfg).await?;
            client
                .authenticate(
                    "XOAUTH2",
                    XOAuth2 {
                        user: username.to_string(),
                        token,
                        sent: false,
                    },
                )
                .await
                .map_err(|(e, _)| StrikerError::Auth(format!("IMAP OAuth2 failed: {}", e)))
        }
        AuthMethod::Password | AuthMethod::None => {
            let password = credentials::get_secret(account_id, credentials::KIND_PASSWORD)?
                .unwrap_or_default();
            client
                .login(username, &password)
                .await
                .map_err(|(e, _)| StrikerError::Auth(format!("IMAP login failed: {}", e)))
        }
    }
}

fn name_to_mailbox(account_id: &str, n: &async_imap::types::Name) -> Mailbox {
    let path = n.name().to_string();
    let name = path
        .rsplit(['/', '.'])
        .next()
        .unwrap_or(path.as_str())
        .to_string();
    let attrs: Vec<String> = n
        .attributes()
        .iter()
        .map(|a| format!("{:?}", a).to_lowercase())
        .collect();
    let parent = path.rfind(['/', '.']).map(|i| path[..i].to_string());
    Mailbox {
        id: uuid::Uuid::new_v4().to_string(),
        account_id: account_id.to_string(),
        name,
        path: path.clone(),
        delimiter: n.delimiter().unwrap_or("/").to_string(),
        attributes: attrs.clone(),
        unread_count: 0,
        total_count: 0,
        uid_validity: None,
        uid_next: None,
        highest_mod_seq: None,
        role: guess_role(&path, &attrs),
        parent_path: parent,
    }
}

fn guess_role(path: &str, attrs: &[String]) -> Option<String> {
    let p = path.to_lowercase();
    if attrs.iter().any(|a| a.contains("sent")) || p.contains("sent") {
        Some("sent".into())
    } else if attrs.iter().any(|a| a.contains("draft")) || p.contains("draft") {
        Some("drafts".into())
    } else if attrs
        .iter()
        .any(|a| a.contains("trash") || a.contains("deleted"))
        || p.contains("trash")
        || p.contains("deleted")
        || p.contains("bin")
    {
        Some("trash".into())
    } else if attrs
        .iter()
        .any(|a| a.contains("junk") || a.contains("spam"))
        || p.contains("junk")
        || p.contains("spam")
    {
        Some("spam".into())
    } else if attrs.iter().any(|a| a.contains("archive")) || p.contains("archive") {
        Some("archive".into())
    } else if p == "inbox" || attrs.iter().any(|a| a.contains("inbox")) {
        Some("inbox".into())
    } else {
        None
    }
}

/// List all mailboxes on the server.
pub async fn list_mailboxes(
    session: &mut Session<ImapIo>,
    account_id: &str,
) -> Result<Vec<Mailbox>> {
    let mut out = Vec::new();
    let mut stream = session
        .list(None::<&str>, None::<&str>)
        .await
        .map_err(|e| StrikerError::Imap(e.to_string()))?;
    while let Some(name) = stream.next().await {
        let name = name.map_err(|e| StrikerError::Imap(e.to_string()))?;
        out.push(name_to_mailbox(account_id, &name));
    }
    Ok(out)
}

/// Get STATUS (exists/uidvalidity/uidnext) for a mailbox without selecting it.
pub async fn mailbox_status(session: &mut Session<ImapIo>, path: &str) -> Result<(u32, u64, u64)> {
    let mb = session
        .status(path, "(MESSAGES UIDVALIDITY UIDNEXT UNSEEN RECENT)")
        .await
        .map_err(|e| StrikerError::Imap(e.to_string()))?;
    let uid_validity = mb.uid_validity.map(|v| v as u64).unwrap_or(0);
    let uid_next = mb.uid_next.map(|v| v as u64).unwrap_or(0);
    Ok((mb.exists, uid_validity, uid_next))
}

const META_FETCH_QUERY: &str = "UID FLAGS INTERNALDATE RFC822.SIZE ENVELOPE BODY.PEEK[HEADER]";

/// Fetch metadata for a UID set in the currently selected mailbox.
pub async fn fetch_metadata(session: &mut Session<ImapIo>, uid_set: &str) -> Result<Vec<Message>> {
    let mut out = Vec::new();
    let mut stream = session
        .uid_fetch(uid_set, META_FETCH_QUERY)
        .await
        .map_err(|e| StrikerError::Imap(e.to_string()))?;
    while let Some(item) = stream.next().await {
        let fetch = item.map_err(|e| StrikerError::Imap(e.to_string()))?;
        if let Some(m) = fetch_to_message_meta(&fetch, "", "") {
            out.push(m);
        }
    }
    Ok(out)
}

/// Fetch full raw message for a single UID.
pub async fn fetch_raw(session: &mut Session<ImapIo>, uid: u32) -> Result<Vec<u8>> {
    let mut stream = session
        .uid_fetch(uid.to_string(), "UID RFC822")
        .await
        .map_err(|e| StrikerError::Imap(e.to_string()))?;
    while let Some(item) = stream.next().await {
        let fetch = item.map_err(|e| StrikerError::Imap(e.to_string()))?;
        if let Some(body) = fetch.body() {
            return Ok(body.to_vec());
        }
    }
    Err(StrikerError::NotFound(format!("message uid {}", uid)))
}

/// Convert an IMAP Fetch into our Message model (metadata only).
pub fn fetch_to_message_meta(fetch: &Fetch, account_id: &str, mailbox_id: &str) -> Option<Message> {
    let uid = fetch.uid;
    let flags: Vec<String> = fetch.flags().map(|f| flag_str(&f).to_string()).collect();

    let envelope = fetch.envelope();
    let subject = envelope
        .and_then(|e| e.subject.as_ref())
        .map(|s| String::from_utf8_lossy(s).to_string())
        .unwrap_or_default();
    let from = envelope
        .and_then(|e| e.from.as_ref())
        .and_then(|v| v.first())
        .map(addr_to_email)
        .unwrap_or_default();
    let to = envelope
        .and_then(|e| e.to.as_ref())
        .map(|v| v.iter().map(addr_to_email).collect())
        .unwrap_or_default();
    let cc = envelope
        .and_then(|e| e.cc.as_ref())
        .map(|v| v.iter().map(addr_to_email).collect())
        .unwrap_or_default();
    let bcc = envelope
        .and_then(|e| e.bcc.as_ref())
        .map(|v| v.iter().map(addr_to_email).collect())
        .unwrap_or_default();
    let reply_to = envelope
        .and_then(|e| e.reply_to.as_ref())
        .map(|v| v.iter().map(addr_to_email).collect())
        .unwrap_or_default();
    let message_id = envelope
        .and_then(|e| e.message_id.as_ref())
        .map(|m| String::from_utf8_lossy(m).to_string());

    let header_text = fetch
        .header()
        .map(|h| String::from_utf8_lossy(h).to_string())
        .unwrap_or_default();

    let in_reply_to = extract_header(&header_text, "In-Reply-To");
    let references: Vec<String> = extract_header(&header_text, "References")
        .map(|r| r.split_whitespace().map(|s| s.to_string()).collect())
        .unwrap_or_default();

    let thread_id = crate::email::model::derive_thread_id(
        message_id.as_deref(),
        in_reply_to.as_deref(),
        &references,
    );
    let thread_id = if thread_id.is_empty() {
        message_id.clone()
    } else {
        Some(thread_id)
    };

    let is_read = flags.iter().any(|f| f == "seen");
    let is_starred = flags.iter().any(|f| f == "flagged");
    let is_draft = flags.iter().any(|f| f == "draft");
    let is_answered = flags.iter().any(|f| f == "answered");

    let size = fetch.size.unwrap_or(0) as u64;
    let date = fetch.internal_date().map(|d| d.with_timezone(&chrono::Utc));

    Some(Message {
        id: uuid::Uuid::new_v4().to_string(),
        account_id: account_id.to_string(),
        mailbox_id: mailbox_id.to_string(),
        uid,
        message_id,
        thread_id,
        subject,
        from,
        to,
        cc,
        bcc,
        reply_to,
        date,
        snippet: String::new(),
        has_attachments: false,
        is_read,
        is_starred,
        is_draft,
        is_answered,
        flags,
        size,
        body_text: None,
        body_html: None,
        in_reply_to,
        references,
    })
}

fn flag_str(f: &Flag<'_>) -> &'static str {
    match f {
        Flag::Seen => "seen",
        Flag::Flagged => "flagged",
        Flag::Answered => "answered",
        Flag::Draft => "draft",
        Flag::Deleted => "deleted",
        Flag::Recent => "recent",
        Flag::MayCreate => "*",
        Flag::Custom(_) => "custom",
    }
}

fn addr_to_email(a: &ProtoAddress<'_>) -> crate::utils::EmailAddress {
    let name = a
        .name
        .as_ref()
        .map(|n| String::from_utf8_lossy(n).to_string())
        .unwrap_or_default();
    let mailbox = a
        .mailbox
        .as_ref()
        .map(|m| String::from_utf8_lossy(m).to_string())
        .unwrap_or_default();
    let host = a
        .host
        .as_ref()
        .map(|h| String::from_utf8_lossy(h).to_string())
        .unwrap_or_default();
    let email = if host.is_empty() {
        mailbox
    } else {
        format!("{}@{}", mailbox, host)
    };
    crate::utils::EmailAddress::new(name, email)
}

fn extract_header(header_text: &str, name: &str) -> Option<String> {
    let mut current: Option<String> = None;
    for line in header_text.lines() {
        if line.starts_with(' ') || line.starts_with('\t') {
            if let Some(ref mut v) = current {
                v.push(' ');
                v.push_str(line.trim());
            }
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case(name) {
                current = Some(v.trim().to_string());
            } else {
                current = None;
            }
        } else {
            current = None;
        }
    }
    current.filter(|s| !s.is_empty())
}

/// Map a Striker flag name to an IMAP flag.
pub fn imap_flag(name: &str) -> String {
    match name.to_lowercase().as_str() {
        "read" | "seen" => "\\Seen".into(),
        "starred" | "flagged" => "\\Flagged".into(),
        "answered" => "\\Answered".into(),
        "draft" => "\\Draft".into(),
        "deleted" => "\\Deleted".into(),
        other => format!("\\{}", other),
    }
}

/// Set or clear flags on messages by UID.
pub async fn set_flags(
    session: &mut Session<ImapIo>,
    uids: &[u32],
    add: &[&str],
    remove: &[&str],
) -> Result<()> {
    if uids.is_empty() {
        return Ok(());
    }
    let uid_set = uids
        .iter()
        .map(|u| u.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let mut query = String::new();
    if !add.is_empty() {
        let flags: Vec<String> = add.iter().map(|f| imap_flag(f)).collect();
        query.push_str(&format!("+FLAGS.SILENT ({}) ", flags.join(" ")));
    }
    if !remove.is_empty() {
        let flags: Vec<String> = remove.iter().map(|f| imap_flag(f)).collect();
        query.push_str(&format!("-FLAGS.SILENT ({})", flags.join(" ")));
    }
    if query.is_empty() {
        return Ok(());
    }
    let stream = session
        .uid_store(&uid_set, query.trim_end())
        .await
        .map_err(|e| StrikerError::Imap(e.to_string()))?;
    futures::pin_mut!(stream);
    while stream.next().await.is_some() {}
    Ok(())
}

/// Move messages to another mailbox (UID MOVE if available, else COPY+STORE \Deleted+EXPUNGE).
pub async fn move_messages(
    session: &mut Session<ImapIo>,
    uids: &[u32],
    dest: &str,
    has_move: bool,
) -> Result<()> {
    if uids.is_empty() {
        return Ok(());
    }
    let uid_set = uids
        .iter()
        .map(|u| u.to_string())
        .collect::<Vec<_>>()
        .join(",");
    if has_move {
        session
            .uid_mv(&uid_set, dest)
            .await
            .map_err(|e| StrikerError::Imap(e.to_string()))?;
    } else {
        session
            .uid_copy(&uid_set, dest)
            .await
            .map_err(|e| StrikerError::Imap(e.to_string()))?;
        set_flags(session, uids, &[], &["deleted"]).await?;
        expunge(session).await?;
    }
    Ok(())
}

/// Append a raw RFC822 message to a mailbox (e.g. Sent or Drafts).
pub async fn append_message(
    session: &mut Session<ImapIo>,
    mailbox: &str,
    raw: &[u8],
    flags: Option<&[&str]>,
) -> Result<()> {
    let flag_str = flags.map(|fs| {
        let inner: Vec<String> = fs.iter().map(|f| imap_flag(f)).collect();
        format!("({})", inner.join(" "))
    });
    session
        .append(mailbox, flag_str.as_deref(), None::<&str>, raw)
        .await
        .map_err(|e| StrikerError::Imap(e.to_string()))
}

/// Permanently remove messages marked \Deleted.
pub async fn expunge(session: &mut Session<ImapIo>) -> Result<()> {
    let stream = session
        .expunge()
        .await
        .map_err(|e| StrikerError::Imap(e.to_string()))?;
    futures::pin_mut!(stream);
    while stream.next().await.is_some() {}
    Ok(())
}

/// Delete mailbox.
pub async fn delete_mailbox(session: &mut Session<ImapIo>, path: &str) -> Result<()> {
    session
        .delete(path)
        .await
        .map_err(|e| StrikerError::Imap(e.to_string()))
}

/// Rename mailbox.
pub async fn rename_mailbox(session: &mut Session<ImapIo>, from: &str, to: &str) -> Result<()> {
    session
        .rename(from, to)
        .await
        .map_err(|e| StrikerError::Imap(e.to_string()))
}

/// Create mailbox.
pub async fn create_mailbox(session: &mut Session<ImapIo>, path: &str) -> Result<()> {
    session
        .create(path)
        .await
        .map_err(|e| StrikerError::Imap(e.to_string()))
}

/// Search UIDs matching an IMAP search query.
pub async fn uid_search(session: &mut Session<ImapIo>, query: &str) -> Result<Vec<u32>> {
    let set = session
        .uid_search(query)
        .await
        .map_err(|e| StrikerError::Imap(e.to_string()))?;
    Ok(set.into_iter().collect())
}

/// Parse a full raw message into Message + attachments.
pub fn parse_raw(
    raw: &[u8],
    account_id: &str,
    mailbox_id: &str,
    uid: Option<u32>,
) -> Result<crate::email::parse::ParsedMessage> {
    parse_message(raw, account_id, mailbox_id, uid)
}

/// Store a full parsed message into the DB (used by sync engine).
pub async fn store_parsed(
    pool: &sqlx::SqlitePool,
    parsed: &crate::email::parse::ParsedMessage,
) -> Result<()> {
    crate::database::repo::upsert_message(pool, &parsed.message).await?;
    crate::database::repo::delete_attachments_for_message(pool, &parsed.message.id).await?;
    let metas: Vec<crate::email::model::AttachmentMeta> =
        parsed.attachments.iter().map(|a| a.meta.clone()).collect();
    crate::database::repo::insert_attachments(pool, &parsed.message.id, &metas).await?;
    let dir = crate::utils::paths::attachments_for_message(&parsed.message.id)?;
    for (i, att) in parsed.attachments.iter().enumerate() {
        let fname = format!("{:03}_{}", i, sanitize_filename(&att.meta.filename));
        let path = dir.join(fname);
        if let Ok(mut f) = std::fs::File::create(&path) {
            use std::io::Write;
            let _ = f.write_all(&att.body);
        }
    }
    let _ = crate::database::repo::upsert_contact(
        pool,
        &parsed.message.from.name,
        &parsed.message.from.email,
        "email",
        Some(&parsed.message.account_id),
    )
    .await;
    Ok(())
}

fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Check server capabilities string list for a feature.
pub fn has_capability(caps: &[String], cap: &str) -> bool {
    caps.iter()
        .any(|c| c.to_uppercase().starts_with(&cap.to_uppercase()))
}

pub fn now_stamp() -> String {
    now_rfc3339()
}
