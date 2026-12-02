//! SendGrid-specific send options: templates, categories, ASM, settings and raw payload fields.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Unsubscribe group settings (`asm`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asm {
    /// The unsubscribe group id.
    pub group_id: i64,
    /// Groups shown on the unsubscribe preferences page.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups_to_display: Vec<i64>,
}

/// Extra SendGrid fields for one email, the counterpart of the `sendgrid` payload that
/// `s-ichikawa/laravel-sendgrid-driver` accepts through its `setSendGridOptions`-style hooks.
///
/// Everything is optional; unset fields are left out of the request.
///
/// ```
/// use laravel_sendgrid::Options;
///
/// let options = Options::new()
///     .template_id("d-123")
///     .dynamic_template_data("first_name", "Taylor")
///     .category("welcome")
///     .sandbox_mode(true);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Options {
    /// A SendGrid template id. IDs starting with `d-` are dynamic templates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template_id: Option<String>,
    /// Handlebars data for a dynamic template (`personalizations[0].dynamic_template_data`).
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub dynamic_template_data: Map<String, Value>,
    /// Categories (`categories`, at most 10 of 255 characters).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub categories: Vec<String>,
    /// Custom args (`custom_args`), merged with the message's tags.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub custom_args: Map<String, Value>,
    /// Unix timestamp to send at, up to 72 hours ahead (`send_at`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send_at: Option<i64>,
    /// A batch id from SendGrid's batch endpoint (`batch_id`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch_id: Option<String>,
    /// Unsubscribe group (`asm`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asm: Option<Asm>,
    /// IP pool name (`ip_pool_name`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_pool_name: Option<String>,
    /// The `mail_settings` object, as SendGrid documents it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mail_settings: Option<Value>,
    /// The `tracking_settings` object, as SendGrid documents it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tracking_settings: Option<Value>,
    /// Any other top-level request fields. They override fields this crate builds.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub extra: Map<String, Value>,
}

impl Options {
    /// Empty options.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Use a SendGrid template.
    #[must_use]
    pub fn template_id(mut self, id: impl Into<String>) -> Self {
        self.template_id = Some(id.into());
        self
    }

    /// Set one dynamic template variable.
    #[must_use]
    pub fn dynamic_template_data(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.dynamic_template_data.insert(key.into(), value.into());
        self
    }

    /// Add a category.
    #[must_use]
    pub fn category(mut self, category: impl Into<String>) -> Self {
        self.categories.push(category.into());
        self
    }

    /// Set one custom arg.
    #[must_use]
    pub fn custom_arg(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.custom_args.insert(key.into(), value.into());
        self
    }

    /// Schedule the send at a Unix timestamp.
    #[must_use]
    pub fn send_at(mut self, timestamp: i64) -> Self {
        self.send_at = Some(timestamp);
        self
    }

    /// Attach the email to a batch.
    #[must_use]
    pub fn batch_id(mut self, id: impl Into<String>) -> Self {
        self.batch_id = Some(id.into());
        self
    }

    /// Set the unsubscribe group.
    #[must_use]
    pub fn asm(mut self, group_id: i64, groups_to_display: impl IntoIterator<Item = i64>) -> Self {
        self.asm = Some(Asm {
            group_id,
            groups_to_display: groups_to_display.into_iter().collect(),
        });
        self
    }

    /// Send from an IP pool.
    #[must_use]
    pub fn ip_pool_name(mut self, name: impl Into<String>) -> Self {
        self.ip_pool_name = Some(name.into());
        self
    }

    /// Set the whole `mail_settings` object.
    #[must_use]
    pub fn mail_settings(mut self, settings: Value) -> Self {
        self.mail_settings = Some(settings);
        self
    }

    /// Set the whole `tracking_settings` object.
    #[must_use]
    pub fn tracking_settings(mut self, settings: Value) -> Self {
        self.tracking_settings = Some(settings);
        self
    }

    /// Turn SendGrid's sandbox mode on or off (validates the request without sending).
    #[must_use]
    pub fn sandbox_mode(mut self, enabled: bool) -> Self {
        let settings = self.mail_settings.get_or_insert_with(|| Value::Object(Map::new()));
        if let Some(settings) = settings.as_object_mut() {
            settings.insert("sandbox_mode".into(), serde_json::json!({ "enable": enabled }));
        }
        self
    }

    /// Set any other top-level field of the request body.
    #[must_use]
    pub fn extra(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.extra.insert(key.into(), value.into());
        self
    }
}
