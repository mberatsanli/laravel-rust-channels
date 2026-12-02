//! Feature tests for the FCM channel against a mock token endpoint and FCM API.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers are not #[test] functions, which clippy's test allowance covers, and a broken fixture should fail loudly"
)]

use std::assert_matches;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use laravel::Application;
use laravel::notification;
use laravel::notification::Receives;
use laravel_fcm_channel::{
    AndroidConfig, ApnsConfig, Fcm, FcmConfig, FcmError, FcmMessage, FcmServiceProvider, Route, WebpushConfig,
};
use serde_json::{Value, json};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

const SEND_PATH: &str = "/v1/projects/acme/messages:send";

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

/// The service account's RSA key, made per run so no private key is committed.
static PRIVATE_KEY: LazyLock<String> = LazyLock::new(|| {
    let key = openssl::pkey::PKey::from_rsa(openssl::rsa::Rsa::generate(2048).unwrap()).unwrap();
    String::from_utf8(key.private_key_to_pem_pkcs8().unwrap()).unwrap()
});

/// A service account key file whose token endpoint is the mock server.
fn credentials(server: &MockServer, project_id: Option<&str>) -> PathBuf {
    let path = std::env::temp_dir().join(format!("laravel-fcm-channel-{}.json", server.address().port()));
    let mut credentials = json!({
        "type": "service_account",
        "private_key_id": "test",
        "private_key": *PRIVATE_KEY,
        "client_email": "notifications@acme.iam.gserviceaccount.com",
        "client_id": "1",
        "token_uri": format!("{}/token", server.uri()),
    });
    if let Some(project_id) = project_id {
        credentials["project_id"] = json!(project_id);
    }
    std::fs::write(&path, credentials.to_string()).unwrap();

    path
}

fn app_with(server: &MockServer, credentials: &Path, project_id: Option<&str>) -> Application {
    let mut app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(FcmServiceProvider);
        })
        .with_env("FCM_CREDENTIALS", credentials.display().to_string())
        .with_env("FCM_API_URL", server.uri());
    if let Some(project_id) = project_id {
        app = app.with_env("FCM_PROJECT_ID", project_id);
    }

    app.create()
}

fn app(server: &MockServer) -> Application {
    app_with(
        server,
        &credentials(server, Some("acme-from-credentials")),
        Some("acme"),
    )
}

async fn google_grants_a_token(server: &MockServer, expected_requests: u64) {
    Mock::given(method("POST"))
        .and(path("/token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": "ya29.test-token",
            "expires_in": 3600,
            "token_type": "Bearer",
        })))
        .expect(expected_requests)
        .mount(server)
        .await;
}

async fn fcm_answers(server: &MockServer, response: ResponseTemplate, expected_requests: u64) {
    Mock::given(method("POST"))
        .and(path(SEND_PATH))
        .respond_with(response)
        .expect(expected_requests)
        .mount(server)
        .await;
}

async fn fcm_accepts(server: &MockServer, expected_requests: u64) {
    google_grants_a_token(server, expected_requests.min(1)).await;
    let accepted = ResponseTemplate::new(200).set_body_json(json!({ "name": "projects/acme/messages/1" }));
    fcm_answers(server, accepted, expected_requests).await;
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

async fn bodies(server: &MockServer) -> Vec<Value> {
    requests(server, SEND_PATH)
        .await
        .iter()
        .map(|request| serde_json::from_slice(&request.body).unwrap())
        .collect()
}

async fn send(app: Application, route: Route, message: FcmMessage) -> laravel::Result<()> {
    let device = Device { fcm: Some(route) };

    app.scope(async || notification::to(&device).send(Push(message)).await)
        .await
}

fn fcm_error(error: &laravel::Error) -> &FcmError {
    error
        .chain()
        .find_map(|source| source.downcast_ref())
        .unwrap_or_else(|| panic!("no FcmError in {error:?}"))
}

#[tokio::test]
async fn sends_the_message_to_the_device_with_a_service_account_token() {
    let server = MockServer::start().await;
    fcm_accepts(&server, 1).await;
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

    send(app(&server), Route::token("device-token"), message).await.unwrap();

    let token = requests(&server, "/token").await;
    let form = String::from_utf8(token[0].body.clone()).unwrap();
    assert!(
        form.starts_with("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer&assertion=ey"),
        "{form}"
    );
    let sent = requests(&server, SEND_PATH).await;
    assert_eq!(sent[0].headers.get("authorization").unwrap(), "Bearer ya29.test-token");
    assert_eq!(
        bodies(&server).await,
        [json!({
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
        })]
    );
}

#[tokio::test]
async fn topics_and_conditions_are_targets_and_the_token_is_fetched_once() {
    let server = MockServer::start().await;
    fcm_accepts(&server, 2).await;
    let app = app(&server);

    app.scope(async || {
        for route in [
            Route::topic("invoices"),
            Route::condition("'a' in topics || 'b' in topics"),
        ] {
            let device = Device { fcm: Some(route) };
            notification::to(&device)
                .send(Push(FcmMessage::new().data("sync", "1")))
                .await?;
        }
        Ok::<_, laravel::Error>(())
    })
    .await
    .unwrap();

    assert_eq!(
        bodies(&server).await,
        [
            json!({ "message": { "topic": "invoices", "data": { "sync": "1" } } }),
            json!({ "message": { "condition": "'a' in topics || 'b' in topics", "data": { "sync": "1" } } }),
        ]
    );
}

#[tokio::test]
async fn the_project_defaults_to_the_credentials_project() {
    let server = MockServer::start().await;
    google_grants_a_token(&server, 1).await;
    Mock::given(method("POST"))
        .and(path("/v1/projects/acme-from-credentials/messages:send"))
        .respond_with(ResponseTemplate::new(200))
        .expect(1)
        .mount(&server)
        .await;
    let app = app_with(&server, &credentials(&server, Some("acme-from-credentials")), None);

    send(app, Route::token("t"), FcmMessage::notification("Hi", "There"))
        .await
        .unwrap();
}

#[tokio::test]
async fn queued_messages_reach_fcm_from_the_worker() {
    let server = MockServer::start().await;
    fcm_accepts(&server, 1).await;
    let device = Device {
        fcm: Some(Route::topic("invoices")),
    };

    app(&server)
        .scope(async || {
            notification::to(&device)
                .queue(Push(FcmMessage::notification("Hi", "There")))
                .on_connection("sync")
                .await
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn a_refusal_from_fcm_fails_the_send_with_the_http_error() {
    let server = MockServer::start().await;
    google_grants_a_token(&server, 1).await;
    let not_found = ResponseTemplate::new(404).set_body_json(json!({
        "error": { "code": 404, "message": "Requested entity was not found.", "status": "NOT_FOUND" },
    }));
    fcm_answers(&server, not_found, 1).await;

    let error = send(
        app(&server),
        Route::token("stale"),
        FcmMessage::notification("Hi", "There"),
    )
    .await
    .unwrap_err();

    let refusal = error
        .chain()
        .find_map(|source| source.downcast_ref::<laravel::http::client::Error>())
        .unwrap();
    assert_eq!(refusal.response().map(|response| response.status().as_u16()), Some(404));
}

#[tokio::test]
async fn a_missing_credentials_file_fails_the_send() {
    let server = MockServer::start().await;
    let app = app_with(&server, Path::new("/nonexistent/firebase.json"), Some("acme"));

    let error = send(app, Route::token("t"), FcmMessage::notification("Hi", "There"))
        .await
        .unwrap_err();

    assert_matches!(fcm_error(&error), FcmError::Credentials(_));
}

#[tokio::test]
async fn credentials_without_a_project_need_fcm_project_id() {
    let server = MockServer::start().await;
    let app = app_with(&server, &credentials(&server, None), None);

    let error = send(app, Route::token("t"), FcmMessage::notification("Hi", "There"))
        .await
        .unwrap_err();

    assert_matches!(fcm_error(&error), FcmError::MissingProject(_));
}

#[tokio::test]
async fn a_refused_token_request_fails_the_send() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/token"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({ "error": "invalid_grant" })))
        .mount(&server)
        .await;
    fcm_answers(&server, ResponseTemplate::new(200), 0).await;

    let error = send(app(&server), Route::token("t"), FcmMessage::notification("Hi", "There"))
        .await
        .unwrap_err();

    assert_matches!(fcm_error(&error), FcmError::Token(_));
}

async fn rejection(message: FcmMessage) -> Vec<String> {
    let server = MockServer::start().await;
    fcm_accepts(&server, 0).await;

    let error = send(app(&server), Route::token("t"), message).await.unwrap_err();

    match fcm_error(&error) {
        FcmError::InvalidMessage { problems } => problems.clone(),
        other => panic!("expected an invalid message, got {other:?}"),
    }
}

#[tokio::test]
async fn check_rejects_a_message_with_nothing_to_send() {
    assert_eq!(
        rejection(FcmMessage::new()).await,
        ["it has no notification, data, or platform options"]
    );
}

#[tokio::test]
async fn check_rejects_reserved_data_keys() {
    assert_eq!(
        rejection(FcmMessage::new().data("from", "x").data("google.id", "y")).await,
        [
            "the data key `from` is reserved",
            "the data key `google.id` is reserved"
        ]
    );
}

#[tokio::test]
async fn check_rejects_a_payload_over_4096_bytes() {
    assert_matches!(
        rejection(FcmMessage::new().data("blob", "x".repeat(4100))).await.as_slice(),
        [problem] if problem.ends_with("bytes; FCM allows 4096")
    );
}

#[tokio::test]
async fn check_rejects_an_android_color_outside_rrggbb() {
    let message = FcmMessage::notification("Hi", "There").android(AndroidConfig::new().color("green"));

    assert_eq!(
        rejection(message).await,
        ["the Android color `green` isn't in `#rrggbb` form"]
    );
}

#[tokio::test]
async fn check_rejects_a_web_push_link_that_is_not_https() {
    let message = FcmMessage::notification("Hi", "There").webpush(WebpushConfig::new().link("http://x.test"));

    assert_eq!(
        rejection(message).await,
        ["the web push link `http://x.test` isn't an HTTPS URL"]
    );
}

#[test]
fn public_types_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}

    assert_send_sync::<FcmMessage>();
    assert_send_sync::<Route>();
    assert_send_sync::<FcmConfig>();
    assert_send_sync::<FcmError>();
}
