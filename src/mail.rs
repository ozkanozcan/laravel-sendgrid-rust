//! The framework-independent email and its SendGrid v3 payload.

use std::collections::BTreeMap;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Map, Value, json};

use crate::error::{Error, Result};
use crate::options::Options;

/// An email address with an optional display name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    /// The address.
    pub email: String,
    /// The display name.
    pub name: Option<String>,
}

impl Address {
    /// An address without a display name.
    #[must_use]
    pub fn new(email: impl Into<String>) -> Self {
        Self {
            email: email.into(),
            name: None,
        }
    }

    /// An address with a display name.
    #[must_use]
    pub fn named(email: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            email: email.into(),
            name: Some(name.into()).filter(|name: &String| !name.is_empty()),
        }
    }

    fn to_json(&self) -> Value {
        match &self.name {
            Some(name) => json!({ "email": self.email, "name": name }),
            None => json!({ "email": self.email }),
        }
    }
}

impl From<&str> for Address {
    fn from(email: &str) -> Self {
        Self::new(email)
    }
}

/// A file attached to a [`Mail`].
#[derive(Clone, PartialEq, Eq)]
pub struct Attachment {
    /// The file contents.
    pub content: Vec<u8>,
    /// The file name.
    pub filename: String,
    /// The MIME type.
    pub mime_type: String,
    /// A content id turns the attachment into an inline image (`<img src="cid:...">`).
    pub content_id: Option<String>,
}

impl std::fmt::Debug for Attachment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Attachment")
            .field("filename", &self.filename)
            .field("mime_type", &self.mime_type)
            .field("content_id", &self.content_id)
            .field("bytes", &self.content.len())
            .finish()
    }
}

impl Attachment {
    /// An ordinary attachment.
    #[must_use]
    pub fn new(content: impl Into<Vec<u8>>, filename: impl Into<String>, mime_type: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            filename: filename.into(),
            mime_type: mime_type.into(),
            content_id: None,
        }
    }

    /// Make this an inline attachment with the given content id.
    #[must_use]
    pub fn inline(mut self, content_id: impl Into<String>) -> Self {
        self.content_id = Some(content_id.into());
        self
    }

    fn to_json(&self) -> Value {
        let mut entry = json!({
            "content": STANDARD.encode(&self.content),
            "filename": self.filename,
            "type": self.mime_type,
            "disposition": if self.content_id.is_some() { "inline" } else { "attachment" },
        });
        if let (Some(id), Some(fields)) = (&self.content_id, entry.as_object_mut()) {
            fields.insert("content_id".into(), id.clone().into());
        }
        entry
    }
}

/// One email for SendGrid's Mail Send API.
///
/// ```
/// use laravel_sendgrid::{Address, Mail};
///
/// let payload = Mail::new(Address::named("billing@acme.test", "Acme"))
///     .to(Address::new("taylor@example.com"))
///     .subject("Hello")
///     .text("Hi")
///     .payload()
///     .unwrap();
/// assert_eq!(payload["from"]["email"], "billing@acme.test");
/// ```
#[derive(Debug, Clone)]
pub struct Mail {
    from: Address,
    reply_to: Vec<Address>,
    to: Vec<Address>,
    cc: Vec<Address>,
    bcc: Vec<Address>,
    subject: String,
    text: Option<String>,
    html: Option<String>,
    attachments: Vec<Attachment>,
    headers: Vec<(String, String)>,
    tags: Vec<(String, String)>,
    options: Options,
}

impl Mail {
    /// A mail from this sender.
    #[must_use]
    pub fn new(from: Address) -> Self {
        Self {
            from,
            reply_to: Vec::new(),
            to: Vec::new(),
            cc: Vec::new(),
            bcc: Vec::new(),
            subject: String::new(),
            text: None,
            html: None,
            attachments: Vec::new(),
            headers: Vec::new(),
            tags: Vec::new(),
            options: Options::default(),
        }
    }

    /// Add a `to` recipient.
    #[must_use]
    pub fn to(mut self, address: Address) -> Self {
        self.to.push(address);
        self
    }

    /// Add a `cc` recipient.
    #[must_use]
    pub fn cc(mut self, address: Address) -> Self {
        self.cc.push(address);
        self
    }

    /// Add a `bcc` recipient.
    #[must_use]
    pub fn bcc(mut self, address: Address) -> Self {
        self.bcc.push(address);
        self
    }

    /// Add a reply-to address.
    #[must_use]
    pub fn reply_to(mut self, address: Address) -> Self {
        self.reply_to.push(address);
        self
    }

    /// Set the subject.
    #[must_use]
    pub fn subject(mut self, subject: impl Into<String>) -> Self {
        self.subject = subject.into();
        self
    }

    /// Set the plain text body.
    #[must_use]
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// Set the HTML body.
    #[must_use]
    pub fn html(mut self, html: impl Into<String>) -> Self {
        self.html = Some(html.into());
        self
    }

    /// Attach a file.
    #[must_use]
    pub fn attach(mut self, attachment: Attachment) -> Self {
        self.attachments.push(attachment);
        self
    }

    /// Add a custom header.
    #[must_use]
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    /// Add a tag. SendGrid has no tags, so a tag is sent as a `custom_args` entry.
    #[must_use]
    pub fn tag(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.tags.push((name.into(), value.into()));
        self
    }

    /// Set the SendGrid-specific options.
    #[must_use]
    pub fn options(mut self, options: Options) -> Self {
        self.options = options;
        self
    }

    /// Build the JSON body for `POST /v3/mail/send`.
    ///
    /// Recipients are de-duplicated (case-insensitively, `to` first, then `cc`, then `bcc`)
    /// because SendGrid rejects an address that appears twice in one personalization. The plain
    /// text part always comes before the HTML part, as SendGrid requires.
    ///
    /// # Errors
    ///
    /// [`Error::MissingRecipient`] without a `to` address; [`Error::MissingContent`] without a
    /// body or template.
    pub fn payload(&self) -> Result<Value> {
        if self.to.is_empty() {
            return Err(Error::MissingRecipient);
        }
        let options = &self.options;
        let has_template = options.template_id.is_some();
        if !has_template && self.text.is_none() && self.html.is_none() {
            return Err(Error::MissingContent);
        }

        let mut seen = Vec::new();
        let mut personalization = Map::new();
        for (field, list) in [("to", &self.to), ("cc", &self.cc), ("bcc", &self.bcc)] {
            let unique: Vec<Value> = list
                .iter()
                .filter(|address| {
                    let key = address.email.to_ascii_lowercase();
                    let fresh = !seen.contains(&key);
                    seen.push(key);
                    fresh
                })
                .map(Address::to_json)
                .collect();
            if !unique.is_empty() {
                personalization.insert(field.into(), unique.into());
            }
        }
        if !options.dynamic_template_data.is_empty() {
            personalization.insert(
                "dynamic_template_data".into(),
                options.dynamic_template_data.clone().into(),
            );
        }

        let mut body = Map::new();
        body.insert("personalizations".into(), json!([personalization]));
        body.insert("from".into(), self.from.to_json());
        match self.reply_to.as_slice() {
            [] => {}
            [single] => {
                body.insert("reply_to".into(), single.to_json());
            }
            many => {
                body.insert(
                    "reply_to_list".into(),
                    many.iter().map(Address::to_json).collect::<Vec<_>>().into(),
                );
            }
        }
        if !self.subject.is_empty() {
            body.insert("subject".into(), self.subject.clone().into());
        }

        let mut content = Vec::new();
        if let Some(text) = &self.text {
            content.push(json!({ "type": "text/plain", "value": text }));
        }
        if let Some(html) = &self.html {
            content.push(json!({ "type": "text/html", "value": html }));
        }
        if !content.is_empty() {
            body.insert("content".into(), content.into());
        }

        if !self.attachments.is_empty() {
            body.insert(
                "attachments".into(),
                self.attachments
                    .iter()
                    .map(Attachment::to_json)
                    .collect::<Vec<_>>()
                    .into(),
            );
        }
        if !self.headers.is_empty() {
            let headers: Map<String, Value> = self
                .headers
                .iter()
                .map(|(name, value)| (name.clone(), value.clone().into()))
                .collect();
            body.insert("headers".into(), headers.into());
        }

        let mut custom_args: BTreeMap<String, Value> = self
            .tags
            .iter()
            .map(|(name, value)| (name.clone(), value.clone().into()))
            .collect();
        custom_args.extend(
            options
                .custom_args
                .iter()
                .map(|(key, value)| (key.clone(), value.clone())),
        );
        if !custom_args.is_empty() {
            // SendGrid wants string values in custom_args.
            let args: Map<String, Value> = custom_args
                .into_iter()
                .map(|(key, value)| match value {
                    Value::String(_) => (key, value),
                    other => (key, Value::String(other.to_string())),
                })
                .collect();
            body.insert("custom_args".into(), args.into());
        }
        if !options.categories.is_empty() {
            body.insert("categories".into(), options.categories.clone().into());
        }
        if let Some(id) = &options.template_id {
            body.insert("template_id".into(), id.clone().into());
        }
        if let Some(at) = options.send_at {
            body.insert("send_at".into(), at.into());
        }
        if let Some(id) = &options.batch_id {
            body.insert("batch_id".into(), id.clone().into());
        }
        if let Some(asm) = &options.asm {
            body.insert("asm".into(), serde_json::to_value(asm)?);
        }
        if let Some(pool) = &options.ip_pool_name {
            body.insert("ip_pool_name".into(), pool.clone().into());
        }
        if let Some(settings) = &options.mail_settings {
            body.insert("mail_settings".into(), settings.clone());
        }
        if let Some(settings) = &options.tracking_settings {
            body.insert("tracking_settings".into(), settings.clone());
        }
        for (key, value) in &options.extra {
            body.insert(key.clone(), value.clone());
        }

        Ok(Value::Object(body))
    }
}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Self::Config(error.to_string())
    }
}
