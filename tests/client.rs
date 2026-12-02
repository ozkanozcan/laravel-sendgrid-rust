//! The framework-independent client against a mock SendGrid.

use laravel_sendgrid::{Address, Attachment, ClientConfig, Error, Mail, Options, SendGridClient};
use serde_json::{Value, json};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const KEY: &str = "SG.test_key";

fn client(server: &MockServer) -> SendGridClient {
    SendGridClient::new(ClientConfig::new(KEY).endpoint(server.uri())).unwrap()
}

async fn body(server: &MockServer) -> Value {
    let requests = server.received_requests().await.unwrap();
    serde_json::from_slice(&requests[0].body).unwrap()
}

#[tokio::test]
async fn sends_the_exact_v3_request_and_returns_the_message_id() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v3/mail/send"))
        .and(header("authorization", "Bearer SG.test_key"))
        .and(header("content-type", "application/json"))
        .respond_with(ResponseTemplate::new(202).insert_header("X-Message-Id", "abc123"))
        .expect(1)
        .mount(&server)
        .await;

    let mail = Mail::new(Address::named("billing@acme.test", "Acme Billing"))
        .to(Address::named("taylor@example.com", "Taylor Otwell"))
        .cc(Address::new("cc@example.com"))
        .bcc(Address::new("audit@acme.test"))
        .reply_to(Address::new("help@acme.test"))
        .subject("Your invoice")
        .html(r#"<img src="cid:logo"> Thanks!"#)
        .text("Thanks!")
        .header("List-Unsubscribe", "<https://acme.test/u>")
        .tag("order", "42")
        .attach(Attachment::new(b"pdf".to_vec(), "Invoice.pdf", "application/pdf"))
        .attach(Attachment::new(b"png".to_vec(), "logo.png", "image/png").inline("logo"))
        .options(
            Options::new()
                .category("invoice")
                .custom_arg("customer", "7")
                .send_at(1_900_000_000)
                .asm(5, [5, 6])
                .sandbox_mode(true)
                .extra("ip_pool_name", "pool-1"),
        );
    let sent = client(&server).send(&mail).await.unwrap();

    assert_eq!(sent.message_id.as_deref(), Some("abc123"));
    assert_eq!(
        body(&server).await,
        json!({
            "personalizations": [{
                "to": [{ "email": "taylor@example.com", "name": "Taylor Otwell" }],
                "cc": [{ "email": "cc@example.com" }],
                "bcc": [{ "email": "audit@acme.test" }],
            }],
            "from": { "email": "billing@acme.test", "name": "Acme Billing" },
            "reply_to": { "email": "help@acme.test" },
            "subject": "Your invoice",
            "content": [
                { "type": "text/plain", "value": "Thanks!" },
                { "type": "text/html", "value": "<img src=\"cid:logo\"> Thanks!" },
            ],
            "attachments": [
                { "content": "cGRm", "filename": "Invoice.pdf", "type": "application/pdf", "disposition": "attachment" },
                { "content": "cG5n", "filename": "logo.png", "type": "image/png", "disposition": "inline", "content_id": "logo" },
            ],
            "headers": { "List-Unsubscribe": "<https://acme.test/u>" },
            "custom_args": { "order": "42", "customer": "7" },
            "categories": ["invoice"],
            "send_at": 1_900_000_000,
            "asm": { "group_id": 5, "groups_to_display": [5, 6] },
            "mail_settings": { "sandbox_mode": { "enable": true } },
            "ip_pool_name": "pool-1",
        })
    );
}

#[tokio::test]
async fn templates_need_no_body_and_carry_dynamic_data() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(202))
        .mount(&server)
        .await;

    let mail = Mail::new(Address::new("a@acme.test"))
        .to(Address::new("b@example.com"))
        .options(
            Options::new()
                .template_id("d-1")
                .dynamic_template_data("name", "Taylor"),
        );
    let sent = client(&server).send(&mail).await.unwrap();

    assert_eq!(sent.message_id, None);
    let body = body(&server).await;
    assert_eq!(body["template_id"], "d-1");
    assert_eq!(
        body["personalizations"][0]["dynamic_template_data"],
        json!({ "name": "Taylor" })
    );
    assert!(body.get("content").is_none());
}

#[tokio::test]
async fn recipients_are_deduplicated_and_many_reply_tos_use_reply_to_list() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(202))
        .mount(&server)
        .await;

    let mail = Mail::new(Address::new("a@acme.test"))
        .to(Address::new("Same@example.com"))
        .cc(Address::new("same@example.com"))
        .bcc(Address::new("SAME@example.com"))
        .bcc(Address::new("other@example.com"))
        .reply_to(Address::new("r1@acme.test"))
        .reply_to(Address::named("r2@acme.test", "R2"))
        .text("Hi");
    client(&server).send(&mail).await.unwrap();

    let body = body(&server).await;
    assert_eq!(
        body["personalizations"][0],
        json!({ "to": [{ "email": "Same@example.com" }], "bcc": [{ "email": "other@example.com" }] })
    );
    assert!(body.get("reply_to").is_none());
    assert_eq!(
        body["reply_to_list"][1],
        json!({ "email": "r2@acme.test", "name": "R2" })
    );
}

#[tokio::test]
async fn api_errors_carry_status_and_messages_but_never_the_key() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(400).set_body_json(
            json!({ "errors": [{ "message": "The from address does not match a verified Sender Identity.", "field": "from", "help": null }] }),
        ))
        .mount(&server)
        .await;

    let mail = Mail::new(Address::new("a@acme.test"))
        .to(Address::new("b@example.com"))
        .text("Hi");
    let error = client(&server).send(&mail).await.unwrap_err();

    let Error::Api(api) = &error else { panic!("{error:?}") };
    assert_eq!(api.status(), 400);
    assert!(api.is_permanent());
    assert_eq!(api.errors()[0].field.as_deref(), Some("from"));
    let text = format!("{error} {error:?}");
    assert!(text.contains("verified Sender Identity"));
    assert!(!text.contains(KEY));
}

#[tokio::test]
async fn rate_limits_and_server_errors_are_not_permanent() {
    for status in [429, 500, 503] {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(status))
            .mount(&server)
            .await;
        let mail = Mail::new(Address::new("a@acme.test"))
            .to(Address::new("b@example.com"))
            .text("Hi");

        let Err(Error::Api(api)) = client(&server).send(&mail).await else {
            panic!()
        };

        assert!(!api.is_permanent(), "{status}");
    }
}

#[tokio::test]
async fn invalid_mails_and_missing_keys_fail_before_any_request() {
    let server = MockServer::start().await;
    let ok = Mail::new(Address::new("a@acme.test"))
        .to(Address::new("b@example.com"))
        .text("Hi");

    let no_body = Mail::new(Address::new("a@acme.test")).to(Address::new("b@example.com"));
    assert!(matches!(
        client(&server).send(&no_body).await,
        Err(Error::MissingContent)
    ));
    let no_to = Mail::new(Address::new("a@acme.test")).text("Hi");
    assert!(matches!(
        client(&server).send(&no_to).await,
        Err(Error::MissingRecipient)
    ));
    let keyless = SendGridClient::new(ClientConfig::new("  ").endpoint(server.uri())).unwrap();
    assert!(matches!(keyless.send(&ok).await, Err(Error::MissingApiKey)));
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[test]
fn debug_output_hides_the_api_key() {
    let client = SendGridClient::new(ClientConfig::new(KEY)).unwrap();

    assert!(!format!("{client:?}").contains(KEY));
    assert!(!format!("{:?}", ClientConfig::new(KEY)).contains(KEY));
}

#[test]
fn eu_endpoint_helper_points_to_the_eu_host() {
    assert_eq!(ClientConfig::new("k").eu().endpoint, "https://api.eu.sendgrid.com");
}
