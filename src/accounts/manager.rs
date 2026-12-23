use crate::accounts::providers;
use crate::authentication::credentials;
use crate::database::repo;
use crate::email::model::{Account, Identity};
use crate::utils::{now_rfc3339, AuthMethod, Result, StrikerError, TlsMode};
use sqlx::SqlitePool;
use uuid::Uuid;

/// Parameters for creating an account.
#[derive(Debug, Clone)]
pub struct NewAccount {
    pub name: String,
    pub email: String,
    pub display_name: String,
    pub protocol: String, // "imap" or "jmap"
    pub incoming_host: String,
    pub incoming_port: u16,
    pub incoming_tls: TlsMode,
    pub outgoing_host: String,
    pub outgoing_port: u16,
    pub outgoing_tls: TlsMode,
    pub username: String,
    pub auth_method: AuthMethod,
    pub oauth_provider: Option<String>,
    pub password: Option<String>,
}

impl NewAccount {
    /// Build from a provider preset + user email.
    pub fn from_preset(
        preset: &providers::ProviderPreset,
        email: &str,
        display_name: &str,
    ) -> Self {
        Self {
            name: preset.name.to_string(),
            email: email.to_string(),
            display_name: display_name.to_string(),
            protocol: if preset.name == "Fastmail" && preset.imap_host.contains("jmap") {
                "jmap".into()
            } else {
                "imap".into()
            },
            incoming_host: preset.imap_host.to_string(),
            incoming_port: preset.imap_port,
            incoming_tls: preset.imap_tls,
            outgoing_host: preset.smtp_host.to_string(),
            outgoing_port: preset.smtp_port,
            outgoing_tls: preset.smtp_tls,
            username: email.to_string(),
            auth_method: preset.auth,
            oauth_provider: preset.oauth_provider.map(|s| s.to_string()),
            password: None,
        }
    }
}

/// Create an account, store credentials in the OS keychain, create default identity.
pub async fn add_account(pool: &SqlitePool, new: NewAccount) -> Result<Account> {
    if new.email.is_empty() || !new.email.contains('@') {
        return Err(StrikerError::InvalidInput("invalid email address".into()));
    }
    let id = Uuid::new_v4().to_string();
    let account = Account {
        id: id.clone(),
        name: if new.name.is_empty() {
            new.email.split('@').next().unwrap_or("account").to_string()
        } else {
            new.name
        },
        email: new.email.clone(),
        display_name: new.display_name,
        protocol: new.protocol,
        incoming_host: new.incoming_host,
        incoming_port: new.incoming_port,
        incoming_tls: new.incoming_tls.as_str().to_string(),
        outgoing_host: new.outgoing_host,
        outgoing_port: new.outgoing_port,
        outgoing_tls: new.outgoing_tls.as_str().to_string(),
        username: if new.username.is_empty() {
            new.email.clone()
        } else {
            new.username
        },
        auth_method: new.auth_method.as_str().to_string(),
        oauth_provider: new.oauth_provider,
        enabled: true,
        sync_interval_secs: 300,
        created_at: now_rfc3339(),
        last_sync_at: None,
    };
    repo::insert_account(pool, &account).await?;

    if let Some(pw) = &new.password {
        credentials::set_secret(&id, credentials::KIND_PASSWORD, pw)?;
    }

    let identity = Identity {
        id: Uuid::new_v4().to_string(),
        account_id: id.clone(),
        name: account.display_name.clone(),
        email: account.email.clone(),
        is_default: true,
    };
    repo::upsert_identity(pool, &identity).await?;

    Ok(account)
}

/// Update an existing account's settings (not credentials).
pub async fn update_account(pool: &SqlitePool, account: &Account) -> Result<()> {
    repo::update_account(pool, account).await
}

/// Remove an account and all associated local data + credentials.
pub async fn remove_account(pool: &SqlitePool, id: &str) -> Result<()> {
    credentials::delete_secret(id, credentials::KIND_PASSWORD)?;
    credentials::delete_secret(id, credentials::KIND_OAUTH_REFRESH)?;
    credentials::delete_secret(id, credentials::KIND_OAUTH_ACCESS)?;
    credentials::delete_secret(id, "oauth_expiry")?;
    repo::delete_account(pool, id).await
}

/// Change the stored password.
pub fn set_password(account_id: &str, password: &str) -> Result<()> {
    credentials::set_secret(account_id, credentials::KIND_PASSWORD, password)
}

/// List all accounts.
pub async fn list_accounts(pool: &SqlitePool) -> Result<Vec<Account>> {
    repo::list_accounts(pool).await
}

/// Get a single account.
pub async fn get_account(pool: &SqlitePool, id: &str) -> Result<Account> {
    repo::get_account(pool, id).await
}

/// Test connectivity + auth for an account without syncing.
/// Returns Ok(()) on success, Err with a descriptive message otherwise.
pub async fn test_account(pool: &SqlitePool, account: &Account) -> Result<()> {
    use crate::protocols::{imap, smtp};
    let tls_in = TlsMode::parse(&account.incoming_tls);
    let tls_out = TlsMode::parse(&account.outgoing_tls);
    let auth = AuthMethod::parse(&account.auth_method);

    if account.protocol == "jmap" {
        let token = if auth == AuthMethod::OAuth2 {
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
            crate::authentication::oauth2::access_token(&account.id, cfg).await?
        } else {
            credentials::get_secret(&account.id, credentials::KIND_PASSWORD)?
                .ok_or_else(|| StrikerError::Auth("no credentials stored".into()))?
        };
        let session =
            crate::protocols::jmap::discover(&account.incoming_host, Some(&token)).await?;
        let creds = crate::protocols::jmap::JmapCredentials {
            access_token: token,
        };
        crate::protocols::jmap::list_mailboxes(&session, &creds).await?;
        return Ok(());
    }

    // IMAP test.
    let mut imap = imap::connect(
        &account.incoming_host,
        account.incoming_port,
        tls_in,
        &account.username,
        auth,
        &account.id,
        account.oauth_provider.as_deref(),
    )
    .await?;
    let _ = imap.session.noop().await;
    let _ = imap.session.logout().await;

    // SMTP test.
    smtp::test_auth(
        &account.outgoing_host,
        account.outgoing_port,
        tls_out,
        &account.username,
        auth,
        &account.id,
        account.oauth_provider.as_deref(),
    )
    .await?;

    let _ = pool;
    Ok(())
}
