use std::fmt;

use ::laravel::config::Section;
use ::laravel::time::ExactDuration;

use crate::client::{ClientConfig, DEFAULT_ENDPOINT};

/// The name of the mail driver and of the mailer the provider adds.
pub const DRIVER: &str = "sendgrid";

/// The `sendgrid` configuration section, read from the environment.
///
/// Override single fields in `src/app.rs` with
/// `config.section_mut::<SendGridConfig>().endpoint = "https://api.eu.sendgrid.com".into()`.
#[derive(Clone, Section)]
pub struct SendGridConfig {
    /// SendGrid API key with the "Mail Send" permission.
    #[env("SENDGRID_API_KEY")]
    pub api_key: Option<String>,
    /// API base URL. Use `https://api.eu.sendgrid.com` for EU data residency.
    #[env("SENDGRID_ENDPOINT", default = "https://api.sendgrid.com")]
    pub endpoint: String,
    /// Request timeout.
    #[env("SENDGRID_TIMEOUT", seconds, default = 30)]
    pub timeout: ExactDuration,
}

impl fmt::Debug for SendGridConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SendGridConfig")
            .field("api_key", &self.api_key.as_ref().map(|_| "<redacted>"))
            .field("endpoint", &self.endpoint)
            .finish_non_exhaustive()
    }
}

impl SendGridConfig {
    /// The framework-independent client settings for this section.
    #[must_use]
    pub fn client_config(&self) -> ClientConfig {
        ClientConfig {
            api_key: self.api_key.clone().unwrap_or_default().trim().to_owned(),
            endpoint: if self.endpoint.trim().is_empty() {
                DEFAULT_ENDPOINT.to_owned()
            } else {
                self.endpoint.trim().to_owned()
            },
            timeout: self.timeout.into(),
            ..ClientConfig::new("")
        }
    }
}
