# laravel-sendgrid

> Part of **OzSuite**, open-source packages for Laravel Rust by Özkan Özcan. A community package, not an official Laravel package. See [all OzSuite packages](https://github.com/ozkanozcan/laravel-rust-packages).

SendGrid mail transport for [Laravel Rust](https://laravel.com/rust), with a framework-independent client for
SendGrid's v3 Mail Send API.

It is the Rust counterpart of the PHP packages
[`s-ichikawa/laravel-sendgrid-driver`](https://github.com/s-ichikawa/laravel-sendgrid-driver) and
[`symfony/sendgrid-mailer`](https://symfony.com/doc/current/mailer.html#using-a-3rd-party-transport).

> Laravel Rust is pre-1.0 (beta). This crate follows its API and may change with it.

## Install

```shell
cargo add laravel-sendgrid
```

## Register the provider

```rust
Application::configure().with_providers(|providers| {
    providers.add(laravel_sendgrid::SendGridServiceProvider);
});
```

The provider adds a mailer named `sendgrid` and the `sendgrid` driver. Set `MAIL_MAILER=sendgrid` to send everything
through SendGrid, or pick it per email with `mail::mailer("sendgrid")`. You can also define your own mailers with
`MailerConfig::custom("sendgrid")`.

## Environment variables

| Variable | Default | Meaning |
| --- | --- | --- |
| `SENDGRID_API_KEY` | none | API key with the "Mail Send" permission |
| `SENDGRID_ENDPOINT` | `https://api.sendgrid.com` | Base URL. Use `https://api.eu.sendgrid.com` for EU data residency |
| `SENDGRID_TIMEOUT` | `30` | Request timeout in seconds |

A missing key fails each send with a clear error instead of failing startup.

## Usage with Laravel

```rust
use laravel::mail::{self, Message};
use laravel_sendgrid::Options;

mail::to("taylor@example.com")
    .send(
        Message::new()
            .subject("Welcome")
            .html("<p>Thanks for signing up.</p>")
            .tag("campaign", "launch") // sent as a SendGrid custom arg
            .with(Options::new().category("welcome").custom_arg("user_id", "7")),
    )
    .await?;
```

`sent.id()` is SendGrid's `X-Message-Id` response header.

### SendGrid-specific options

`Options` is a typed transport option, the counterpart of the extra SendGrid payload the PHP driver accepts. Attach it
with `Message::with(...)`. Other transports ignore it.

```rust
// Dynamic template
Message::new().with(Options::new().template_id("d-123").dynamic_template_data("first_name", "Taylor"));

// Unsubscribe group, scheduling, settings, anything else
Options::new()
    .asm(1234, [1234])
    .send_at(1_900_000_000)
    .mail_settings(serde_json::json!({ "sandbox_mode": { "enable": true } }))
    .extra("ip_pool_name", "transactional");
```

Mapping: tags become `custom_args`; inline attachments (`Message::embed`) get `disposition: inline` and a
`content_id`; a single reply-to uses `reply_to`, several use `reply_to_list`; recipients repeated across to/cc/bcc are
de-duplicated because SendGrid rejects duplicates; a template needs no body.

### Errors and queues

A 4xx answer other than 408, 409 and 429 carries the HTTP response, so queued mail fails without retries. Other
failures retry. API keys never appear in errors, logs or `Debug` output.

## Usage without Laravel

```toml
laravel-sendgrid = { version = "0.1", default-features = false }
```

```rust
use laravel_sendgrid::{Address, ClientConfig, Mail, SendGridClient};

let client = SendGridClient::new(ClientConfig::new(key).eu())?;
let sent = client
    .send(&Mail::new(Address::named("hello@example.com", "Acme"))
        .to(Address::new("taylor@example.com"))
        .subject("Hi")
        .text("Hello"))
    .await?;
println!("{:?}", sent.message_id);
```

## Feature flags

- `laravel` (default): config section, service provider and `Transport` implementation. Without it only the core client
  is compiled.

## Testing

Tests use a mock HTTP server and the framework's own `laravel::http::client::fake()`; no real SendGrid account is
touched. In your application, `mail::fake()` works as usual, and `client::fake()` lets you assert the SendGrid request.

```shell
cargo test
cargo test --no-default-features
```

## OzSuite packages

OzSuite is a family of open-source packages for Laravel Rust, maintained by Özkan Özcan. The full, up-to-date list lives at [ozkanozcan/laravel-rust-packages](https://github.com/ozkanozcan/laravel-rust-packages).

## Support and custom work

This package is built and maintained by [Özkan Özcan](https://ozkanozcan.com). See it running in the
[live demo](https://rustdemo.ozkanozcan.com).

Need a fix sooner, a custom feature, a port of another Laravel package, or a project moved to Laravel Rust?
[Hire me](https://ozkanozcan.com/laravel-rust/?utm_source=github&utm_medium=readme&utm_campaign=laravel-sendgrid-rust): I reply within one working day.

## License

MIT
