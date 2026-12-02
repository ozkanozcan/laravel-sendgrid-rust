//! Sends one email with the framework-independent client.
//!
//! ```shell
//! SENDGRID_API_KEY=SG.xxx cargo run --example client --no-default-features
//! ```

use laravel_sendgrid::{Address, ClientConfig, Mail, Options, SendGridClient};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let key = std::env::var("SENDGRID_API_KEY")?;
    let client = SendGridClient::new(ClientConfig::new(key))?;

    let mail = Mail::new(Address::named("hello@example.com", "Acme"))
        .to(Address::new("taylor@example.com"))
        .subject("Welcome")
        .text("Thanks for signing up.")
        .html("<p>Thanks for signing up.</p>")
        .options(Options::new().category("welcome").sandbox_mode(true));

    let sent = client.send(&mail).await?;
    println!("accepted, message id: {:?}", sent.message_id);

    Ok(())
}
