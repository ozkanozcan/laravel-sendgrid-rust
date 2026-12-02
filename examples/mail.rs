//! Sends an email through the `sendgrid` mail driver.
//!
//! ```shell
//! MAIL_MAILER=sendgrid MAIL_FROM_ADDRESS=hello@example.com SENDGRID_API_KEY=SG.xxx cargo run --example mail
//! ```

use laravel::Application;
use laravel::mail::{self, Message};
use laravel_sendgrid::{Options, SendGridServiceProvider};

fn main() {
    let app = Application::configure()
        .with_providers(|providers| {
            providers.add(SendGridServiceProvider);
        })
        .create();

    let runtime = tokio_runtime();
    runtime.block_on(app.scope(async || {
        let message = Message::new()
            .subject("Welcome")
            .html("<p>Thanks for signing up.</p>")
            .with(Options::new().category("welcome").custom_arg("campaign", "launch"));

        match mail::to("taylor@example.com").send(message).await {
            Ok(sent) => println!("sent, message id: {:?}", sent.id()),
            Err(error) => eprintln!("failed: {error}"),
        }
    }));
}

fn tokio_runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
}
