//! SendGrid mail transport for [Laravel Rust](https://laravel.com/rust).
//!
//! The crate has two layers:
//!
//! - The **core** ([`SendGridClient`], [`Mail`], [`Options`], [`Error`]) does not depend on any
//!   framework and compiles with `--no-default-features`. It talks to SendGrid's v3 Mail Send API
//!   (`POST /v3/mail/send`).
//! - The **`laravel` feature** (on by default) adds the integration in [`integration`]: a config
//!   section, the [`SendGridServiceProvider`] and the `sendgrid` mail driver, so
//!   `MAIL_MAILER=sendgrid` sends every email through SendGrid.
//!
//! The API key is never logged, never part of an error and never printed by `Debug`.

mod client;
mod error;
mod mail;
mod options;

#[cfg(feature = "laravel")]
pub mod integration;

pub use client::{ClientConfig, DEFAULT_ENDPOINT, EU_ENDPOINT, SendGridClient, Sent};
pub use error::{ApiError, ApiErrorItem, Error, Result};
pub use mail::{Address, Attachment, Mail};
pub use options::{Asm, Options};

#[cfg(feature = "laravel")]
pub use integration::{DRIVER, SendGridConfig, SendGridServiceProvider, SendGridTransport};
