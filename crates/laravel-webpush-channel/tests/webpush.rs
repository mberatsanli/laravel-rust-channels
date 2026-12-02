//! Feature tests for the Web Push channel against a mock push service.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers are not #[test] functions, which clippy's test allowance covers, and a broken fixture should fail loudly"
)]

use std::assert_matches;

use aes_gcm::Aes128Gcm;
use aes_gcm::aead::{Aead, KeyInit};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hkdf::Hkdf;
use laravel::Application;
use laravel::notification;
use laravel::notification::Receives;
use laravel::time::Timestamp;
use laravel_webpush_channel::{
    Action, Subscription, Urgency, VapidPrivateKey, WebPush, WebPushConfig, WebPushError, WebPushMessage,
    WebPushServiceProvider,
};
use p256::ecdsa::signature::Verifier;
use p256::ecdsa::{Signature, SigningKey, VerifyingKey};
use p256::elliptic_curve::Generate;
use p256::elliptic_curve::sec1::ToSec1Point;
use p256::{PublicKey, SecretKey};
use serde_json::{Value, json};
use sha2::Sha256;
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
        let key = SigningKey::generate();

        Self {
            private_key: URL_SAFE_NO_PAD.encode(key.to_bytes()),
            public_key: URL_SAFE_NO_PAD.encode(key.verifying_key().to_sec1_point(false)),
        }
    }
}

/// A browser's subscription at the mock server, and what the browser decrypts with.
struct Browser {
    subscription: Subscription,
    key: SecretKey,
    auth: [u8; 16],
}

impl Browser {
    fn at(endpoint: String) -> Self {
        let key = SecretKey::generate();
        let auth = <[u8; 16]>::generate();

        Self {
            subscription: Subscription::new(
                endpoint,
                URL_SAFE_NO_PAD.encode(uncompressed(&key)),
                URL_SAFE_NO_PAD.encode(auth),
            ),
            key,
            auth,
        }
    }

    fn new(server: &MockServer) -> Self {
        Self::at(format!("{}/push/browser-1", server.uri()))
    }

    /// Decrypts the way a browser does: RFC 8188's header and record, keyed as RFC 8291 says.
    fn decrypt(&self, request: &Request) -> Value {
        let header = Header::of(request);
        assert_eq!(header.record_size, 4096);
        assert_eq!(
            header.sender.len(),
            65,
            "the key id is the sender's uncompressed public key"
        );

        let mut ikm = [0; 32];
        self.key
            .diffie_hellman(&PublicKey::from_sec1_bytes(header.sender).unwrap())
            .extract::<Sha256>(Some(&self.auth))
            .expand_multi_info(&[b"WebPush: info\0", &uncompressed(&self.key), header.sender], &mut ikm)
            .unwrap();
        let content = Hkdf::<Sha256>::new(Some(header.salt), &ikm);
        let mut key = [0; 16];
        content.expand(b"Content-Encoding: aes128gcm\0", &mut key).unwrap();
        let mut nonce = [0; 12];
        content.expand(b"Content-Encoding: nonce\0", &mut nonce).unwrap();
        let mut plaintext = Aes128Gcm::new(&key.into())
            .decrypt(&nonce.into(), header.record)
            .unwrap();

        assert_eq!(
            plaintext.pop(),
            Some(2),
            "the only record ends with the last-record delimiter"
        );
        serde_json::from_slice(&plaintext).unwrap()
    }
}

fn uncompressed(key: &SecretKey) -> Vec<u8> {
    key.public_key().as_affine().to_sec1_point(false).as_bytes().to_vec()
}

/// The `aes128gcm` header of a request's body, and the record after it.
struct Header<'a> {
    salt: &'a [u8],
    record_size: u32,
    sender: &'a [u8],
    record: &'a [u8],
}

impl<'a> Header<'a> {
    fn of(request: &'a Request) -> Self {
        let (salt, rest) = request.body.split_at(16);
        let (record_size, rest) = rest.split_first_chunk().unwrap();
        let (&[key_id_length], rest) = rest.split_first_chunk().unwrap();
        let (sender, record) = rest.split_at(usize::from(key_id_length));

        Self {
            salt,
            record_size: u32::from_be_bytes(*record_size),
            sender,
            record,
        }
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
async fn sends_the_encrypted_payload_with_the_push_headers() {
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
}

#[tokio::test]
async fn signs_a_vapid_token_for_the_push_services_origin() {
    let server = MockServer::start().await;
    push_service_accepts(&server, 1).await;
    let browser = Browser::new(&server);
    let vapid = Vapid::generate();
    let app = app(&vapid);
    let now = Timestamp::from_second(1_800_000_000).unwrap();
    app.travel_to(now);

    send(app, &browser.subscription, WebPushMessage::new("Hi"))
        .await
        .unwrap();

    let requests = server.received_requests().await.unwrap();
    let (token, public_key) = header(&requests[0], "authorization")
        .and_then(|value| value.strip_prefix("vapid t="))
        .and_then(|value| value.split_once(", k="))
        .unwrap();
    assert_eq!(public_key, vapid.public_key);
    let [header, claims, signature] = token.split('.').collect::<Vec<_>>()[..] else {
        panic!("a JWT has three parts: {token}");
    };
    assert_eq!(decode_json(header), json!({ "typ": "JWT", "alg": "ES256" }));
    assert_eq!(
        decode_json(claims),
        json!({
            "aud": format!("http://127.0.0.1:{}", server.address().port()),
            "exp": now.as_second() + 12 * 60 * 60,
            "sub": "mailto:ops@example.com",
        })
    );
    let signature = Signature::from_slice(&URL_SAFE_NO_PAD.decode(signature).unwrap()).unwrap();
    VerifyingKey::from_sec1_bytes(&URL_SAFE_NO_PAD.decode(public_key).unwrap())
        .unwrap()
        .verify(format!("{header}.{claims}").as_bytes(), &signature)
        .unwrap();
}

fn decode_json(part: &str) -> Value {
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(part).unwrap()).unwrap()
}

#[tokio::test]
async fn encrypts_each_message_with_a_fresh_key_and_salt() {
    let server = MockServer::start().await;
    push_service_accepts(&server, 2).await;
    let browser = Browser::new(&server);
    let vapid = Vapid::generate();

    for _ in 0..2 {
        send(app(&vapid), &browser.subscription, WebPushMessage::new("Hi"))
            .await
            .unwrap();
    }

    let requests = server.received_requests().await.unwrap();
    let [first, second] = [Header::of(&requests[0]), Header::of(&requests[1])];
    assert_ne!(first.salt, second.salt);
    assert_ne!(first.sender, second.sender);
    assert_eq!(browser.decrypt(&requests[1]), json!({ "title": "Hi" }));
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
    for gone in [404, 410] {
        let server = MockServer::start().await;
        push_service_answers(&server, ResponseTemplate::new(gone), 1).await;
        let browser = Browser::new(&server);

        let error = send(
            app(&Vapid::generate()),
            &browser.subscription,
            WebPushMessage::new("Hi"),
        )
        .await
        .unwrap_err();

        assert_matches!(web_push_error(&error), WebPushError::SubscriptionGone { status } if *status == gone);
        assert!(!format!("{error:#} {error:?}").contains("/push/browser-1"), "{error:?}");
    }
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
    let browser = Browser::new(&server);
    let public_key = URL_SAFE_NO_PAD.encode(uncompressed(&browser.key));
    let short_public_key = Subscription::new(
        endpoint.clone(),
        URL_SAFE_NO_PAD.encode([4; 64]),
        URL_SAFE_NO_PAD.encode(browser.auth),
    );
    let short_auth = Subscription::new(endpoint, public_key, URL_SAFE_NO_PAD.encode([7; 15]));

    for (subscription, problem) in [
        (short_public_key, "`p256dh` isn't a URL-safe base64 P-256 public key"),
        (short_auth, "`auth` isn't 16 bytes of URL-safe base64"),
    ] {
        let error = send(app(&Vapid::generate()), &subscription, WebPushMessage::new("Hi"))
            .await
            .unwrap_err();

        assert_matches!(web_push_error(&error), WebPushError::Encryption(_));
        assert!(format!("{error:#}").contains(problem), "{error:#}");
    }
}

#[tokio::test]
async fn an_endpoint_that_is_not_an_http_url_fails_to_encrypt() {
    let browser = Browser::at("https://push.example.com/push/browser-1".to_owned());
    let keys = serde_json::to_value(&browser.subscription).unwrap()["keys"].clone();

    for endpoint in [
        "push/browser-1",
        "mailto:push@example.com",
        "ftp://push.example.com/push/browser-1",
        "wss://push.example.com/push/browser-1",
    ] {
        let subscription: Subscription = serde_json::from_value(json!({ "endpoint": endpoint, "keys": keys })).unwrap();

        let error = send(app(&Vapid::generate()), &subscription, WebPushMessage::new("Hi"))
            .await
            .unwrap_err();

        assert_matches!(web_push_error(&error), WebPushError::Encryption(_), "{endpoint}");
        assert!(!format!("{error:#} {error:?}").contains("browser-1"), "{error:?}");
    }
}

#[tokio::test]
async fn an_endpoint_with_another_scheme_names_the_schemes_the_channel_accepts() {
    let browser = Browser::at("ftp://push.example.com/push/browser-1".to_owned());

    let error = send(
        app(&Vapid::generate()),
        &browser.subscription,
        WebPushMessage::new("Hi"),
    )
    .await
    .unwrap_err();

    assert!(
        format!("{error:#}").contains("the endpoint isn't an `http` or `https` URL"),
        "{error:#}"
    );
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
async fn a_private_key_outside_the_curves_range_stops_the_boot() {
    for scalar in [[0; 32], [0xff; 32]] {
        let key = URL_SAFE_NO_PAD.encode(scalar);
        let app = app_with(&Vapid::generate(), [("WEBPUSH_VAPID_PRIVATE_KEY", key.as_str())]);

        let error = app.boot().await.unwrap_err();

        assert_matches!(web_push_error(&error), WebPushError::InvalidPrivateKey(_));
        assert!(format!("{error:#}").contains("order of the P-256 curve"), "{error:#}");
    }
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

/// A message whose JSON payload has exactly `size` bytes.
fn message_of(size: usize) -> WebPushMessage {
    let json = |message: &WebPushMessage| serde_json::to_vec(&message.payload()).unwrap().len();
    let overhead = json(&WebPushMessage::new("Hi").body(""));
    let message = WebPushMessage::new("Hi").body("x".repeat(size - overhead));
    assert_eq!(json(&message), size);
    message
}

#[tokio::test]
async fn sends_a_3993_byte_payload_in_the_4096_bytes_every_push_service_accepts() {
    let server = MockServer::start().await;
    push_service_accepts(&server, 1).await;
    let browser = Browser::new(&server);
    let message = message_of(3993);

    send(app(&Vapid::generate()), &browser.subscription, message.clone())
        .await
        .unwrap();

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests[0].body.len(), 4096);
    assert_eq!(browser.decrypt(&requests[0]), message.payload());
}

#[tokio::test]
async fn check_rejects_a_payload_over_3993_bytes() {
    assert_eq!(
        rejection(message_of(3994)).await,
        ["the payload has 3994 bytes; push services allow 3993"]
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
