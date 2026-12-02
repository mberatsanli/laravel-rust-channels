//! Feature tests for the Discord channel against a mock Discord API.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers are not #[test] functions, which clippy's test allowance covers, and a broken fixture should fail loudly"
)]

use std::assert_matches;

use laravel::Application;
use laravel::notification;
use laravel::notification::Receives;
use laravel_discord_channel::{
    BotToken, Discord, DiscordConfig, DiscordError, DiscordMessage, DiscordServiceProvider, Embed, Route, WebhookUrl,
};
use serde_json::{Value, json};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

struct Team {
    discord: Option<Route>,
}

impl Receives<Discord> for Team {
    fn route(&self) -> Option<Route> {
        self.discord.clone()
    }
}

struct Deliver(DiscordMessage);

#[notification]
impl Deliver {
    #[via(Discord)]
    fn discord(&self, _team: &Team) -> DiscordMessage {
        self.0.clone()
    }
}

const WEBHOOK: &str = "https://discord.com/api/webhooks/123/webhook-token";

fn app(server: &MockServer) -> Application {
    app_with(server, [])
}

fn app_with<const N: usize>(server: &MockServer, envs: [(&str, &str); N]) -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(DiscordServiceProvider);
        })
        .with_env("DISCORD_API_PROXY", server.address().to_string())
        .with_env("DISCORD_API_PROXY_HTTP", "true")
        .with_envs(envs)
        .create()
}

async fn discord_answers(server: &MockServer, status: u16, expected_requests: u64) {
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(status).set_body_json(json!({ "id": "1" })))
        .expect(expected_requests)
        .mount(server)
        .await;
}

struct Sent {
    path: String,
    authorization: Option<String>,
    body: Value,
}

async fn sent(server: &MockServer) -> Vec<Sent> {
    server
        .received_requests()
        .await
        .unwrap()
        .into_iter()
        .map(|request| Sent {
            path: request.url.path().to_owned(),
            authorization: request
                .headers
                .get("authorization")
                .map(|value| value.to_str().unwrap().to_owned()),
            body: serde_json::from_slice(&request.body).unwrap(),
        })
        .collect()
}

async fn send(app: Application, route: Route, message: DiscordMessage) -> laravel::Result<()> {
    let team = Team { discord: Some(route) };

    app.scope(async || notification::to(&team).send(Deliver(message)).await)
        .await
}

fn discord_error(error: &laravel::Error) -> &DiscordError {
    error
        .chain()
        .find_map(|source| source.downcast_ref())
        .unwrap_or_else(|| panic!("no DiscordError in {error:?}"))
}

#[tokio::test]
async fn a_webhook_route_executes_the_webhook_with_content_and_embeds() {
    let server = MockServer::start().await;
    discord_answers(&server, 204, 1).await;
    let message = DiscordMessage::new("Deploy finished")
        .embed(
            Embed::new()
                .title("forge-1")
                .url("https://example.com/deploys/42")
                .color(0x0058_65F2)
                .inline_field("Branch", "main")
                .footer("Deployed by Taylor"),
        )
        .username("Deploy Bot");

    send(app(&server), Route::webhook(WEBHOOK), message).await.unwrap();

    let sent = sent(&server).await;
    assert_eq!(sent[0].path, "/api/v10/webhooks/123/webhook-token");
    assert_eq!(sent[0].authorization, None);
    assert_eq!(
        sent[0].body,
        json!({
            "content": "Deploy finished",
            "username": "Deploy Bot",
            "tts": false,
            "embeds": [{
                "type": "rich",
                "title": "forge-1",
                "url": "https://example.com/deploys/42",
                "color": 0x0058_65F2,
                "fields": [{ "name": "Branch", "value": "main", "inline": true }],
                "footer": { "text": "Deployed by Taylor" },
            }],
        })
    );
}

#[tokio::test]
async fn the_configured_route_posts_to_discord_webhook_url() {
    let server = MockServer::start().await;
    discord_answers(&server, 204, 1).await;
    let app = app_with(
        &server,
        [("DISCORD_WEBHOOK_URL", "https://discord.com/api/webhooks/555/configured")],
    );

    send(app, Route::configured(), DiscordMessage::new("Ping"))
        .await
        .unwrap();

    let sent = sent(&server).await;
    assert_eq!(sent[0].path, "/api/v10/webhooks/555/configured");
    assert_eq!(sent[0].body, json!({ "content": "Ping", "embeds": [], "tts": false }));
}

#[tokio::test]
async fn a_channel_route_posts_as_the_bot() {
    let server = MockServer::start().await;
    discord_answers(&server, 200, 1).await;
    let app = app_with(&server, [("DISCORD_BOT_TOKEN", "bot-secret")]);

    send(app, Route::channel(987), DiscordMessage::new("Ping"))
        .await
        .unwrap();

    let sent = sent(&server).await;
    assert_eq!(sent[0].path, "/api/v10/channels/987/messages");
    assert_eq!(sent[0].authorization.as_deref(), Some("Bot bot-secret"));
    assert_eq!(sent[0].body, json!({ "content": "Ping", "embeds": [], "tts": false }));
}

const OPEN_DIRECT_MESSAGE: &str = "/api/v10/users/@me/channels";

async fn discord_replies_at(server: &MockServer, at: &str, status: u16, body: Value, expected_requests: u64) {
    Mock::given(method("POST"))
        .and(path(at))
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
        .expect(expected_requests)
        .mount(server)
        .await;
}

fn direct_message_channel(id: &str) -> Value {
    json!({
        "id": id,
        "type": 1,
        "last_message_id": null,
        "recipients": [{ "id": "42", "username": "taylor", "discriminator": "0", "avatar": null }],
    })
}

async fn send_as_the_bot(server: &MockServer, route: Route) -> laravel::Result<()> {
    let app = app_with(server, [("DISCORD_BOT_TOKEN", "bot-secret")]);

    send(app, route, DiscordMessage::new("Ping")).await
}

#[tokio::test]
async fn a_user_route_opens_a_direct_message_and_posts_to_it_as_the_bot() {
    let server = MockServer::start().await;
    discord_replies_at(&server, OPEN_DIRECT_MESSAGE, 200, direct_message_channel("555"), 1).await;
    discord_replies_at(&server, "/api/v10/channels/555/messages", 200, json!({ "id": "1" }), 1).await;

    send_as_the_bot(&server, Route::user(42)).await.unwrap();

    let sent = sent(&server).await;
    assert_eq!(sent[0].path, OPEN_DIRECT_MESSAGE);
    assert_eq!(sent[0].authorization.as_deref(), Some("Bot bot-secret"));
    assert_eq!(sent[0].body, json!({ "recipient_id": "42" }));
    assert_eq!(sent[1].path, "/api/v10/channels/555/messages");
    assert_eq!(sent[1].authorization.as_deref(), Some("Bot bot-secret"));
    assert_eq!(sent[1].body, json!({ "content": "Ping", "embeds": [], "tts": false }));
}

#[tokio::test]
async fn a_user_who_does_not_accept_direct_messages_from_the_bot_is_rejected_without_revealing_the_token() {
    let server = MockServer::start().await;
    discord_replies_at(&server, OPEN_DIRECT_MESSAGE, 200, direct_message_channel("555"), 1).await;
    discord_replies_at(
        &server,
        "/api/v10/channels/555/messages",
        403,
        json!({ "message": "Cannot send messages to this user", "code": 50007 }),
        1,
    )
    .await;

    let error = send_as_the_bot(&server, Route::user(42)).await.unwrap_err();

    assert_matches!(
        discord_error(&error),
        DiscordError::Rejected {
            status: 403,
            code: Some(50007),
            ..
        }
    );
    let reported = format!("{error:#} {error:?}");
    assert!(reported.contains("Cannot send messages to this user"), "{reported}");
    assert!(!reported.contains("bot-secret"), "{reported}");
}

#[tokio::test]
async fn a_direct_message_discord_refuses_to_open_is_rejected_and_nothing_is_posted() {
    let server = MockServer::start().await;
    discord_replies_at(
        &server,
        OPEN_DIRECT_MESSAGE,
        400,
        json!({ "message": "Invalid Recipient(s)", "code": 50033 }),
        1,
    )
    .await;

    let error = send_as_the_bot(&server, Route::user(42)).await.unwrap_err();

    assert_matches!(
        discord_error(&error),
        DiscordError::Rejected {
            status: 400,
            code: Some(50033),
            ..
        }
    );
    assert_eq!(sent(&server).await.len(), 1);
}

#[tokio::test]
async fn an_unreadable_direct_message_reply_is_a_request_error_and_nothing_is_posted() {
    let server = MockServer::start().await;
    discord_replies_at(&server, OPEN_DIRECT_MESSAGE, 200, json!({ "message": "ok" }), 1).await;

    let error = send_as_the_bot(&server, Route::user(42)).await.unwrap_err();

    assert_matches!(discord_error(&error), DiscordError::Request(_));
    assert_eq!(sent(&server).await.len(), 1);
}

#[tokio::test]
async fn queued_messages_reach_discord_from_the_worker() {
    let server = MockServer::start().await;
    discord_answers(&server, 204, 1).await;
    let team = Team {
        discord: Some(Route::webhook(WEBHOOK)),
    };

    app(&server)
        .scope(async || {
            notification::to(&team)
                .queue(Deliver(DiscordMessage::new("Ping")))
                .on_connection("sync")
                .await
        })
        .await
        .unwrap();
}

async fn discord_refuses(server: &MockServer, status: u16, body: Value, expected_requests: u64) {
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
        .expect(expected_requests)
        .mount(server)
        .await;
}

async fn refusal(route: Route, status: u16, body: Value) -> laravel::Error {
    let server = MockServer::start().await;
    discord_refuses(&server, status, body, 1).await;
    let app = app_with(&server, [("DISCORD_BOT_TOKEN", "bot-secret")]);

    send(app, route, DiscordMessage::new("Ping")).await.unwrap_err()
}

#[tokio::test]
async fn a_deleted_webhook_is_rejected_without_revealing_the_webhook_token() {
    let error = refusal(
        Route::webhook(WEBHOOK),
        404,
        json!({ "message": "Unknown Webhook", "code": 10015 }),
    )
    .await;

    assert_matches!(
        discord_error(&error),
        DiscordError::Rejected {
            status: 404,
            code: Some(10015),
            ..
        }
    );
    let reported = format!("{error:#} {error:?}");
    assert!(reported.contains("Unknown Webhook"), "{reported}");
    assert!(!reported.contains("webhook-token"), "{reported}");
}

#[tokio::test]
async fn a_deleted_channel_is_rejected() {
    let error = refusal(
        Route::channel(987),
        404,
        json!({ "message": "Unknown Channel", "code": 10003 }),
    )
    .await;

    assert_matches!(
        discord_error(&error),
        DiscordError::Rejected {
            status: 404,
            code: Some(10003),
            ..
        }
    );
}

#[tokio::test]
async fn a_channel_the_bot_cannot_see_is_rejected() {
    let error = refusal(
        Route::channel(987),
        403,
        json!({ "message": "Missing Access", "code": 50001 }),
    )
    .await;

    assert_matches!(
        discord_error(&error),
        DiscordError::Rejected {
            status: 403,
            code: Some(50001),
            ..
        }
    );
}

#[tokio::test]
async fn a_field_discord_refuses_is_rejected() {
    let error = refusal(
        Route::webhook(WEBHOOK),
        400,
        json!({
            "message": "Invalid Form Body",
            "code": 50035,
            "errors": { "embeds": { "0": { "url": { "_errors": [{ "code": "URL_TYPE_INVALID_URL", "message": "Not a well formed URL." }] } } } },
        }),
    )
    .await;

    assert_matches!(
        discord_error(&error),
        DiscordError::Rejected {
            status: 400,
            code: Some(50035),
            ..
        }
    );
    assert!(format!("{error:#}").contains("Not a well formed URL."), "{error:#}");
}

#[tokio::test]
async fn a_revoked_bot_token_is_rejected_and_not_sent_again() {
    let server = MockServer::start().await;
    discord_refuses(&server, 401, json!({ "message": "401: Unauthorized", "code": 0 }), 1).await;
    let app = app_with(&server, [("DISCORD_BOT_TOKEN", "bot-secret")]);
    let team = Team {
        discord: Some(Route::channel(987)),
    };

    let errors = app
        .scope(async || {
            let first = notification::to(&team).send(Deliver(DiscordMessage::new("Ping"))).await;
            let second = notification::to(&team).send(Deliver(DiscordMessage::new("Ping"))).await;
            [first.unwrap_err(), second.unwrap_err()]
        })
        .await;

    for error in &errors {
        assert_matches!(discord_error(error), DiscordError::Rejected { status: 401, .. });
    }
}

#[tokio::test]
async fn a_timeout_or_a_server_error_is_a_request_error_that_sending_again_may_fix() {
    for (status, message) in [(408, "408: Request Timeout"), (502, "502: Bad Gateway")] {
        let error = refusal(
            Route::webhook(WEBHOOK),
            status,
            json!({ "message": message, "code": 0 }),
        )
        .await;

        assert_matches!(discord_error(&error), DiscordError::Request(_), "HTTP {status}");
    }
}

#[tokio::test]
async fn a_channel_route_without_a_bot_token_fails() {
    let server = MockServer::start().await;
    discord_answers(&server, 200, 0).await;

    let error = send(app(&server), Route::channel(987), DiscordMessage::new("Ping"))
        .await
        .unwrap_err();

    assert_matches!(discord_error(&error), DiscordError::MissingBotToken);
}

#[tokio::test]
async fn a_channel_id_of_zero_fails() {
    let server = MockServer::start().await;
    discord_answers(&server, 200, 0).await;
    let app = app_with(&server, [("DISCORD_BOT_TOKEN", "bot-secret")]);

    let error = send(app, Route::channel(0), DiscordMessage::new("Ping"))
        .await
        .unwrap_err();

    assert_matches!(discord_error(&error), DiscordError::InvalidChannelId);
}

#[tokio::test]
async fn a_user_route_without_a_bot_token_fails() {
    let server = MockServer::start().await;
    discord_answers(&server, 200, 0).await;

    let error = send(app(&server), Route::user(42), DiscordMessage::new("Ping"))
        .await
        .unwrap_err();

    assert_matches!(discord_error(&error), DiscordError::MissingBotToken);
}

#[tokio::test]
async fn a_user_id_of_zero_fails() {
    let server = MockServer::start().await;
    discord_answers(&server, 200, 0).await;

    let error = send_as_the_bot(&server, Route::user(0)).await.unwrap_err();

    assert_matches!(discord_error(&error), DiscordError::InvalidUserId);
}

#[tokio::test]
async fn the_configured_route_without_discord_webhook_url_fails() {
    let server = MockServer::start().await;
    discord_answers(&server, 204, 0).await;

    let error = send(app(&server), Route::configured(), DiscordMessage::new("Ping"))
        .await
        .unwrap_err();

    assert_matches!(discord_error(&error), DiscordError::MissingWebhookUrl);
}

#[tokio::test]
async fn a_webhook_url_without_an_id_and_token_fails() {
    let server = MockServer::start().await;
    discord_answers(&server, 204, 0).await;

    let error = send(
        app(&server),
        Route::webhook("https://discord.com/api/channels/1"),
        DiscordMessage::new("Ping"),
    )
    .await
    .unwrap_err();

    assert_matches!(discord_error(&error), DiscordError::InvalidWebhookUrl);
}

async fn rejection(message: DiscordMessage) -> Vec<String> {
    let server = MockServer::start().await;
    discord_answers(&server, 204, 0).await;

    let error = send(app(&server), Route::webhook(WEBHOOK), message).await.unwrap_err();

    match discord_error(&error) {
        DiscordError::InvalidMessage { problems } => problems.clone(),
        other => panic!("expected an invalid message, got {other:?}"),
    }
}

#[tokio::test]
async fn check_rejects_content_over_2000_characters() {
    assert_eq!(
        rejection(DiscordMessage::new("x".repeat(2001))).await,
        ["the message: content has 2001 characters; Discord allows 2000"]
    );
}

#[tokio::test]
async fn check_rejects_a_message_with_nothing_to_show() {
    assert_eq!(
        rejection(DiscordMessage::new(" ")).await,
        ["the message: has no content and no embeds"]
    );
}

#[tokio::test]
async fn check_rejects_more_than_ten_embeds() {
    let message = DiscordMessage::embeds((0..11).map(|_| Embed::new().title("x")));

    assert_eq!(
        rejection(message).await,
        ["the message: has 11 embeds; Discord allows 10"]
    );
}

#[tokio::test]
async fn check_rejects_a_title_over_256_characters() {
    let message = DiscordMessage::embeds([Embed::new().title("x".repeat(257))]);

    assert_eq!(
        rejection(message).await,
        ["embed 1: title has 257 characters; Discord allows 256"]
    );
}

#[tokio::test]
async fn check_rejects_more_than_25_fields() {
    let embed = (0..26).fold(Embed::new(), |embed, _| embed.field("a", "b"));

    assert_eq!(
        rejection(DiscordMessage::embeds([embed])).await,
        ["embed 1: has 26 fields; Discord allows 25"]
    );
}

#[tokio::test]
async fn check_rejects_a_field_value_over_1024_characters() {
    let message = DiscordMessage::embeds([Embed::new().field("Name", "x".repeat(1025))]);

    assert_eq!(
        rejection(message).await,
        ["embed 1 field 1: value has 1025 characters; Discord allows 1024"]
    );
}

#[tokio::test]
async fn check_rejects_more_than_6000_embed_characters_in_all() {
    let half = Embed::new().description("x".repeat(3001));

    assert_eq!(
        rejection(DiscordMessage::embeds([half.clone(), half])).await,
        ["the message: embeds have 6002 characters in all; Discord allows 6000"]
    );
}

#[test]
fn debug_output_hides_the_token_and_webhook_urls() {
    let config = DiscordConfig::from_env(&laravel::config::Env::from_iter([
        ("DISCORD_BOT_TOKEN", "secret-token"),
        ("DISCORD_WEBHOOK_URL", "https://discord.com/api/webhooks/1/secret-hook"),
    ]));

    for output in [
        format!("{config:?}"),
        format!("{:?}", Route::webhook("https://discord.com/api/webhooks/1/secret-hook")),
        format!("{:?}", BotToken::new("secret-token")),
        format!(
            "{:?}",
            WebhookUrl::new("https://discord.com/api/webhooks/1/secret-hook")
        ),
    ] {
        assert!(!output.contains("secret"), "{output}");
    }
}

#[test]
fn public_types_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}

    assert_send_sync::<DiscordMessage>();
    assert_send_sync::<Route>();
    assert_send_sync::<DiscordConfig>();
    assert_send_sync::<DiscordError>();
}
