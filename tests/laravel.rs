//! The mail driver, sent through the framework's own mailer against a faked HTTP client.
#![cfg(feature = "laravel")]

use laravel::Application;
use laravel::config::Env;
use laravel::config::mail::MailerConfig;
use laravel::foundation::ApplicationBuilder;
use laravel::http::client::{self, Request};
use laravel::mail::{self, Attachment, Message};
use laravel_sendgrid::{Options, SendGridConfig, SendGridServiceProvider};
use serde_json::{Value, json};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn configure(extra: &[(&'static str, String)]) -> ApplicationBuilder {
    let mut env: Vec<(String, String)> = vec![
        ("MAIL_FROM_ADDRESS".into(), "orders@acme.test".into()),
        ("MAIL_MAILER".into(), "sendgrid".into()),
        ("SENDGRID_API_KEY".into(), "SG.framework_key".into()),
    ];
    env.extend(extra.iter().map(|(key, value)| ((*key).to_owned(), value.clone())));

    Application::configure()
        .replace_env(Env::from_iter(env))
        .with_providers(|providers| {
            providers.add(SendGridServiceProvider);
        })
}

fn json_body(request: &Request) -> Value {
    request.json().unwrap()
}

#[tokio::test]
async fn the_sendgrid_mailer_sends_every_field_and_reports_the_message_id() {
    let app = configure(&[]).create();
    app.scope(async || {
        let http = client::fake().with(
            "api.sendgrid.com/v3/mail/send",
            client::response().status(202).header("X-Message-Id", "sg-id-1"),
        );

        let sent = mail::to(("taylor@laravel.com", "Taylor Otwell"))
            .bcc("audit@acme.test")
            .send(
                Message::new()
                    .from(("billing@acme.test", "Acme Billing"))
                    .reply_to("help@acme.test")
                    .subject("Your invoice")
                    .html(r#"<img src="cid:logo"> Thanks!"#)
                    .text("Thanks!")
                    .header("X-Entity", "invoice-42")
                    .tag("order", "42")
                    .attach(Attachment::from_bytes(b"pdf".to_vec(), "Invoice.pdf"))
                    .embed("logo", Attachment::from_bytes(b"png".to_vec(), "logo.png"))
                    .with(
                        Options::new()
                            .template_id("d-abc")
                            .dynamic_template_data("n", 1)
                            .category("billing"),
                    ),
            )
            .await
            .unwrap();

        assert_eq!(sent.id(), Some("sg-id-1"));
        http.assert_sent_count(1);
        let request = &http.sent()[0];
        assert_eq!(request.method().as_str(), "POST");
        assert_eq!(request.header("authorization"), Some("Bearer SG.framework_key"));
        let body = json_body(request);
        assert_eq!(
            body["from"],
            json!({ "email": "billing@acme.test", "name": "Acme Billing" })
        );
        assert_eq!(
            body["personalizations"][0],
            json!({
                "to": [{ "email": "taylor@laravel.com", "name": "Taylor Otwell" }],
                "bcc": [{ "email": "audit@acme.test" }],
                "dynamic_template_data": { "n": 1 },
            })
        );
        assert_eq!(body["reply_to"], json!({ "email": "help@acme.test" }));
        assert_eq!(body["subject"], "Your invoice");
        assert_eq!(body["content"][0], json!({ "type": "text/plain", "value": "Thanks!" }));
        assert_eq!(body["content"][1]["type"], "text/html");
        assert_eq!(body["headers"], json!({ "X-Entity": "invoice-42" }));
        assert_eq!(body["custom_args"], json!({ "order": "42" }));
        assert_eq!(body["categories"], json!(["billing"]));
        assert_eq!(body["template_id"], "d-abc");
        assert_eq!(body["attachments"][0]["disposition"], "attachment");
        assert_eq!(body["attachments"][0]["filename"], "Invoice.pdf");
        assert_eq!(body["attachments"][1]["disposition"], "inline");
        assert_eq!(body["attachments"][1]["content_id"], "logo");
    })
    .await;
}

#[tokio::test]
async fn a_4xx_answer_is_permanent_and_a_429_or_5xx_is_not() {
    let app = configure(&[]).create();
    app.scope(async || {
        let _http = client::fake().with(
            "api.sendgrid.com/v3/mail/send",
            client::response()
                .status(400)
                .json(json!({ "errors": [{ "message": "Bad from", "field": "from" }] })),
        );
        let error = mail::to("a@laravel.com")
            .send(Message::new().text("Hi"))
            .await
            .unwrap_err();

        assert!(error.to_string().contains("HTTP 400: Bad from (from)"), "{error}");
        let source = error
            .chain()
            .filter_map(|e| e.downcast_ref::<client::Error>())
            .next()
            .unwrap();
        assert!(source.is_permanent());
        assert!(!error.to_string().contains("SG.framework_key"));
    })
    .await;

    app.scope(async || {
        let _http = client::fake().with("api.sendgrid.com/v3/mail/send", client::response().status(429));
        let error = mail::to("a@laravel.com")
            .send(Message::new().text("Hi"))
            .await
            .unwrap_err();

        let source = error
            .chain()
            .filter_map(|e| e.downcast_ref::<client::Error>())
            .next()
            .unwrap();
        assert!(!source.is_permanent());
    })
    .await;
}

#[tokio::test]
async fn a_missing_key_fails_the_send_without_a_request() {
    let app = Application::configure()
        .replace_env(Env::from_iter([("MAIL_FROM_ADDRESS", "orders@acme.test")]))
        .with_providers(|providers| {
            providers.add(SendGridServiceProvider);
        })
        .with_config(|config, _| config.mail.default = "sendgrid".into())
        .create();
    app.scope(async || {
        let http = client::fake();

        let error = mail::to("a@laravel.com")
            .send(Message::new().text("Hi"))
            .await
            .unwrap_err();

        assert!(error.to_string().contains("SENDGRID_API_KEY"));
        http.assert_sent_count(0);
    })
    .await;
}

#[tokio::test]
async fn a_named_mailer_can_use_the_driver_and_the_endpoint_is_configurable() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v3/mail/send"))
        .and(header("authorization", "Bearer SG.framework_key"))
        .respond_with(ResponseTemplate::new(202).insert_header("x-message-id", "real-1"))
        .expect(1)
        .mount(&server)
        .await;
    let app = configure(&[("SENDGRID_ENDPOINT", server.uri())])
        .with_config(|config, _| {
            config
                .mail
                .add_mailer("transactional", MailerConfig::custom("SendGrid"));
            config.mail.default = "log".into();
        })
        .create();

    let sent = app
        .scope(async || {
            mail::mailer("transactional")
                .to("a@laravel.com")
                .send(Message::new().subject("Hi").text("Hi"))
                .await
        })
        .await
        .unwrap();

    assert_eq!(sent.id(), Some("real-1"));
}

#[test]
fn the_config_debug_output_hides_the_key() {
    let config = SendGridConfig {
        api_key: Some("SG.secret".into()),
        endpoint: "https://api.sendgrid.com".into(),
        timeout: std::time::Duration::from_secs(5).into(),
    };

    assert!(!format!("{config:?}").contains("SG.secret"));
}
