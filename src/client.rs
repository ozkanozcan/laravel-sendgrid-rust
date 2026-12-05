//! A small typed client for SendGrid's Mail Send API.

use std::fmt;
use std::sync::Once;
use std::time::Duration;

use crate::error::{ApiError, Error, Result};
use crate::mail::Mail;

/// The global endpoint.
pub const DEFAULT_ENDPOINT: &str = "https://api.sendgrid.com";
/// The EU data residency endpoint (requires an EU regional subuser).
pub const EU_ENDPOINT: &str = "https://api.eu.sendgrid.com";

/// Settings for [`SendGridClient`].
#[derive(Clone)]
pub struct ClientConfig {
    /// The API key (`SG....`).
    pub api_key: String,
    /// Base URL without `/v3/mail/send`; change it for EU residency or tests.
    pub endpoint: String,
    /// Total request timeout.
    pub timeout: Duration,
    /// Connect timeout.
    pub connect_timeout: Duration,
}

impl ClientConfig {
    /// Settings with the given key and defaults for the rest.
    #[must_use]
    pub fn new(api_key: impl Into<String>) -> Self {
        Self {
            api_key: api_key.into(),
            endpoint: DEFAULT_ENDPOINT.to_owned(),
            timeout: Duration::from_secs(30),
            connect_timeout: Duration::from_secs(10),
        }
    }

    /// Use another base URL.
    #[must_use]
    pub fn endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.endpoint = endpoint.into();
        self
    }

    /// Use the EU data residency endpoint.
    #[must_use]
    pub fn eu(self) -> Self {
        self.endpoint(EU_ENDPOINT)
    }
}

impl fmt::Debug for ClientConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientConfig")
            .field(
                "api_key",
                &if self.api_key.is_empty() {
                    "<unset>"
                } else {
                    "<redacted>"
                },
            )
            .field("endpoint", &self.endpoint)
            .field("timeout", &self.timeout)
            .field("connect_timeout", &self.connect_timeout)
            .finish()
    }
}

/// What SendGrid reports for an accepted email.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sent {
    /// The `X-Message-Id` response header, when present.
    pub message_id: Option<String>,
}

/// Sends [`Mail`] with `POST {endpoint}/v3/mail/send`.
#[derive(Clone)]
pub struct SendGridClient {
    config: ClientConfig,
    http: reqwest::Client,
}

impl fmt::Debug for SendGridClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SendGridClient")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl SendGridClient {
    /// Build a client.
    ///
    /// # Errors
    ///
    /// [`Error::Config`] when the HTTP client cannot be built.
    pub fn new(mut config: ClientConfig) -> Result<Self> {
        install_tls_provider();
        config.endpoint = config.endpoint.trim_end_matches('/').to_owned();
        let http = reqwest::Client::builder()
            .timeout(config.timeout)
            .connect_timeout(config.connect_timeout)
            // Never follow redirects: the Authorization header must only reach SendGrid.
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|error| Error::Config(error.without_url().to_string()))?;

        Ok(Self { config, http })
    }

    /// The settings this client was built with.
    #[must_use]
    pub fn config(&self) -> &ClientConfig {
        &self.config
    }

    /// Send one email.
    ///
    /// # Errors
    ///
    /// [`Error::MissingApiKey`], payload errors from [`Mail::payload`], [`Error::Api`] for a
    /// non-2xx answer and [`Error::Http`] when no answer arrived.
    pub async fn send(&self, mail: &Mail) -> Result<Sent> {
        if self.config.api_key.trim().is_empty() {
            return Err(Error::MissingApiKey);
        }
        let payload = mail.payload()?;
        let response = self
            .http
            .post(format!("{}/v3/mail/send", self.config.endpoint))
            .bearer_auth(&self.config.api_key)
            .json(&payload)
            .send()
            .await?;

        let status = response.status();
        let message_id = response
            .headers()
            .get("x-message-id")
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();

            return Err(ApiError::from_response(status.as_u16(), &body).into());
        }

        Ok(Sent { message_id })
    }
}

fn install_tls_provider() {
    static INSTALL: Once = Once::new();

    // reqwest is built without a crypto provider and panics building any client without one.
    INSTALL.call_once(|| {
        if rustls::crypto::CryptoProvider::get_default().is_none() {
            // rustls deprecates the ring provider (no post-quantum key exchange), but the
            // alternative compiles aws-lc's C sources, which laravel-rust avoids too.
            #[allow(deprecated)]
            let _ = rustls::crypto::ring::default_provider().install_default();
        }
    });
}
