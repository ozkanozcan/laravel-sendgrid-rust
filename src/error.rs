//! Typed errors for the SendGrid client.

use std::fmt;

/// Result type used across the crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Everything that can go wrong while sending through SendGrid.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// SendGrid answered with a non-2xx status.
    #[error(transparent)]
    Api(#[from] ApiError),
    /// No API key is configured.
    #[error("no SendGrid API key is configured; set `SENDGRID_API_KEY`")]
    MissingApiKey,
    /// The mail has no body and no template, which SendGrid refuses.
    #[error("the email needs a text or HTML body, or a SendGrid template id")]
    MissingContent,
    /// The mail has no `to` recipient.
    #[error("the email needs at least one `to` recipient")]
    MissingRecipient,
    /// The request never produced a SendGrid answer (connection, timeout, TLS).
    #[error("SendGrid request failed: {0}")]
    Http(#[source] reqwest::Error),
    /// The HTTP client could not be built.
    #[error("invalid SendGrid client configuration: {0}")]
    Config(String),
}

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        Self::Http(error.without_url())
    }
}

/// One entry of the `errors` array in a SendGrid error body.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct ApiErrorItem {
    /// What went wrong.
    #[serde(default)]
    pub message: String,
    /// The offending request field, when SendGrid names one.
    #[serde(default)]
    pub field: Option<String>,
}

/// An error answered by the SendGrid API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiError {
    status: u16,
    errors: Vec<ApiErrorItem>,
    body: String,
}

impl ApiError {
    pub(crate) fn from_response(status: u16, body: &str) -> Self {
        #[derive(serde::Deserialize)]
        struct Body {
            #[serde(default)]
            errors: Vec<ApiErrorItem>,
        }

        let errors = serde_json::from_str::<Body>(body)
            .map(|body| body.errors)
            .unwrap_or_default();

        Self {
            status,
            errors,
            body: body.chars().take(500).collect(),
        }
    }

    /// The HTTP status code.
    #[must_use]
    pub fn status(&self) -> u16 {
        self.status
    }

    /// The parsed `errors` array (empty when the body was not SendGrid's JSON).
    #[must_use]
    pub fn errors(&self) -> &[ApiErrorItem] {
        &self.errors
    }

    /// A one-line description: the messages SendGrid sent, or the start of the raw body.
    #[must_use]
    pub fn message(&self) -> String {
        if self.errors.is_empty() {
            return self.body.trim().to_owned();
        }

        self.errors
            .iter()
            .map(|item| match &item.field {
                Some(field) => format!("{} ({field})", item.message),
                None => item.message.clone(),
            })
            .collect::<Vec<_>>()
            .join("; ")
    }

    /// Whether sending the same request again cannot succeed: a 4xx other than 408, 409 and 429.
    #[must_use]
    pub fn is_permanent(&self) -> bool {
        (400..500).contains(&self.status) && !matches!(self.status, 408 | 409 | 429)
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "SendGrid rejected the email with HTTP {}: {}",
            self.status,
            self.message()
        )
    }
}

impl std::error::Error for ApiError {}
