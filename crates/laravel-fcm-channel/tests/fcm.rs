//! Feature tests for the FCM channel against a mock token endpoint and FCM API.
#![expect(
    clippy::unwrap_used,
    reason = "a test should fail loudly when a fixture or request is broken"
)]

use std::path::PathBuf;

use laravel::Application;
use laravel::notification;
use laravel::notification::Receives;
use laravel_fcm_channel::{AndroidConfig, ApnsConfig, Fcm, FcmMessage, FcmServiceProvider, Route, WebpushConfig};
use serde_json::{Value, json};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

struct Device {
    fcm: Option<Route>,
}

impl Receives<Fcm> for Device {
    fn route(&self) -> Option<Route> {
        self.fcm.clone()
    }
}

struct Push(FcmMessage);

#[notification]
impl Push {
    #[via(Fcm)]
    fn fcm(&self, _device: &Device) -> FcmMessage {
        self.0.clone()
    }
}

/// A service account key file whose token endpoint is the mock server.
fn credentials(server: &MockServer) -> PathBuf {
    let key = include_str!("fixtures/test-only-service-account.pem");
    let path = std::env::temp_dir().join(format!("laravel-fcm-channel-{}.json", server.address().port()));
    let credentials = json!({
        "type": "service_account",
        "project_id": "acme-from-credentials",
        "private_key_id": "test",
        "private_key": key,
        "client_email": "notifications@acme.iam.gserviceaccount.com",
        "client_id": "1",
        "token_uri": format!("{}/token", server.uri()),
    });
    std::fs::write(&path, credentials.to_string()).unwrap();

    path
}

fn app(server: &MockServer, project_id: Option<&str>) -> Application {
    let mut envs = vec![
        ("FCM_CREDENTIALS", credentials(server).display().to_string()),
        ("FCM_API_URL", server.uri()),
    ];
    if let Some(project_id) = project_id {
        envs.push(("FCM_PROJECT_ID", project_id.to_owned()));
    }

    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(FcmServiceProvider);
        })
        .with_envs(envs)
        .create()
}

async fn server(fcm: ResponseTemplate) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": "ya29.test-token",
            "expires_in": 3600,
            "token_type": "Bearer",
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/projects/acme/messages:send"))
        .respond_with(fcm)
        .mount(&server)
        .await;

    server
}

async fn accepted() -> MockServer {
    server(ResponseTemplate::new(200).set_body_json(json!({ "name": "projects/acme/messages/1" }))).await
}

async fn requests(server: &MockServer, to: &str) -> Vec<Request> {
    server
        .received_requests()
        .await
        .unwrap()
        .into_iter()
        .filter(|request| request.url.path() == to)
        .collect()
}

async fn send(app: Application, route: Route, message: FcmMessage) -> laravel::Result<()> {
    let device = Device { fcm: Some(route) };
    app.scope(async || notification::to(&device).send(Push(message)).await)
        .await
}

#[tokio::test]
async fn it_sends_the_message_to_the_device_with_a_service_account_token() {
    let server = accepted().await;
    let message = FcmMessage::notification("Invoice paid", "Invoice #42 is paid.")
        .image("https://example.com/invoice.png")
        .data("invoice_id", "42")
        .android(
            AndroidConfig::new()
                .high_priority()
                .ttl(3600)
                .collapse_key("invoices")
                .channel_id("billing")
                .color("#2ECC71"),
        )
        .apns(
            ApnsConfig::new()
                .header("apns-priority", "10")
                .payload(json!({ "aps": { "sound": "default" } })),
        )
        .webpush(WebpushConfig::new().link("https://example.com/invoices/42"));

    send(app(&server, Some("acme")), Route::token("device-token"), message)
        .await
        .unwrap();

    let token = requests(&server, "/token").await;
    assert_eq!(token.len(), 1);
    let form = String::from_utf8(token[0].body.clone()).unwrap();
    assert!(
        form.starts_with("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer&assertion=ey"),
        "{form}"
    );

    let sent = requests(&server, "/v1/projects/acme/messages:send").await;
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].headers.get("authorization").unwrap(), "Bearer ya29.test-token");
    assert_eq!(
        serde_json::from_slice::<Value>(&sent[0].body).unwrap(),
        json!({
            "message": {
                "token": "device-token",
                "notification": {
                    "title": "Invoice paid",
                    "body": "Invoice #42 is paid.",
                    "image": "https://example.com/invoice.png",
                },
                "data": { "invoice_id": "42" },
                "android": {
                    "collapse_key": "invoices",
                    "priority": "HIGH",
                    "ttl": "3600s",
                    "notification": { "channel_id": "billing", "color": "#2ECC71" },
                },
                "apns": {
                    "headers": { "apns-priority": "10" },
                    "payload": { "aps": { "sound": "default" } },
                },
                "webpush": { "fcm_options": { "link": "https://example.com/invoices/42" } },
            },
        })
    );
}

#[tokio::test]
async fn topics_and_conditions_are_targets_too_and_the_token_is_reused() {
    let server = accepted().await;
    let app = app(&server, Some("acme"));

    app.scope(async || {
        for route in [
            Route::topic("invoices"),
            Route::condition("'a' in topics || 'b' in topics"),
        ] {
            let device = Device { fcm: Some(route) };
            notification::to(&device)
                .send(Push(FcmMessage::new().data("sync", "1")))
                .await
                .unwrap();
        }
    })
    .await;

    assert_eq!(requests(&server, "/token").await.len(), 1, "gcp_auth caches the token");
    let bodies: Vec<Value> = requests(&server, "/v1/projects/acme/messages:send")
        .await
        .iter()
        .map(|request| serde_json::from_slice(&request.body).unwrap())
        .collect();
    assert_eq!(
        bodies,
        [
            json!({ "message": { "topic": "invoices", "data": { "sync": "1" } } }),
            json!({ "message": { "condition": "'a' in topics || 'b' in topics", "data": { "sync": "1" } } }),
        ]
    );
}

#[tokio::test]
async fn the_project_defaults_to_the_credentials_project() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": "ya29.test-token",
            "expires_in": 3600,
            "token_type": "Bearer",
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/projects/acme-from-credentials/messages:send"))
        .respond_with(ResponseTemplate::new(200))
        .expect(1)
        .mount(&server)
        .await;

    send(
        app(&server, None),
        Route::token("t"),
        FcmMessage::notification("Hi", "There"),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn fcm_errors_fail_the_send() {
    let server = server(ResponseTemplate::new(404).set_body_json(json!({
        "error": { "code": 404, "message": "Requested entity was not found.", "status": "NOT_FOUND" },
    })))
    .await;

    let error = send(
        app(&server, Some("acme")),
        Route::token("stale"),
        FcmMessage::notification("Hi", "There"),
    )
    .await
    .unwrap_err();
    let error = format!("{error} {error:?}");

    assert!(error.contains("FCM didn't accept the message"), "{error}");
    assert!(error.contains("404"), "{error}");
}

#[tokio::test]
async fn queued_messages_reach_fcm_from_the_worker() {
    let server = accepted().await;
    let device = Device {
        fcm: Some(Route::topic("invoices")),
    };

    app(&server, Some("acme"))
        .scope(async || {
            notification::to(&device)
                .queue(Push(FcmMessage::notification("Hi", "There")))
                .on_connection("sync")
                .await
                .unwrap();
        })
        .await;

    assert_eq!(requests(&server, "/v1/projects/acme/messages:send").await.len(), 1);
}

async fn rejection(message: FcmMessage) -> String {
    let server = accepted().await;

    let error = send(app(&server, Some("acme")), Route::token("t"), message)
        .await
        .unwrap_err()
        .to_string();
    assert!(
        requests(&server, "/v1/projects/acme/messages:send").await.is_empty(),
        "nothing reaches FCM"
    );

    error
}

#[tokio::test]
async fn check_rejects_messages_fcm_would_refuse() {
    let error = rejection(FcmMessage::new()).await;
    assert!(
        error.contains("it has no notification, data, or platform options"),
        "{error}"
    );

    let error = rejection(FcmMessage::new().data("from", "x").data("google.id", "y")).await;
    assert!(error.contains("the data key `from` is reserved"), "{error}");
    assert!(error.contains("the data key `google.id` is reserved"), "{error}");

    let error = rejection(FcmMessage::new().data("blob", "x".repeat(4100))).await;
    assert!(error.contains("bytes; FCM allows 4096"), "{error}");

    let error = rejection(FcmMessage::notification("Hi", "There").android(AndroidConfig::new().color("green"))).await;
    assert!(
        error.contains("the Android color `green` isn't in `#rrggbb` form"),
        "{error}"
    );

    let error =
        rejection(FcmMessage::notification("Hi", "There").webpush(WebpushConfig::new().link("http://x.test"))).await;
    assert!(error.contains("isn't an HTTPS URL"), "{error}");
}
