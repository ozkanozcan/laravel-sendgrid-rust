use std::fmt;

use ::laravel::http::client::Response;
use ::laravel::http::client::{Client, reqwest};
use ::laravel::mail::{Address as LaravelAddress, Email, SentMessage, Transport, TransportOption};

use crate::client::ClientConfig;
use crate::error::{ApiError, Error};
use crate::integration::config::SendGridConfig;
use crate::mail::{Address, Attachment, Mail};
use crate::options::Options;

impl TransportOption for Options {
    const NAME: &'static str = "sendgrid.options";
}

/// SendGrid answered the email with a non-2xx status.
///
/// The transport returns it inside a [`laravel::Error`]; find it with `downcast_ref`. The HTTP
/// response is the error's [`source`](std::error::Error::source), as a client error, so a queued
/// email fails without retries on a 4xx other than 408, 409 and 429, and retries otherwise.
#[derive(Debug)]
pub struct Rejected {
    api: ApiError,
    response: ::laravel::http::client::Error,
}

impl Rejected {
    fn new(response: Response) -> Self {
        Self {
            api: ApiError::from_response(response.status().as_u16(), &response.text()),
            response: ::laravel::http::client::Error::Status(Box::new(response)),
        }
    }

    /// SendGrid's parsed error: status and `errors` array.
    #[must_use]
    pub fn api_error(&self) -> &ApiError {
        &self.api
    }
}

impl fmt::Display for Rejected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.api.fmt(f)
    }
}

impl std::error::Error for Rejected {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.response)
    }
}

/// Sends Laravel mail through SendGrid's v3 Mail Send API, using Laravel's HTTP client (so
/// `laravel::http::client::fake()` fakes it in tests).
///
/// The provider registers it as the `sendgrid` mail driver. Per-email SendGrid fields come from
/// [`Options`], attached with `Message::with(Options::new()...)`.
///
/// A 4xx answer other than 408, 409 and 429 fails a queued email without retries; other failures
/// retry.
pub struct SendGridTransport {
    config: ClientConfig,
}

impl fmt::Debug for SendGridTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SendGridTransport")
            .field("config", &self.config)
            .finish()
    }
}

impl SendGridTransport {
    /// A transport for this configuration section. A missing API key fails each send, not startup.
    #[must_use]
    pub fn new(config: &SendGridConfig) -> Self {
        Self::from_client_config(config.client_config())
    }

    /// A transport from framework-independent settings.
    #[must_use]
    pub fn from_client_config(config: ClientConfig) -> Self {
        Self { config }
    }
}

impl Transport for SendGridTransport {
    async fn send(&self, email: &Email) -> ::laravel::Result<SentMessage> {
        if self.config.api_key.is_empty() {
            return Err(::laravel::Error::new(500, Error::MissingApiKey));
        }
        let mail = build(email).await?;
        let payload = mail.payload().map_err(|error| ::laravel::Error::new(500, error))?;

        let client = Client::new()
            .timeout(self.config.timeout)
            .configure_transport(|transport| transport.redirect(reqwest::redirect::Policy::none()));
        let response = client
            .post(format!("{}/v3/mail/send", self.config.endpoint.trim_end_matches('/')))
            .token(&self.config.api_key)
            .json(payload)
            .send()
            .await
            .map_err(|error| ::laravel::Error::new(500, error))?;

        if !response.successful() {
            return Err(::laravel::Error::new(500, Rejected::new(response)));
        }

        Ok(response
            .header("x-message-id")
            .map_or_else(SentMessage::default, SentMessage::new))
    }
}

async fn build(email: &Email) -> ::laravel::Result<Mail> {
    let mut mail = Mail::new(address(email.from()));
    for recipient in email.to() {
        mail = mail.to(address(recipient));
    }
    for recipient in email.cc() {
        mail = mail.cc(address(recipient));
    }
    for recipient in email.bcc() {
        mail = mail.bcc(address(recipient));
    }
    for recipient in email.reply_to() {
        mail = mail.reply_to(address(recipient));
    }
    mail = mail.subject(email.subject());
    if let Some(text) = email.text() {
        mail = mail.text(text);
    }
    if let Some(html) = email.html() {
        mail = mail.html(html);
    }
    for (name, value) in email.headers() {
        mail = mail.header(name, value);
    }
    for (name, value) in email.tags() {
        mail = mail.tag(name, value);
    }
    for attachment in email.attachments() {
        let mut item = Attachment::new(
            attachment.bytes().await?.to_vec(),
            attachment.file_name(),
            attachment.mime_type(),
        );
        if let Some(content_id) = attachment.content_id() {
            item = item.inline(content_id);
        }
        mail = mail.attach(item);
    }

    Ok(mail.options(email.option::<Options>()?.unwrap_or_default()))
}

fn address(address: &LaravelAddress) -> Address {
    Address::named(address.email(), address.name().unwrap_or_default())
}
