//! One error type for every command. Messages name the failing step and
//! never contain a header, cookie or token value.

use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Input(String),
    #[error("{0}")]
    Auth(String),
    #[error("{0}")]
    Network(String),
    #[error("{0}")]
    Parse(String),
    #[error("{0}")]
    Storage(String),
    /// The service kept answering 429 after every retry; later calls would fail too.
    #[error("{0}")]
    RateLimited(String),
    /// The service answered but did not perform the action (a 4xx, or a bad
    /// status in a 200 reply). Not retried; the request itself may be at fault.
    #[error("{0}")]
    Rejected(String),
    #[error("cancelled")]
    Cancelled,
}

impl AppError {
    fn kind(&self) -> &'static str {
        match self {
            AppError::Input(_) => "input",
            AppError::Auth(_) => "auth",
            AppError::Network(_) => "network",
            AppError::Parse(_) => "parse",
            AppError::Storage(_) => "storage",
            AppError::RateLimited(_) => "rate_limited",
            AppError::Rejected(_) => "rejected",
            AppError::Cancelled => "cancelled",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut st = s.serialize_struct("AppError", 2)?;
        st.serialize_field("kind", self.kind())?;
        st.serialize_field("message", &self.to_string())?;
        st.end()
    }
}

impl From<reqwest::Error> for AppError {
    fn from(e: reqwest::Error) -> Self {
        // reqwest errors can include the URL; ours never carry secrets in URLs.
        let what = if e.is_timeout() {
            "request timed out"
        } else if e.is_connect() {
            "could not connect"
        } else if e.is_decode() {
            "unexpected response body"
        } else {
            "request failed"
        };
        match e.url() {
            Some(u) => AppError::Network(format!("{what} ({})", u.host_str().unwrap_or("?"))),
            None => AppError::Network(what.to_string()),
        }
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        AppError::Parse(format!(
            "invalid JSON: line {} column {}",
            e.line(),
            e.column()
        ))
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::Storage(format!("file error: {}", e.kind()))
    }
}

pub type AppResult<T> = Result<T, AppError>;
