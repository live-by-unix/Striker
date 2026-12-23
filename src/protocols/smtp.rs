use crate::authentication::credentials;
use crate::email::build::build_message;
use crate::email::model::OutgoingMessage;
use crate::utils::{AuthMethod, Result, StrikerError, TlsMode};
use lettre::address::{Address as LAddress, Envelope};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};

fn smtp_envelope(from: &crate::utils::EmailAddress, msg: &OutgoingMessage) -> Result<Envelope> {
    let from_addr: LAddress = from
        .email
        .parse()
        .map_err(|e| StrikerError::InvalidInput(format!("invalid sender {}: {}", from.email, e)))?;
    let mut to = Vec::new();
    for a in msg.to.iter().chain(msg.cc.iter()).chain(msg.bcc.iter()) {
        to.push(a.email.parse::<LAddress>().map_err(|e| {
            StrikerError::InvalidInput(format!("invalid recipient {}: {}", a.email, e))
        })?);
    }
    Envelope::new(Some(from_addr), to).map_err(|e| StrikerError::Smtp(e.to_string()))
}

/// Send a message via SMTP. Returns after the server accepts it.
#[allow(clippy::too_many_arguments)]
pub async fn send(
    host: &str,
    port: u16,
    tls: TlsMode,
    username: &str,
    _auth: AuthMethod,
    account_id: &str,
    from: &crate::utils::EmailAddress,
    msg: &OutgoingMessage,
) -> Result<()> {
    let raw = build_message(from, msg, domain_of(&from.email))?;

    let password =
        credentials::get_secret(account_id, credentials::KIND_PASSWORD)?.unwrap_or_default();

    let builder = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host)
        .port(port)
        .credentials(Credentials::new(username.to_string(), password));

    let transport = match tls {
        TlsMode::Implicit => builder
            .tls(Tls::Wrapper(
                TlsParameters::new(host.to_string())
                    .map_err(|e| StrikerError::Smtp(e.to_string()))?,
            ))
            .build(),
        TlsMode::StartTls => builder
            .tls(Tls::Required(
                TlsParameters::new(host.to_string())
                    .map_err(|e| StrikerError::Smtp(e.to_string()))?,
            ))
            .build(),
        TlsMode::None => builder.tls(Tls::None).build(),
    };

    let envelope = smtp_envelope(from, msg)?;

    transport
        .send_raw(&envelope, &raw)
        .await
        .map_err(|e| StrikerError::Smtp(e.to_string()))?;

    Ok(())
}

/// Send with full account context (handles OAuth2 XOAUTH2 for SMTP).
pub async fn send_account(
    account: &crate::email::model::Account,
    identity: &crate::utils::EmailAddress,
    msg: &OutgoingMessage,
    pool: &sqlx::SqlitePool,
) -> Result<()> {
    let auth = AuthMethod::parse(&account.auth_method);
    if auth == AuthMethod::OAuth2 {
        let cfg = crate::authentication::oauth2::presets()
            .into_iter()
            .find(|p| {
                account
                    .oauth_provider
                    .as_deref()
                    .map(|n| p.name.contains(n) || n.contains(&p.name))
                    .unwrap_or(false)
            })
            .ok_or_else(|| StrikerError::Auth("unknown OAuth provider".into()))?;
        let token = crate::authentication::oauth2::access_token(&account.id, &cfg).await?;
        return send_oauth(
            &account.outgoing_host,
            account.outgoing_port,
            TlsMode::parse(&account.outgoing_tls),
            &account.username,
            &token,
            identity,
            msg,
        )
        .await;
    }

    // Password path — also append to Sent folder afterwards.
    let result = send(
        &account.outgoing_host,
        account.outgoing_port,
        TlsMode::parse(&account.outgoing_tls),
        &account.username,
        auth,
        &account.id,
        identity,
        msg,
    )
    .await;

    if result.is_ok() {
        // Best-effort: append to Sent via IMAP if configured.
        let _ = append_to_sent(account, identity, msg, pool).await;
    }
    result
}

async fn send_oauth(
    host: &str,
    port: u16,
    tls: TlsMode,
    username: &str,
    token: &str,
    from: &crate::utils::EmailAddress,
    msg: &OutgoingMessage,
) -> Result<()> {
    let raw = build_message(from, msg, domain_of(&from.email))?;

    // XOAUTH2 SASL: the "password" is the XOAUTH2 response string.
    let builder = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host)
        .port(port)
        .credentials(Credentials::new(
            username.to_string(),
            format!("user={}\x01auth=Bearer {}\x01\x01", username, token),
        ));

    let transport = match tls {
        TlsMode::Implicit => builder
            .tls(Tls::Wrapper(
                TlsParameters::new(host.to_string())
                    .map_err(|e| StrikerError::Smtp(e.to_string()))?,
            ))
            .build(),
        TlsMode::StartTls => builder
            .tls(Tls::Required(
                TlsParameters::new(host.to_string())
                    .map_err(|e| StrikerError::Smtp(e.to_string()))?,
            ))
            .build(),
        TlsMode::None => builder.tls(Tls::None).build(),
    };

    let envelope = smtp_envelope(from, msg)?;

    transport
        .send_raw(&envelope, &raw)
        .await
        .map_err(|e| StrikerError::Smtp(e.to_string()))?;
    Ok(())
}

fn domain_of(email: &str) -> &str {
    email.rsplit('@').next().unwrap_or("localhost")
}

/// Verify SMTP credentials by attempting to send a test? No — use a NOOP-ish
/// approach: connect + AUTH. lettre doesn't expose a direct "test"; we build a
/// minimal transport and try to authenticate by sending an empty mail to self?
/// Instead we do a transport-level check by attempting a send to the account's
/// own address only when `test` flag set — too invasive. We expose `test_auth`
/// which connects and authenticates using the same machinery.
pub async fn test_auth(
    host: &str,
    port: u16,
    tls: TlsMode,
    username: &str,
    auth: AuthMethod,
    account_id: &str,
    oauth_provider: Option<&str>,
) -> Result<()> {
    // Attempt a "send" with zero recipients is invalid; instead do a manual
    // SMTP dialog is not exposed by lettre. We simulate by sending a DATA-less
    // probe: use the transport to send to self if we can parse an address.
    // Pragmatic approach: lettre connects lazily on send; there is no noop.
    // We therefore verify credentials by issuing an AUTH via a raw TcpStream+rustls.
    // For simplicity and correctness, delegate to `verify_smtp_login`.
    verify_smtp_login(host, port, tls, username, auth, account_id, oauth_provider).await
}

/// Low-level SMTP AUTH verification (connect, EHLO, STARTTLS, AUTH).
async fn verify_smtp_login(
    host: &str,
    port: u16,
    tls: TlsMode,
    username: &str,
    auth: AuthMethod,
    account_id: &str,
    oauth_provider: Option<&str>,
) -> Result<()> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpStream;
    use tokio_rustls::TlsConnector;

    async fn read_reply<R: tokio::io::AsyncBufRead + Unpin>(r: &mut R) -> Result<String> {
        let mut line = String::new();
        r.read_line(&mut line).await?;
        // Multiline replies: "250-..." continue until "250 ".
        while line.len() >= 4 && &line[3..4] == "-" {
            let mut l2 = String::new();
            r.read_line(&mut l2).await?;
            line.push_str(&l2);
        }
        Ok(line)
    }

    let tcp = TcpStream::connect((host, port))
        .await
        .map_err(|e| StrikerError::Network(format!("SMTP connect {}:{}: {}", host, port, e)))?;
    let mut reader = BufReader::new(tcp);
    read_reply(&mut reader).await?; // greeting

    reader
        .get_mut()
        .write_all("EHLO striker.local\r\n".to_string().as_bytes())
        .await?;
    let ehlo = read_reply(&mut reader).await?;
    if !ehlo.starts_with("250") {
        return Err(StrikerError::Smtp(format!(
            "EHLO rejected: {}",
            ehlo.trim()
        )));
    }

    if tls == TlsMode::StartTls && ehlo.to_uppercase().contains("STARTTLS") {
        reader.get_mut().write_all(b"STARTTLS\r\n").await?;
        let r = read_reply(&mut reader).await?;
        if !r.starts_with("220") {
            return Err(StrikerError::Smtp(format!(
                "STARTTLS rejected: {}",
                r.trim()
            )));
        }
        let tcp = reader.into_inner();
        let server_name = rustls::pki_types::ServerName::try_from(host.to_string())
            .map_err(|_| StrikerError::InvalidInput("bad host".into()))?;
        let mut roots = rustls::RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let cfg = rustls::ClientConfig::builder_with_provider(std::sync::Arc::new(
            rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .map_err(|e| StrikerError::Network(format!("TLS config: {}", e)))?
        .with_root_certificates(roots)
        .with_no_client_auth();
        let connector = TlsConnector::from(std::sync::Arc::new(cfg));
        let s = connector
            .connect(server_name, tcp)
            .await
            .map_err(|e| StrikerError::Network(format!("SMTP TLS: {}", e)))?;
        // Re-issue EHLO over TLS.
        let mut tls_reader = BufReader::new(s);
        tls_reader
            .get_mut()
            .write_all(b"EHLO striker.local\r\n")
            .await?;
        read_reply(&mut tls_reader).await?;
        // Continue auth on tls_reader below by rebinding.
        return finish_auth(tls_reader, username, auth, account_id, oauth_provider).await;
    }

    if tls == TlsMode::Implicit {
        return Err(StrikerError::InvalidInput(
            "implicit TLS SMTP uses send path; test via send".into(),
        ));
    }

    finish_auth(reader, username, auth, account_id, oauth_provider).await
}

async fn finish_auth<R>(
    mut io: tokio::io::BufReader<R>,
    username: &str,
    auth: AuthMethod,
    account_id: &str,
    oauth_provider: Option<&str>,
) -> Result<()>
where
    R: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt};

    async fn reply<R: tokio::io::AsyncBufRead + Unpin>(r: &mut R) -> Result<String> {
        let mut line = String::new();
        r.read_line(&mut line).await?;
        while line.len() >= 4 && &line[3..4] == "-" {
            let mut l2 = String::new();
            r.read_line(&mut l2).await?;
            line.push_str(&l2);
        }
        Ok(line)
    }

    let (user, pass) = match auth {
        AuthMethod::Password | AuthMethod::None => {
            let p = credentials::get_secret(account_id, credentials::KIND_PASSWORD)?
                .ok_or_else(|| StrikerError::Auth("no password stored".into()))?;
            (username.to_string(), p)
        }
        AuthMethod::OAuth2 => {
            let presets = crate::authentication::oauth2::presets();
            let cfg = presets
                .iter()
                .find(|p| {
                    oauth_provider
                        .map(|n| p.name.contains(n) || n.contains(p.name.as_str()))
                        .unwrap_or(false)
                })
                .ok_or_else(|| StrikerError::Auth("unknown OAuth provider".into()))?;
            let token = crate::authentication::oauth2::access_token(account_id, cfg).await?;
            (
                username.to_string(),
                format!("user={}\x01auth=Bearer {}\x01\x01", username, token),
            )
        }
    };

    io.get_mut().write_all(b"AUTH LOGIN\r\n").await?;
    let r = reply(&mut io).await?;
    if !r.starts_with("334") && !r.starts_with("235") {
        return Err(StrikerError::Smtp(format!("AUTH rejected: {}", r.trim())));
    }
    if r.starts_with("334") {
        io.get_mut()
            .write_all(
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, user.as_bytes())
                    .as_bytes(),
            )
            .await?;
        io.get_mut().write_all(b"\r\n").await?;
        let r2 = reply(&mut io).await?;
        if !r2.starts_with("334") {
            return Err(StrikerError::Smtp(format!(
                "AUTH user rejected: {}",
                r2.trim()
            )));
        }
        io.get_mut()
            .write_all(
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, pass.as_bytes())
                    .as_bytes(),
            )
            .await?;
        io.get_mut().write_all(b"\r\n").await?;
        let r3 = reply(&mut io).await?;
        if !r3.starts_with("235") {
            return Err(StrikerError::Smtp(format!("AUTH failed: {}", r3.trim())));
        }
    }
    io.get_mut().write_all(b"QUIT\r\n").await?;
    Ok(())
}

/// Append a sent message to the account's Sent folder via IMAP (best effort).
async fn append_to_sent(
    account: &crate::email::model::Account,
    identity: &crate::utils::EmailAddress,
    msg: &OutgoingMessage,
    _pool: &sqlx::SqlitePool,
) -> Result<()> {
    use crate::protocols::imap;
    if account.incoming_host.is_empty() {
        return Ok(());
    }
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
    .await?;
    // Find a mailbox with role "sent".
    let boxes = imap::list_mailboxes(&mut imap.session, &account.id).await?;
    let sent = boxes
        .iter()
        .find(|b| b.role.as_deref() == Some("sent"))
        .or_else(|| {
            boxes
                .iter()
                .find(|b| b.path.to_lowercase().contains("sent"))
        })
        .map(|b| b.path.clone())
        .unwrap_or_else(|| "Sent".to_string());
    let raw = build_message(identity, msg, domain_of(&identity.email))?;
    imap::append_message(&mut imap.session, &sent, &raw, Some(&["\\Seen"])).await?;
    let _ = imap.session.logout().await;
    Ok(())
}

/// Save a draft to the server Drafts folder (best effort) — used by sync.
pub async fn append_draft(
    account: &crate::email::model::Account,
    identity: &crate::utils::EmailAddress,
    msg: &OutgoingMessage,
) -> Result<()> {
    use crate::protocols::imap;
    if account.incoming_host.is_empty() {
        return Ok(());
    }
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
    .await?;
    let boxes = imap::list_mailboxes(&mut imap.session, &account.id).await?;
    let drafts = boxes
        .iter()
        .find(|b| b.role.as_deref() == Some("drafts"))
        .or_else(|| {
            boxes
                .iter()
                .find(|b| b.path.to_lowercase().contains("draft"))
        })
        .map(|b| b.path.clone())
        .unwrap_or_else(|| "Drafts".to_string());
    let raw = build_message(identity, msg, domain_of(&identity.email))?;
    imap::append_message(
        &mut imap.session,
        &drafts,
        &raw,
        Some(&["\\Draft", "\\Seen"]),
    )
    .await?;
    let _ = imap.session.logout().await;
    Ok(())
}
