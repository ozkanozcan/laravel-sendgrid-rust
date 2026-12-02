use ::laravel::config::mail::MailerConfig;
use ::laravel::config::{Config, Env};
use ::laravel::container::Registrar;
use ::laravel::foundation::ServiceProvider;
use ::laravel::mail::Drivers;

use crate::integration::config::{DRIVER, SendGridConfig};
use crate::integration::transport::SendGridTransport;

/// Registers the `sendgrid` config section, the `sendgrid` mail driver and a mailer named
/// `sendgrid`, so `MAIL_MAILER=sendgrid` sends through SendGrid.
///
/// ```ignore
/// Application::configure().with_providers(|providers| {
///     providers.add(laravel_sendgrid::SendGridServiceProvider);
/// })
/// ```
///
/// The provider does not change the default mailer.
#[derive(Debug, Clone, Copy, Default)]
pub struct SendGridServiceProvider;

impl ServiceProvider for SendGridServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
        config.mail.add_mailer(DRIVER, MailerConfig::custom(DRIVER));
    }

    fn register(&self, app: &mut Registrar) {
        register(app.mail());
    }
}

/// Registers only the `sendgrid` mail driver, for applications that define their mailers
/// themselves.
pub fn register(drivers: &mut Drivers) {
    drivers.extend(DRIVER, async |app, _definition| {
        Ok(SendGridTransport::new(app.config().section::<SendGridConfig>()))
    });
}
