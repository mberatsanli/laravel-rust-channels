//! Feature tests for the Web Push channel against a mock push service.
#![expect(
    clippy::unwrap_used,
    reason = "a test should fail loudly when a fixture or request is broken"
)]

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ece::EcKeyComponents;
use laravel::Application;
use laravel::notification;
use laravel::notification::Receives;
use laravel_webpush_channel::{
    Action, Subscription, Urgency, WebPush, WebPushError, WebPushMessage, WebPushServiceProvider,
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

/// The VAPID key pair, as URL-safe base64 private and public keys.
fn vapid_keys() -> (String, String) {
    let (keys, _) = ece::generate_keypair_and_auth_secret().unwrap();
    let components = keys.raw_components().unwrap();

    (
        URL_SAFE_NO_PAD.encode(components.private_key()),
        URL_SAFE_NO_PAD.encode(components.public_key()),
    )
}

/// A browser's subscription at the mock server, and what the browser decrypts with.
struct Browser {
    subscription: Subscription,
    keys: EcKeyComponents,
    auth: [u8; 16],
}

impl Browser {
    fn new(server: &MockServer) -> Self {
        let (keys, auth) = ece::generate_keypair_and_auth_secret().unwrap();
        let subscription = Subscription::new(
            format!("{}/push/browser-1", server.uri()),
            URL_SAFE_NO_PAD.encode(keys.pub_as_raw().unwrap()),
            URL_SAFE_NO_PAD.encode(auth),
        );

        Self {
            subscription,
            keys: keys.raw_components().unwrap(),
            auth,
        }
    }

    fn decrypt(&self, request: &Request) -> Value {
        serde_json::from_slice(&ece::decrypt(&self.keys, &self.auth, &request.body).unwrap()).unwrap()
    }
}

fn app(vapid: &(String, String)) -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(WebPushServiceProvider);
        })
        .with_envs([
            ("WEBPUSH_VAPID_PRIVATE_KEY", vapid.0.as_str()),
            ("WEBPUSH_VAPID_PUBLIC_KEY", vapid.1.as_str()),
            ("WEBPUSH_SUBJECT", "mailto:ops@example.com"),
        ])
        .create()
}

async fn server(status: u16) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(status))
        .mount(&server)
        .await;

    server
}

async fn send(app: Application, subscription: Subscription, message: WebPushMessage) -> laravel::Result<()> {
    let user = User {
        subscription: Some(subscription),
    };

    app.scope(async || notification::to(&user).send(Push(message)).await)
        .await
}

fn header<'a>(request: &'a Request, name: &str) -> Option<&'a str> {
    request.headers.get(name).map(|value| value.to_str().unwrap())
}

#[tokio::test]
async fn it_sends_the_encrypted_payload_signed_with_vapid() {
    let server = server(201).await;
    let browser = Browser::new(&server);
    let vapid = vapid_keys();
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

    send(app(&vapid), browser.subscription.clone(), message).await.unwrap();

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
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

    let authorization = header(request, "authorization").unwrap();
    let (jwt, public_key) = authorization
        .strip_prefix("vapid t=")
        .and_then(|rest| rest.split_once(", k="))
        .unwrap();
    assert_eq!(public_key, vapid.1);
    let claims: Value =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(jwt.split('.').nth(1).unwrap()).unwrap()).unwrap();
    assert_eq!(
        claims["aud"], "http://127.0.0.1",
        "web-push signs the origin without its port"
    );
    assert_eq!(claims["sub"], "mailto:ops@example.com");
}

#[tokio::test]
async fn messages_without_their_own_ttl_use_the_configured_ttl() {
    let server = server(201).await;
    let browser = Browser::new(&server);

    send(
        app(&vapid_keys()),
        browser.subscription.clone(),
        WebPushMessage::new("Hi"),
    )
    .await
    .unwrap();

    let requests = server.received_requests().await.unwrap();
    assert_eq!(header(&requests[0], "ttl"), Some("2419200"));
    assert_eq!(header(&requests[0], "urgency"), None);
    assert_eq!(browser.decrypt(&requests[0]), json!({ "title": "Hi" }));
}

#[tokio::test]
async fn a_gone_subscription_fails_with_subscription_gone() {
    let server = server(410).await;
    let browser = Browser::new(&server);

    let error = send(
        app(&vapid_keys()),
        browser.subscription.clone(),
        WebPushMessage::new("Hi"),
    )
    .await
    .unwrap_err();

    assert!(
        error.chain().any(|source| matches!(
            source.downcast_ref(),
            Some(WebPushError::SubscriptionGone { status: 410 })
        )),
        "{error}"
    );
    assert!(!format!("{error} {error:?}").contains("/push/browser-1"), "{error:?}");
}

#[tokio::test]
async fn other_refusals_name_the_status_and_reply() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(400).set_body_string("UnauthorizedRegistration"))
        .mount(&server)
        .await;
    let browser = Browser::new(&server);

    let error = send(
        app(&vapid_keys()),
        browser.subscription.clone(),
        WebPushMessage::new("Hi"),
    )
    .await
    .unwrap_err()
    .to_string();

    assert!(
        error.contains("the push service refused the message with HTTP 400: UnauthorizedRegistration"),
        "{error}"
    );
}

#[tokio::test]
async fn queued_messages_reach_the_push_service_from_the_worker() {
    let server = server(201).await;
    let browser = Browser::new(&server);
    let user = User {
        subscription: Some(browser.subscription.clone()),
    };

    app(&vapid_keys())
        .scope(async || {
            notification::to(&user)
                .queue(Push(WebPushMessage::new("Hi")))
                .on_connection("sync")
                .await
                .unwrap();
        })
        .await;

    let requests = server.received_requests().await.unwrap();
    assert_eq!(browser.decrypt(&requests[0]), json!({ "title": "Hi" }));
}

#[tokio::test]
async fn a_public_key_that_does_not_match_the_private_key_stops_the_boot() {
    let (private_key, _) = vapid_keys();
    let (_, other_public_key) = vapid_keys();

    let error = app(&(private_key, other_public_key))
        .boot()
        .await
        .expect_err("booting should fail")
        .to_string();

    assert!(error.contains("doesn't match"), "{error}");
}

async fn rejection(message: WebPushMessage) -> String {
    let server = server(201).await;
    let browser = Browser::new(&server);

    let error = send(app(&vapid_keys()), browser.subscription.clone(), message)
        .await
        .unwrap_err()
        .to_string();
    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "nothing reaches the push service"
    );

    error
}

#[tokio::test]
async fn check_rejects_messages_push_services_would_refuse() {
    let error = rejection(WebPushMessage::new(" ")).await;
    assert!(error.contains("the title is empty"), "{error}");

    let error = rejection(WebPushMessage::new("Hi").body("x".repeat(3100))).await;
    assert!(error.contains("bytes; push services allow 3052"), "{error}");

    let error = rejection(WebPushMessage::new("Hi").topic("not a topic!")).await;
    assert!(error.contains("the topic `not a topic!` isn't"), "{error}");

    let error = rejection(WebPushMessage::new("Hi").renotify()).await;
    assert!(error.contains("renotifies without a tag"), "{error}");
}
