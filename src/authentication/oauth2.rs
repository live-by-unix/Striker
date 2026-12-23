use crate::authentication::credentials;
use crate::utils::{Result, StrikerError};
use oauth2::{
    basic::BasicClient, AuthUrl, AuthorizationCode, ClientId, CsrfToken, PkceCodeChallenge,
    RedirectUrl, TokenResponse, TokenUrl,
};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::time::{Duration, SystemTime};

/// Well-known OAuth2 provider presets.
/// Users may also supply custom endpoints via account settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthProviderConfig {
    pub name: String,
    pub auth_url: String,
    pub token_url: String,
    pub client_id: String,
    pub scopes: Vec<String>,
    pub redirect_port: u16,
    /// Optional extra token-endpoint params, e.g. Google's `access_type=offline`.
    pub extra_auth_params: Vec<(String, String)>,
}

/// Providers that can work with a user-registered OAuth client.
/// Striker does NOT ship client secrets or shared client IDs — users register
/// their own OAuth application with the provider (documented in docs/accounts.md).
pub fn presets() -> Vec<OAuthProviderConfig> {
    vec![
        OAuthProviderConfig {
            name: "Google (Gmail)".into(),
            auth_url: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token_url: "https://oauth2.googleapis.com/token".into(),
            client_id: String::new(),
            scopes: vec![
                "https://mail.google.com/".into(),
                "https://www.googleapis.com/auth/userinfo.email".into(),
            ],
            redirect_port: 8409,
            extra_auth_params: vec![
                ("access_type".into(), "offline".into()),
                ("prompt".into(), "consent".into()),
            ],
        },
        OAuthProviderConfig {
            name: "Microsoft (Outlook/M365)".into(),
            auth_url: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize".into(),
            token_url: "https://login.microsoftonline.com/common/oauth2/v2.0/token".into(),
            client_id: String::new(),
            scopes: vec![
                "https://outlook.office.com/IMAP.AccessAsUser.All".into(),
                "https://outlook.office.com/SMTP.Send".into(),
                "offline_access".into(),
                "User.Read".into(),
            ],
            redirect_port: 8409,
            extra_auth_params: vec![("response_mode".into(), "query".into())],
        },
        OAuthProviderConfig {
            name: "Fastmail".into(),
            auth_url: "https://api.fastmail.com/oauth/authorize".into(),
            token_url: "https://api.fastmail.com/oauth/refresh".into(),
            // Fastmail uses a different flow (JMAP bearer); kept for IMAP SASL XOAUTH2 via app password alternative.
            client_id: String::new(),
            scopes: vec![],
            redirect_port: 8409,
            extra_auth_params: vec![],
        },
    ]
}

pub struct OAuthFlow {
    pub auth_url: String,
    pub expected_state: String,
    pub account_id: String,
    client: BasicClient,
    pkce_verifier: String,
}

impl OAuthFlow {
    /// Start an authorization-code + PKCE flow. Spins up a temporary localhost
    /// redirect listener handled by `wait_for_callback`.
    pub fn start(cfg: &OAuthProviderConfig, account_id: &str, redirect_port: u16) -> Result<Self> {
        if cfg.client_id.is_empty() {
            return Err(StrikerError::Auth(
                "OAuth client ID is required — register an OAuth app with the provider (see docs/accounts.md)".into(),
            ));
        }
        let redirect_uri = format!("http://127.0.0.1:{}/callback", redirect_port);
        let redirect = RedirectUrl::new(redirect_uri.clone())
            .map_err(|e| StrikerError::Auth(e.to_string()))?;

        let client = BasicClient::new(
            ClientId::new(cfg.client_id.clone()),
            None,
            AuthUrl::new(cfg.auth_url.clone()).map_err(|e| StrikerError::Auth(e.to_string()))?,
            Some(
                TokenUrl::new(cfg.token_url.clone())
                    .map_err(|e| StrikerError::Auth(e.to_string()))?,
            ),
        )
        .set_redirect_uri(redirect);

        let (pkce_challenge, pkce_verifier) = PkceCodeChallenge::new_random_sha256();
        let state = random_token();

        let mut request = client
            .authorize_url(|| CsrfToken::new(state.clone()))
            .set_pkce_challenge(pkce_challenge);
        for (k, v) in &cfg.extra_auth_params {
            request = request.add_extra_param(k.clone(), v.clone());
        }
        let (auth_url, _) = request.url();

        Ok(Self {
            auth_url: auth_url.to_string(),
            expected_state: state,
            account_id: account_id.to_string(),
            client,
            pkce_verifier: pkce_verifier.secret().clone(),
        })
    }

    /// Exchange an authorization code for tokens. Blocks on a localhost HTTP
    /// listener until the provider redirects back.
    pub async fn complete(self, code: &str) -> Result<OAuthTokens> {
        let token_result = self
            .client
            .exchange_code(AuthorizationCode::new(code.to_string()))
            .set_pkce_verifier(oauth2::PkceCodeVerifier::new(self.pkce_verifier.clone()))
            .request_async(oauth2::reqwest::async_http_client)
            .await
            .map_err(|e| StrikerError::Auth(format!("token exchange failed: {}", e)))?;

        let access = token_result.access_token().secret().clone();
        let refresh = token_result.refresh_token().map(|t| t.secret().clone());
        let expires = token_result
            .expires_in()
            .map(|d| SystemTime::now() + Duration::from_secs(d.as_secs()));

        // Persist refresh token in OS keychain.
        if let Some(r) = &refresh {
            credentials::set_secret(&self.account_id, credentials::KIND_OAUTH_REFRESH, r)?;
        }
        credentials::set_secret(&self.account_id, credentials::KIND_OAUTH_ACCESS, &access)?;

        Ok(OAuthTokens {
            access_token: access,
            refresh_token: refresh,
            expires_at: expires,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthTokens {
    pub access_token: String,
    pub refresh_token: Option<String>,
    #[serde(skip)]
    pub expires_at: Option<SystemTime>,
}

fn random_token() -> String {
    let mut buf = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut buf);
    base64::Engine::encode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, buf)
}

/// Retrieve a valid access token for an account, refreshing if needed.
pub async fn access_token(account_id: &str, cfg: &OAuthProviderConfig) -> Result<String> {
    if let Ok(Some(tok)) = credentials::get_secret(account_id, credentials::KIND_OAUTH_ACCESS) {
        // We can't know expiry without storing it; store expiry alongside.
        if let Ok(Some(exp)) = credentials::get_secret(account_id, "oauth_expiry") {
            if let Ok(ts) = exp.parse::<u64>() {
                if SystemTime::now() < SystemTime::UNIX_EPOCH + Duration::from_secs(ts) {
                    return Ok(tok);
                }
            }
        }
    }
    refresh_token(account_id, cfg).await
}

async fn refresh_token(account_id: &str, cfg: &OAuthProviderConfig) -> Result<String> {
    let refresh = credentials::get_secret(account_id, credentials::KIND_OAUTH_REFRESH)?
        .ok_or_else(|| StrikerError::Auth("no refresh token; re-authenticate".into()))?;

    let client = reqwest::Client::new();
    let params = [
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh.as_str()),
        ("client_id", cfg.client_id.as_str()),
    ];
    let resp = client
        .post(&cfg.token_url)
        .form(&params)
        .send()
        .await?
        .error_for_status()
        .map_err(|e| StrikerError::Auth(e.to_string()))?;
    let json: serde_json::Value = resp.json().await?;
    let access = json["access_token"]
        .as_str()
        .ok_or_else(|| StrikerError::Auth("no access_token in refresh response".into()))?
        .to_string();
    if let Some(new_refresh) = json["refresh_token"].as_str() {
        credentials::set_secret(account_id, credentials::KIND_OAUTH_REFRESH, new_refresh)?;
    }
    if let Some(expires_in) = json["expires_in"].as_u64() {
        let exp = SystemTime::now() + Duration::from_secs(expires_in);
        if let Ok(d) = exp.duration_since(SystemTime::UNIX_EPOCH) {
            credentials::set_secret(account_id, "oauth_expiry", &d.as_secs().to_string())?;
        }
    }
    credentials::set_secret(account_id, credentials::KIND_OAUTH_ACCESS, &access)?;
    Ok(access)
}

/// Discover the user's email address via OIDC userinfo (Google/Microsoft).
pub async fn fetch_user_email(cfg_name: &str, access_token: &str) -> Result<String> {
    let url = match cfg_name {
        n if n.contains("Google") => "https://openidconnect.googleapis.com/v1/userinfo",
        n if n.contains("Microsoft") => "https://graph.microsoft.com/v1.0/me",
        _ => {
            return Err(StrikerError::Auth(
                "userinfo not supported for provider".into(),
            ))
        }
    };
    let client = reqwest::Client::new();
    let resp = client
        .get(url)
        .bearer_auth(access_token)
        .send()
        .await?
        .error_for_status()
        .map_err(|e| StrikerError::Auth(e.to_string()))?;
    let json: serde_json::Value = resp.json().await?;
    json["email"]
        .as_str()
        .or_else(|| json["mail"].as_str())
        .or_else(|| json["userPrincipalName"].as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| StrikerError::Auth("could not determine account email".into()))
}
