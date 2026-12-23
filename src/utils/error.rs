use thiserror::Error;

#[derive(Debug, Error)]
pub enum StrikerError {
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("network error: {0}")]
    Network(String),

    #[error("IMAP error: {0}")]
    Imap(String),

    #[error("SMTP error: {0}")]
    Smtp(String),

    #[error("JMAP error: {0}")]
    Jmap(String),

    #[error("authentication error: {0}")]
    Auth(String),

    #[error("credential store error: {0}")]
    Keyring(String),

    #[error("message not found: {0}")]
    NotFound(String),

    #[error("invalid input: {0}")]
    InvalidInput(String),

    #[error("offline: operation requires network connectivity")]
    Offline,

    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, StrikerError>;

impl From<anyhow::Error> for StrikerError {
    fn from(e: anyhow::Error) -> Self {
        StrikerError::Other(e.to_string())
    }
}

impl From<reqwest::Error> for StrikerError {
    fn from(e: reqwest::Error) -> Self {
        StrikerError::Network(e.to_string())
    }
}

impl From<async_imap::error::Error> for StrikerError {
    fn from(e: async_imap::error::Error) -> Self {
        StrikerError::Imap(e.to_string())
    }
}

impl From<lettre::error::Error> for StrikerError {
    fn from(e: lettre::error::Error) -> Self {
        StrikerError::Smtp(e.to_string())
    }
}
