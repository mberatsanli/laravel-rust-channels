//! Feature tests for the Web Push channel against a mock push service.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers are not #[test] functions, which clippy's test allowance covers, and a broken fixture should fail loudly"
)]

use std::assert_matches;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ece::EcKeyComponents;
use laravel::Application;
use laravel::notification;
use laravel::notification::Receives;
use laravel_webpush_channel::{
    Action, Subscription, Urgency, VapidPrivateKey, WebPush, WebPushConfig, WebPushError, WebPushMessage,
    WebPushServiceProvider,
};
use serde_json::{Value, json};
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

struct User {
    subscription: Option<Subscription>,
}

impl Receives<WebPush> for User {
    fn route(&self) -> Option<Subscription> {
        self.subscription.clone()
    }
}

struct Push(WebPushMessage);

#[notification]
impl Push {
    #[via(WebPush)]
    fn web_push(&self, _user: &User) -> WebPushMessage {
        self.0.clone()
    }
}

/// A VAPID key pair as URL-safe base64.
struct Vapid {
    private_key: String,
    public_key: String,
}

impl Vapid {
    fn generate() -> Self {
        let (keys, _) = ece::generate_keypair_and_auth_secret().unwrap();
        let components = keys.raw_components().unwrap();
        // ece drops leading zero bytes, which about one key in 256 has.
        let scalar = components.private_key();
        let mut private_key = [0; 32];
        private_key[32 - scalar.len()..].copy_from_slice(scalar);

        Self {
            private_key: URL_SAFE_NO_PAD.encode(private_key),
            public_key: URL_SAFE_NO_PAD.encode(components.public_key()),
        }
    }
}

/// A browser's subscription at the mock server, and what the browser decrypts with.
struct Browser {
    subscription: Subscription,
    keys: EcKeyComponents,
    auth: [u8; 16],
}

impl Browser {
    fn at(endpoint: String) -> Self {
        let (keys, auth) = ece::generate_keypair_and_auth_secret().unwrap();

        Self {
            subscription: Subscription::new(
                endpoint,
                URL_SAFE_NO_PAD.encode(keys.pub_as_raw().unwrap()),
                URL_SAFE_NO_PAD.encode(auth),
            ),
            keys: keys.raw_components().unwrap(),
            auth,
        }
    }

    fn new(server: &MockServer) -> Self {
        Self::at(format!("{}/push/browser-1", server.uri()))
    }

    fn decrypt(&self, request: &Request) -> Value {
        serde_json::from_slice(&ece::decrypt(&self.keys, &self.auth, &request.body).unwrap()).unwrap()
    }
}

fn app_with<const N: usize>(vapid: &Vapid, envs: [(&str, &str); N]) -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(WebPushServiceProvider);
        })
        .with_env("WEBPUSH_VAPID_PRIVATE_KEY", &vapid.private_key)
        .with_env("WEBPUSH_VAPID_PUBLIC_KEY", &vapid.public_key)
        .with_env("WEBPUSH_SUBJECT", "mailto:ops@example.com")
        .with_envs(envs)
        .create()
}

fn app(vapid: &Vapid) -> Application {
    app_with(vapid, [])
}

async fn push_service_answers(server: &MockServer, response: ResponseTemplate, expected_requests: u64) {
    Mock::given(method("POST"))
        .respond_with(response)
        .expect(expected_requests)
        .mount(server)
        .await;
}

async fn push_service_accepts(server: &MockServer, expected_requests: u64) {
    push_service_answers(server, ResponseTemplate::new(201), expected_requests).await;
}

async fn send(app: Application, subscription: &Subscription, message: WebPushMessage) -> laravel::Result<()> {
    let user = User {
        subscription: Some(subscription.clone()),
    };

    app.scope(async || notification::to(&user).send(Push(message)).await)
        .await
}

fn header<'a>(request: &'a Request, name: &str) -> Option<&'a str> {
    request.headers.get(name).map(|value| value.to_str().unwrap())
}

fn web_push_error(error: &laravel::Error) -> &WebPushError {
    error
        .chain()
        .find_map(|source| source.downcast_ref())
        .unwrap_or_else(|| panic!("no WebPushError in {error:?}"))
}

#[tokio::test]
async fn sends_the_encrypted_payload_signed_with_vapid() {
    let server = MockServer::start().await;
    push_service_accepts(&server, 1).await;
    let browser = Browser::new(&server);
    let vapid = Vapid::generate();
    let message = WebPushMessage::new("Invoice paid")
        .body("Invoice #42 is paid.")
        .icon("/icons/invoice.png")
        .tag("invoice-42")
        .renotify()
        .url("/invoices/42")
        .action(Action::new("view", "View invoice"))
        .urgency(Urgency::High)
        .topic("invoice-42")
        .ttl(3600);

    send(app(&vapid), &browser.subscription, message).await.unwrap();

    let requests = server.received_requests().await.unwrap();
    let request = &requests[0];
    assert_eq!(request.url.path(), "/push/browser-1");
    assert_eq!(header(request, "ttl"), Some("3600"));
    assert_eq!(header(request, "urgency"), Some("high"));
    assert_eq!(header(request, "topic"), Some("invoice-42"));
    assert_eq!(header(request, "content-encoding"), Some("aes128gcm"));
    assert_eq!(header(request, "content-type"), Some("application/octet-stream"));
    assert_eq!(
        browser.decrypt(request),
        json!({
            "title": "Invoice paid",
            "body": "Invoice #42 is paid.",
            "icon": "/icons/invoice.png",
            "tag": "invoice-42",
            "renotify": true,
            "actions": [{ "action": "view", "title": "View invoice" }],
            "data": { "url": "/invoices/42" },
        })
    );

    let (jwt, public_key) = header(request, "authorization")
        .and_then(|value| value.strip_prefix("vapid t="))
        .and_then(|value| value.split_once(", k="))
        .unwrap();
    assert_eq!(public_key, vapid.public_key);
    let claims: Value =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(jwt.split('.').nth(1).unwrap()).unwrap()).unwrap();
    assert_eq!(
        claims["aud"], "http://127.0.0.1",
        "web-push signs the origin without its port"
    );
    assert_eq!(claims["sub"], "mailto:ops@example.com");
}

#[tokio::test]
async fn a_message_without_its_own_ttl_uses_webpush_ttl() {
    let server = MockServer::start().await;
    push_service_accepts(&server, 1).await;
    let browser = Browser::new(&server);

    send(
        app_with(&Vapid::generate(), [("WEBPUSH_TTL", "60")]),
        &browser.subscription,
        WebPushMessage::new("Hi"),
    )
    .await
    .unwrap();

    let requests = server.received_requests().await.unwrap();
    assert_eq!(header(&requests[0], "ttl"), Some("60"));
    assert_eq!(header(&requests[0], "urgency"), None);
    assert_eq!(browser.decrypt(&requests[0]), json!({ "title": "Hi" }));
}

#[tokio::test]
async fn queued_messages_reach_the_push_service_from_the_worker() {
    let server = MockServer::start().await;
    push_service_accepts(&server, 1).await;
    let browser = Browser::new(&server);
    let user = User {
        subscription: Some(browser.subscription.clone()),
    };

    app(&Vapid::generate())
        .scope(async || {
            notification::to(&user)
                .queue(Push(WebPushMessage::new("Hi")))
                .on_connection("sync")
                .await
        })
        .await
        .unwrap();

    let requests = server.received_requests().await.unwrap();
    assert_eq!(browser.decrypt(&requests[0]), json!({ "title": "Hi" }));
}

#[tokio::test]
async fn a_gone_subscription_fails_with_subscription_gone() {
    let server = MockServer::start().await;
    push_service_answers(&server, ResponseTemplate::new(410), 1).await;
    let browser = Browser::new(&server);

    let error = send(
        app(&Vapid::generate()),
        &browser.subscription,
        WebPushMessage::new("Hi"),
    )
    .await
    .unwrap_err();

    assert_matches!(web_push_error(&error), WebPushError::SubscriptionGone { status: 410 });
    assert!(!format!("{error:#} {error:?}").contains("/push/browser-1"), "{error:?}");
}

#[tokio::test]
async fn another_refusal_names_the_status_and_reply() {
    let server = MockServer::start().await;
    let refused = ResponseTemplate::new(400).set_body_string("UnauthorizedRegistration");
    push_service_answers(&server, refused, 1).await;
    let browser = Browser::new(&server);

    let error = send(
        app(&Vapid::generate()),
        &browser.subscription,
        WebPushMessage::new("Hi"),
    )
    .await
    .unwrap_err();

    assert_matches!(
        web_push_error(&error),
        WebPushError::Rejected { status: 400, body } if body == "UnauthorizedRegistration"
    );
}

#[tokio::test]
async fn an_unreachable_push_service_fails_without_revealing_the_endpoint() {
    // wiremock pools its servers, so a dropped `MockServer` keeps listening; a released port doesn't...
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let endpoint = format!("http://127.0.0.1:{port}/push/browser-1");
    let browser = Browser::at(endpoint);

    let error = send(
        app(&Vapid::generate()),
        &browser.subscription,
        WebPushMessage::new("Hi"),
    )
    .await
    .unwrap_err();

    assert_matches!(web_push_error(&error), WebPushError::Unreachable { timed_out: false });
    assert!(!format!("{error:#} {error:?}").contains("/push/browser-1"), "{error:?}");
}

#[tokio::test]
async fn sending_without_a_private_key_fails() {
    let server = MockServer::start().await;
    push_service_accepts(&server, 0).await;
    let browser = Browser::new(&server);
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(WebPushServiceProvider);
        })
        .with_env("WEBPUSH_SUBJECT", "mailto:ops@example.com")
        .create();

    let error = send(app, &browser.subscription, WebPushMessage::new("Hi"))
        .await
        .unwrap_err();

    assert_matches!(web_push_error(&error), WebPushError::MissingPrivateKey);
}

#[tokio::test]
async fn sending_without_a_subject_fails() {
    let server = MockServer::start().await;
    push_service_accepts(&server, 0).await;
    let browser = Browser::new(&server);

    let error = send(
        app_with(&Vapid::generate(), [("WEBPUSH_SUBJECT", "")]),
        &browser.subscription,
        WebPushMessage::new("Hi"),
    )
    .await
    .unwrap_err();

    assert_matches!(web_push_error(&error), WebPushError::MissingSubject);
}

#[tokio::test]
async fn a_subscription_with_malformed_keys_fails_to_encrypt() {
    let server = MockServer::start().await;
    push_service_accepts(&server, 0).await;
    let subscription = Subscription::new(format!("{}/push/browser-1", server.uri()), "not-a-key", "not-a-secret");

    let error = send(app(&Vapid::generate()), &subscription, WebPushMessage::new("Hi"))
        .await
        .unwrap_err();

    assert_matches!(web_push_error(&error), WebPushError::Encryption(_));
}

#[tokio::test]
async fn subscription_keys_of_the_wrong_length_fail_to_encrypt() {
    let server = MockServer::start().await;
    push_service_accepts(&server, 0).await;
    let endpoint = format!("{}/push/browser-1", server.uri());
    let (keys, auth) = ece::generate_keypair_and_auth_secret().unwrap();
    let public_key = URL_SAFE_NO_PAD.encode(keys.pub_as_raw().unwrap());
    let short_public_key = Subscription::new(
        endpoint.clone(),
        URL_SAFE_NO_PAD.encode([4; 64]),
        URL_SAFE_NO_PAD.encode(auth),
    );
    let short_auth = Subscription::new(endpoint, public_key, URL_SAFE_NO_PAD.encode([7; 15]));

    for subscription in [short_public_key, short_auth] {
        let error = send(app(&Vapid::generate()), &subscription, WebPushMessage::new("Hi"))
            .await
            .unwrap_err();

        assert_matches!(web_push_error(&error), WebPushError::Encryption(_));
    }
}

#[tokio::test]
async fn a_public_key_from_another_pair_stops_the_boot() {
    let vapid = Vapid {
        public_key: Vapid::generate().public_key,
        ..Vapid::generate()
    };

    let error = app(&vapid).boot().await.unwrap_err();

    assert_matches!(web_push_error(&error), WebPushError::KeyMismatch);
}

#[tokio::test]
async fn a_private_key_that_is_not_a_key_stops_the_boot() {
    let app = app_with(&Vapid::generate(), [("WEBPUSH_VAPID_PRIVATE_KEY", "not-a-key")]);

    let error = app.boot().await.unwrap_err();

    assert_matches!(web_push_error(&error), WebPushError::InvalidPrivateKey(_));
}

#[tokio::test]
async fn a_private_key_of_the_wrong_length_stops_the_boot_without_a_panic() {
    for length in [31, 33] {
        let key = URL_SAFE_NO_PAD.encode(vec![7; length]);
        let app = app_with(&Vapid::generate(), [("WEBPUSH_VAPID_PRIVATE_KEY", key.as_str())]);

        let error = app.boot().await.unwrap_err();

        assert_matches!(web_push_error(&error), WebPushError::InvalidPrivateKey(_));
        assert!(
            format!("{error:#}").contains(&format!("decodes to {length} bytes instead of 32")),
            "{error:#}"
        );
    }
}

async fn rejection(message: WebPushMessage) -> Vec<String> {
    let server = MockServer::start().await;
    push_service_accepts(&server, 0).await;
    let browser = Browser::new(&server);

    let error = send(app(&Vapid::generate()), &browser.subscription, message)
        .await
        .unwrap_err();

    match web_push_error(&error) {
        WebPushError::InvalidMessage { problems } => problems.clone(),
        other => panic!("expected an invalid message, got {other:?}"),
    }
}

#[tokio::test]
async fn check_rejects_an_empty_title() {
    assert_eq!(rejection(WebPushMessage::new(" ")).await, ["the title is empty"]);
}

#[tokio::test]
async fn check_rejects_a_payload_over_3052_bytes() {
    assert_matches!(
        rejection(WebPushMessage::new("Hi").body("x".repeat(3100))).await.as_slice(),
        [problem] if problem.ends_with("bytes; push services allow 3052")
    );
}

#[tokio::test]
async fn check_rejects_a_topic_that_is_not_url_safe_base64() {
    assert_eq!(
        rejection(WebPushMessage::new("Hi").topic("not a topic!")).await,
        ["the topic `not a topic!` isn't at most 32 URL-safe base64 characters"]
    );
}

#[tokio::test]
async fn check_rejects_renotify_without_a_tag() {
    assert_eq!(
        rejection(WebPushMessage::new("Hi").renotify()).await,
        ["it renotifies without a tag; browsers refuse `renotify` without one"]
    );
}

#[test]
fn debug_output_hides_the_private_key_and_endpoint() {
    let config = WebPushConfig::from_env(&laravel::config::Env::from_iter([(
        "WEBPUSH_VAPID_PRIVATE_KEY",
        "secret-key",
    )]));
    let subscription = Subscription::new("https://push.example.com/secret-endpoint", "p256dh", "auth");

    for output in [
        format!("{config:?}"),
        format!("{subscription:?}"),
        format!("{:?}", VapidPrivateKey::new("secret-key")),
    ] {
        assert!(!output.contains("secret"), "{output}");
    }
}

#[test]
fn public_types_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}

    assert_send_sync::<WebPushMessage>();
    assert_send_sync::<Subscription>();
    assert_send_sync::<WebPushConfig>();
    assert_send_sync::<WebPushError>();
}
