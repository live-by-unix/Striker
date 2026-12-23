pub mod error;
pub mod paths;
pub mod time;

pub use error::{Result, StrikerError};
pub use time::{format_display, now_dt, now_rfc3339, parse_dt};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EmailAddress {
    pub name: String,
    pub email: String,
}

impl EmailAddress {
    pub fn new(name: impl Into<String>, email: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            email: email.into(),
        }
    }

    pub fn parse_list(s: &str) -> Vec<EmailAddress> {
        let mut out = Vec::new();
        for part in s.split(',') {
            let p = part.trim();
            if p.is_empty() {
                continue;
            }
            if let Some((name, email)) = p.rsplit_once('<') {
                let email = email.trim_end_matches('>').trim();
                if !email.is_empty() {
                    out.push(EmailAddress::new(name.trim().trim_matches('"'), email));
                }
            } else if p.contains('@') {
                out.push(EmailAddress::new("", p));
            }
        }
        out
    }

    pub fn display(&self) -> String {
        if self.name.is_empty() {
            self.email.clone()
        } else {
            format!("{} <{}>", self.name, self.email)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TlsMode {
    /// Implicit TLS (SMTPS/IMAPS style, TLS from the start).
    Implicit,
    /// STARTTLS upgrade.
    StartTls,
    /// Plaintext, for localhost/testing only.
    None,
}

impl TlsMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            TlsMode::Implicit => "implicit",
            TlsMode::StartTls => "starttls",
            TlsMode::None => "none",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "starttls" => TlsMode::StartTls,
            "none" => TlsMode::None,
            _ => TlsMode::Implicit,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuthMethod {
    Password,
    OAuth2,
    None,
}

impl AuthMethod {
    pub fn as_str(&self) -> &'static str {
        match self {
            AuthMethod::Password => "password",
            AuthMethod::OAuth2 => "oauth2",
            AuthMethod::None => "none",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "oauth2" => AuthMethod::OAuth2,
            "none" => AuthMethod::None,
            _ => AuthMethod::Password,
        }
    }
}
