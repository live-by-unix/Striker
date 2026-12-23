use crate::utils::{AuthMethod, TlsMode};

/// Provider presets for automatic server configuration.
pub struct ProviderPreset {
    pub name: &'static str,
    pub domains: &'static [&'static str],
    pub imap_host: &'static str,
    pub imap_port: u16,
    pub imap_tls: TlsMode,
    pub smtp_host: &'static str,
    pub smtp_port: u16,
    pub smtp_tls: TlsMode,
    pub auth: AuthMethod,
    pub oauth_provider: Option<&'static str>,
    pub notes: &'static str,
}

pub static PRESETS: &[ProviderPreset] = &[
        ProviderPreset {
            name: "Gmail",
            domains: &["gmail.com", "googlemail.com"],
            imap_host: "imap.gmail.com",
            imap_port: 993,
            imap_tls: TlsMode::Implicit,
            smtp_host: "smtp.gmail.com",
            smtp_port: 465,
            smtp_tls: TlsMode::Implicit,
            auth: AuthMethod::OAuth2,
            oauth_provider: Some("Google"),
            notes: "Requires OAuth2 with a user-registered Google Cloud client, or an app password with 2FA enabled.",
        },
        ProviderPreset {
            name: "Outlook / Microsoft 365",
            domains: &["outlook.com", "hotmail.com", "live.com", "office365.com"],
            imap_host: "outlook.office365.com",
            imap_port: 993,
            imap_tls: TlsMode::Implicit,
            smtp_host: "smtp.office365.com",
            smtp_port: 587,
            smtp_tls: TlsMode::StartTls,
            auth: AuthMethod::OAuth2,
            oauth_provider: Some("Microsoft"),
            notes: "OAuth2 requires a registered Azure app with IMAP/SMTP scopes. Basic auth is disabled by Microsoft for most tenants.",
        },
        ProviderPreset {
            name: "Yahoo Mail",
            domains: &["yahoo.com", "ymail.com", "rocketmail.com"],
            imap_host: "imap.mail.yahoo.com",
            imap_port: 993,
            imap_tls: TlsMode::Implicit,
            smtp_host: "smtp.mail.yahoo.com",
            smtp_port: 465,
            smtp_tls: TlsMode::Implicit,
            auth: AuthMethod::Password,
            oauth_provider: None,
            notes: "Requires an app-specific password generated in Yahoo account security settings.",
        },
        ProviderPreset {
            name: "iCloud Mail",
            domains: &["icloud.com", "me.com", "mac.com"],
            imap_host: "imap.mail.me.com",
            imap_port: 993,
            imap_tls: TlsMode::Implicit,
            smtp_host: "smtp.mail.me.com",
            smtp_port: 587,
            smtp_tls: TlsMode::StartTls,
            auth: AuthMethod::Password,
            oauth_provider: None,
            notes: "Requires an app-specific password from appleid.apple.com.",
        },
        ProviderPreset {
            name: "Fastmail",
            domains: &["fastmail.com", "fastmail.fm", "messagingengine.com"],
            imap_host: "imap.fastmail.com",
            imap_port: 993,
            imap_tls: TlsMode::Implicit,
            smtp_host: "smtp.fastmail.com",
            smtp_port: 465,
            smtp_tls: TlsMode::Implicit,
            auth: AuthMethod::Password,
            oauth_provider: None,
            notes: "Use an app password, or JMAP with a Fastmail API token (protocol = jmap).",
        },
        ProviderPreset {
            name: "Proton Mail Bridge",
            domains: &["proton.me", "protonmail.com", "pm.me"],
            imap_host: "127.0.0.1",
            imap_port: 1143,
            imap_tls: TlsMode::None,
            smtp_host: "127.0.0.1",
            smtp_port: 1025,
            smtp_tls: TlsMode::None,
            auth: AuthMethod::Password,
            oauth_provider: None,
            notes: "Requires Proton Mail Bridge running locally. Use the bridge-generated mailbox password.",
        },
    ];

pub fn presets() -> &'static [ProviderPreset] {
    PRESETS
}

/// Guess provider preset from an email address.
pub fn guess_provider(email: &str) -> Option<&'static ProviderPreset> {
    let domain = email.rsplit('@').next()?.to_lowercase();
    PRESETS
        .iter()
        .find(|p| p.domains.contains(&domain.as_str()))
}

/// Look up MX records? Not implemented without extra deps — return None.
/// Callers should fall back to manual configuration.
pub async fn discover_mx(_domain: &str) -> Option<String> {
    None
}
