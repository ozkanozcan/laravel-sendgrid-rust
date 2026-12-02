//! The Laravel Rust integration, behind the `laravel` feature.
//!
//! Everything that touches the framework's API lives here so beta changes stay local. The core
//! ([`crate::SendGridClient`], [`crate::Mail`]) never depends on it.

mod config;
mod provider;
mod transport;

pub use config::{DRIVER, SendGridConfig};
pub use provider::{SendGridServiceProvider, register};
pub use transport::{Rejected, SendGridTransport};
