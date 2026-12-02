//! Feature tests for the Telegram channel against a mock Bot API.
#![expect(
    clippy::unwrap_used,
    reason = "a test should fail loudly when a fixture or request is broken"
)]

use laravel::Application;
use laravel::notification;
use laravel::notification::Receives;
use laravel_telegram_channel::{Button, Route, Telegram, TelegramMessage, TelegramServiceProvider};
use serde_json::{Value, json};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

struct User {
    chat: Option<Route>,
}

impl Receives<Telegram> for User {
    fn route(&self) -> Option<Route> {
        self.chat.clone()
    }
}

struct DeployFinished {
    text: String,
}

#[notification]
impl DeployFinished {
    #[via(Telegram)]
    fn telegram(&self, _user: &User) -> TelegramMessage {
        TelegramMessage::new(self.text.clone())
            .html()
            .buttons([
                Button::url("Open", "https://example.com/deploys/42"),
                Button::callback("Roll back", "rollback:42"),
            ])
            .silent()
            .without_link_preview()
    }
}

struct Ping;

#[notification]
impl Ping {
    #[via(Telegram)]
    fn telegram(&self, _user: &User) -> &'static str {
        "Ping"
    }
}

fn app(server: &MockServer) -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(TelegramServiceProvider);
        })
        .with_envs([
            ("TELEGRAM_BOT_TOKEN", "123:default-token".to_owned()),
            ("TELEGRAM_API_URL", server.uri()),
        ])
        .create()
}

fn sent_message(chat_id: i64) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "ok": true,
        "result": {
            "message_id": 1,
            "date": 1_700_000_000,
            "chat": { "id": chat_id, "type": "private", "first_name": "Taylor" },
            "text": "sent",
        },
    }))
}

async fn bodies(server: &MockServer) -> Vec<(String, Value)> {
    server
        .received_requests()
        .await
        .unwrap()
        .into_iter()
        .map(|request| {
            (
                request.url.path().to_owned(),
                serde_json::from_slice(&request.body).unwrap(),
            )
        })
        .collect()
}

#[tokio::test]
async fn it_sends_the_message_with_its_keyboard_to_the_chat() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(sent_message(42))
        .mount(&server)
        .await;
    let user = User {
        chat: Some(Route::chat(42)),
    };

    app(&server)
        .scope(async || {
            notification::to(&user)
                .send(DeployFinished {
                    text: "<b>Deploy finished</b>".into(),
                })
                .await
                .unwrap();
        })
        .await;

    assert_eq!(
        bodies(&server).await,
        [(
            "/bot123:default-token/SendMessage".to_owned(),
            json!({
                "chat_id": 42,
                "text": "<b>Deploy finished</b>",
                "parse_mode": "HTML",
                "link_preview_options": { "is_disabled": true },
                "disable_notification": true,
                "reply_markup": {
                    "inline_keyboard": [[
                        { "text": "Open", "url": "https://example.com/deploys/42" },
                        { "text": "Roll back", "callback_data": "rollback:42" },
                    ]],
                },
            }),
        )]
    );
}

#[tokio::test]
async fn a_route_token_and_username_replace_the_defaults() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/bot456:other-token/SendMessage"))
        .respond_with(sent_message(-1_001_234))
        .expect(1)
        .mount(&server)
        .await;
    let channel = User {
        chat: Some(Route::username("@acme_status").token("456:other-token")),
    };

    app(&server)
        .scope(async || {
            notification::to(&channel).send(Ping).await.unwrap();
        })
        .await;

    assert_eq!(
        bodies(&server).await[0].1,
        json!({ "chat_id": "@acme_status", "text": "Ping" })
    );
}

#[tokio::test]
async fn queued_messages_reach_telegram_from_the_worker() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(sent_message(7))
        .expect(1)
        .mount(&server)
        .await;
    let user = User {
        chat: Some(Route::chat(7)),
    };

    app(&server)
        .scope(async || {
            notification::to(&user).queue(Ping).on_connection("sync").await.unwrap();
        })
        .await;

    assert_eq!(bodies(&server).await[0].1, json!({ "chat_id": 7, "text": "Ping" }));
}

#[tokio::test]
async fn a_notifiable_without_a_chat_is_skipped() {
    let server = MockServer::start().await;

    app(&server)
        .scope(async || {
            notification::to(&User { chat: None }).send(Ping).await.unwrap();
        })
        .await;

    assert_eq!(bodies(&server).await, []);
}

#[tokio::test]
async fn telegram_errors_fail_the_send_without_the_token() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "ok": false,
            "error_code": 400,
            "description": "Bad Request: chat not found",
        })))
        .mount(&server)
        .await;
    let user = User {
        chat: Some(Route::chat(1)),
    };

    let error = app(&server)
        .scope(async || format!("{:#}", notification::to(&user).send(Ping).await.unwrap_err()))
        .await;

    assert!(error.contains("chat not found"), "{error}");
    assert!(!error.contains("default-token"), "{error}");
}

struct Invalid(TelegramMessage);

#[notification]
impl Invalid {
    #[via(Telegram)]
    fn telegram(&self, _user: &User) -> TelegramMessage {
        self.0.clone()
    }
}

async fn rejection(message: TelegramMessage) -> String {
    let server = MockServer::start().await;
    let user = User {
        chat: Some(Route::chat(1)),
    };

    let error = app(&server)
        .scope(async || {
            notification::to(&user)
                .send(Invalid(message))
                .await
                .unwrap_err()
                .to_string()
        })
        .await;
    assert!(bodies(&server).await.is_empty(), "nothing reaches Telegram");

    error
}

#[tokio::test]
async fn check_rejects_messages_telegram_would_refuse() {
    let error = rejection(TelegramMessage::new("x".repeat(4097))).await;
    assert!(
        error.contains("the text has 4097 characters; Telegram allows 4096"),
        "{error}"
    );

    let error = rejection(TelegramMessage::new("  ")).await;
    assert!(error.contains("the text is empty"), "{error}");

    let error = rejection(TelegramMessage::new("Hi").buttons([Button::callback("Go", "x".repeat(65))])).await;
    assert!(
        error.contains("button 1 in row 1: the callback data has 65 bytes; Telegram allows 1 to 64"),
        "{error}"
    );

    let error = rejection(TelegramMessage::new("Hi").buttons([Button::url("Go", "not a url")])).await;
    assert!(error.contains("`not a url` isn't a valid URL"), "{error}");
}

#[tokio::test]
async fn the_notification_fake_records_the_message() {
    let server = MockServer::start().await;
    let user = User {
        chat: Some(Route::chat(42)),
    };

    app(&server)
        .scope(async || {
            let notifications = notification::fake();
            notification::to(&user).send(Ping).await.unwrap();

            notifications.assert_sent_to_where::<Ping>(&user, |sent| {
                sent.message::<Telegram>().is_some_and(|message| message.text == "Ping")
            });
        })
        .await;
}
