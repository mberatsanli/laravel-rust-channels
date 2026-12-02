//! Feature tests for the Telegram channel against a mock Bot API.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers are not #[test] functions, which clippy's test allowance covers, and a broken fixture should fail loudly"
)]

use std::assert_matches;

use laravel::Application;
use laravel::notification;
use laravel::notification::Receives;
use laravel_telegram_channel::{
    BotToken, Button, Route, Telegram, TelegramConfig, TelegramError, TelegramMessage, TelegramServiceProvider,
};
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

struct Deliver(TelegramMessage);

#[notification]
impl Deliver {
    #[via(Telegram)]
    fn telegram(&self, _user: &User) -> TelegramMessage {
        self.0.clone()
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
    app_with(server, [("TELEGRAM_BOT_TOKEN", "123:default-token")])
}

fn app_with<const N: usize>(server: &MockServer, envs: [(&str, &str); N]) -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(TelegramServiceProvider);
        })
        .with_env("TELEGRAM_API_URL", server.uri())
        .with_envs(envs)
        .create()
}

fn user(route: Route) -> User {
    User { chat: Some(route) }
}

async fn telegram_accepts(server: &MockServer, expected_requests: u64) {
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": true,
            "result": {
                "message_id": 1,
                "date": 1_700_000_000,
                "chat": { "id": 1, "type": "private", "first_name": "Taylor" },
                "text": "sent",
            },
        })))
        .expect(expected_requests)
        .mount(server)
        .await;
}

async fn sent(server: &MockServer) -> Vec<(String, Value)> {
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

async fn send(app: Application, route: Route, message: TelegramMessage) -> laravel::Result<()> {
    let user = user(route);

    app.scope(async || notification::to(&user).send(Deliver(message)).await)
        .await
}

fn telegram_error(error: &laravel::Error) -> &TelegramError {
    error.chain().find_map(|source| source.downcast_ref()).unwrap()
}

#[tokio::test]
async fn sends_the_text_with_its_keyboard_to_the_chat() {
    let server = MockServer::start().await;
    telegram_accepts(&server, 1).await;
    let message = TelegramMessage::new("<b>Deploy finished</b>")
        .html()
        .buttons([
            Button::url("Open", "https://example.com/deploys/42"),
            Button::callback("Roll back", "rollback:42"),
        ])
        .silent()
        .without_link_preview();

    send(app(&server), Route::chat(42), message).await.unwrap();

    assert_eq!(
        sent(&server).await,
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
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": true,
            "result": { "message_id": 1, "date": 1, "chat": { "id": -100, "type": "channel" } },
        })))
        .expect(1)
        .mount(&server)
        .await;

    let route = Route::username("@acme_status").token("456:other-token");
    send(app(&server), route, TelegramMessage::new("Ping")).await.unwrap();

    assert_eq!(
        sent(&server).await[0].1,
        json!({ "chat_id": "@acme_status", "text": "Ping" })
    );
}

#[tokio::test]
async fn queued_messages_reach_telegram_from_the_worker() {
    let server = MockServer::start().await;
    telegram_accepts(&server, 1).await;
    let user = user(Route::chat(7));

    app(&server)
        .scope(async || notification::to(&user).queue(Ping).on_connection("sync").await)
        .await
        .unwrap();

    assert_eq!(sent(&server).await[0].1, json!({ "chat_id": 7, "text": "Ping" }));
}

#[tokio::test]
async fn a_notifiable_without_a_chat_is_skipped() {
    let server = MockServer::start().await;
    telegram_accepts(&server, 0).await;

    app(&server)
        .scope(async || notification::to(&User { chat: None }).send(Ping).await)
        .await
        .unwrap();
}

async fn telegram_refuses(server: &MockServer, status: u16, body: Value) {
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
        .expect(1)
        .mount(server)
        .await;
}

async fn refusal(status: u16, body: Value) -> laravel::Error {
    let server = MockServer::start().await;
    telegram_refuses(&server, status, body).await;

    send(app(&server), Route::chat(1), TelegramMessage::new("Hi"))
        .await
        .unwrap_err()
}

#[tokio::test]
async fn a_refusal_is_rejected_with_telegrams_reason_and_without_the_token() {
    let error = refusal(
        400,
        json!({ "ok": false, "error_code": 400, "description": "Bad Request: chat not found" }),
    )
    .await;

    assert_matches!(
        telegram_error(&error),
        TelegramError::Rejected { reason } if reason == "Bad Request: chat not found"
    );
    let reported = format!("{error:#} {error:?}");
    assert!(!reported.contains("default-token"), "{reported}");
}

#[tokio::test]
async fn a_bot_the_user_blocked_is_rejected() {
    let error = refusal(
        403,
        json!({ "ok": false, "error_code": 403, "description": "Forbidden: bot was blocked by the user" }),
    )
    .await;

    assert_matches!(
        telegram_error(&error),
        TelegramError::Rejected { reason } if reason == "Forbidden: bot was blocked by the user"
    );
}

#[tokio::test]
async fn a_group_that_became_a_supergroup_fails_with_the_new_chat_id() {
    let error = refusal(
        400,
        json!({
            "ok": false,
            "error_code": 400,
            "description": "Bad Request: group chat was upgraded to a supergroup chat",
            "parameters": { "migrate_to_chat_id": -1_001_234_567_890_i64 },
        }),
    )
    .await;

    assert_matches!(
        telegram_error(&error),
        TelegramError::ChatMigrated {
            chat_id: -1_001_234_567_890
        }
    );
}

#[tokio::test]
async fn a_rate_limit_is_a_request_error_that_sending_again_may_fix() {
    let error = refusal(
        429,
        json!({
            "ok": false,
            "error_code": 429,
            "description": "Too Many Requests: retry after 5",
            "parameters": { "retry_after": 5 },
        }),
    )
    .await;

    assert_matches!(telegram_error(&error), TelegramError::Request(_));
    assert!(format!("{error:#}").contains("Retry after 5s"), "{error:#}");
}

#[tokio::test]
async fn an_unreachable_api_is_a_request_error() {
    let server = MockServer::start().await;
    let app = app_with(
        &server,
        [
            ("TELEGRAM_BOT_TOKEN", "123:t"),
            ("TELEGRAM_API_URL", "http://127.0.0.1:1"),
        ],
    );

    let error = send(app, Route::chat(1), TelegramMessage::new("Hi")).await.unwrap_err();

    assert_matches!(telegram_error(&error), TelegramError::Request(_));
}

#[tokio::test]
async fn sending_without_any_bot_token_fails() {
    let server = MockServer::start().await;
    telegram_accepts(&server, 0).await;

    let error = send(app_with(&server, []), Route::chat(1), TelegramMessage::new("Hi"))
        .await
        .unwrap_err();

    assert_matches!(telegram_error(&error), TelegramError::MissingToken);
}

#[tokio::test]
async fn an_api_url_that_is_not_a_url_fails_the_send() {
    let server = MockServer::start().await;
    let app = app_with(
        &server,
        [("TELEGRAM_BOT_TOKEN", "123:t"), ("TELEGRAM_API_URL", "not a url")],
    );

    let error = send(app, Route::chat(1), TelegramMessage::new("Hi")).await.unwrap_err();

    assert_matches!(telegram_error(&error), TelegramError::InvalidApiUrl(_));
}

async fn rejection(message: TelegramMessage) -> Vec<String> {
    let server = MockServer::start().await;
    telegram_accepts(&server, 0).await;

    let error = send(app(&server), Route::chat(1), message).await.unwrap_err();

    match telegram_error(&error) {
        TelegramError::InvalidMessage { problems } => problems.clone(),
        other => panic!("expected an invalid message, got {other:?}"),
    }
}

#[tokio::test]
async fn check_accepts_text_at_the_limit_and_rejects_one_character_more() {
    let server = MockServer::start().await;
    telegram_accepts(&server, 1).await;

    send(app(&server), Route::chat(1), TelegramMessage::new("ş".repeat(4096)))
        .await
        .unwrap();

    assert_eq!(
        rejection(TelegramMessage::new("ş".repeat(4097))).await,
        ["the text has 4097 characters; Telegram allows 4096"]
    );
}

#[tokio::test]
async fn check_rejects_empty_text() {
    assert_eq!(rejection(TelegramMessage::new("  ")).await, ["the text is empty"]);
}

#[tokio::test]
async fn check_rejects_callback_data_over_64_bytes() {
    let message = TelegramMessage::new("Hi").buttons([Button::callback("Go", "x".repeat(65))]);

    assert_eq!(
        rejection(message).await,
        ["button 1 in row 1: the callback data has 65 bytes; Telegram allows 1 to 64"]
    );
}

#[tokio::test]
async fn check_rejects_a_button_url_that_does_not_parse() {
    let message = TelegramMessage::new("Hi").buttons([Button::url("Go", "not a url")]);

    assert_matches!(rejection(message).await.as_slice(), [problem] if problem.starts_with("button 1 in row 1: `not a url` isn't a valid URL"));
}

#[tokio::test]
async fn the_notification_fake_records_the_message() {
    let server = MockServer::start().await;
    telegram_accepts(&server, 0).await;
    let user = user(Route::chat(42));

    app(&server)
        .scope(async || {
            let notifications = notification::fake();
            notification::to(&user).send(Ping).await?;

            notifications.assert_sent_to_where::<Ping>(&user, |sent| {
                sent.message::<Telegram>().is_some_and(|message| message.text == "Ping")
            });
            Ok::<_, laravel::Error>(())
        })
        .await
        .unwrap();
}

#[test]
fn debug_output_hides_every_token() {
    let config = TelegramConfig::from_env(&laravel::config::Env::from_iter([("TELEGRAM_BOT_TOKEN", "123:secret")]));
    let route = Route::chat(1).token("456:secret");

    for output in [
        format!("{config:?}"),
        format!("{route:?}"),
        format!("{:?}", BotToken::new("789:secret")),
    ] {
        assert!(!output.contains("secret"), "{output}");
    }
}

#[test]
fn public_types_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}

    assert_send_sync::<TelegramMessage>();
    assert_send_sync::<Route>();
    assert_send_sync::<TelegramConfig>();
    assert_send_sync::<TelegramError>();
}
