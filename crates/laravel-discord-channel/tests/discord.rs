//! Feature tests for the Discord channel against a mock Discord API.
#![expect(
    clippy::unwrap_used,
    reason = "a test should fail loudly when a fixture or request is broken"
)]

use laravel::Application;
use laravel::notification;
use laravel::notification::Receives;
use laravel_discord_channel::{Discord, DiscordMessage, DiscordServiceProvider, Embed, Route};
use serde_json::{Value, json};
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

struct Team {
    discord: Option<Route>,
}

impl Receives<Discord> for Team {
    fn route(&self) -> Option<Route> {
        self.discord.clone()
    }
}

struct Send(DiscordMessage);

#[notification]
impl Send {
    #[via(Discord)]
    fn discord(&self, _team: &Team) -> DiscordMessage {
        self.0.clone()
    }
}

fn app(server: &MockServer, bot_token: Option<&str>) -> Application {
    let mut envs = vec![
        ("DISCORD_API_PROXY", server.address().to_string()),
        ("DISCORD_API_PROXY_HTTP", "true".to_owned()),
        (
            "DISCORD_WEBHOOK_URL",
            "https://discord.com/api/webhooks/555/configured-token".to_owned(),
        ),
    ];
    if let Some(token) = bot_token {
        envs.push(("DISCORD_BOT_TOKEN", token.to_owned()));
    }

    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(DiscordServiceProvider);
        })
        .with_envs(envs)
        .create()
}

async fn server(status: u16) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(status).set_body_json(json!({ "id": "1" })))
        .mount(&server)
        .await;

    server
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
    app.scope(async || notification::to(&team).send(Send(message)).await)
        .await
}

fn deploy() -> DiscordMessage {
    DiscordMessage::new("Deploy finished")
        .embed(
            Embed::new()
                .title("forge-1")
                .url("https://example.com/deploys/42")
                .color(0x0058_65F2)
                .inline_field("Branch", "main")
                .footer("Deployed by Taylor"),
        )
        .username("Deploy Bot")
}

#[tokio::test]
async fn webhook_routes_execute_the_webhook_with_content_and_embeds() {
    let server = server(204).await;

    send(
        app(&server, None),
        Route::webhook("https://discord.com/api/webhooks/123/webhook-token"),
        deploy(),
    )
    .await
    .unwrap();

    let sent = sent(&server).await;
    assert_eq!(sent.len(), 1);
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
async fn the_configured_route_uses_discord_webhook_url() {
    let server = server(204).await;

    send(app(&server, None), Route::configured(), DiscordMessage::new("Ping"))
        .await
        .unwrap();

    let sent = sent(&server).await;
    assert_eq!(sent[0].path, "/api/v10/webhooks/555/configured-token");
    assert_eq!(sent[0].body, json!({ "content": "Ping", "embeds": [], "tts": false }));
}

#[tokio::test]
async fn channel_routes_post_as_the_bot() {
    let server = server(200).await;

    send(
        app(&server, Some("bot-secret")),
        Route::channel(987),
        DiscordMessage::new("Ping"),
    )
    .await
    .unwrap();

    let sent = sent(&server).await;
    assert_eq!(sent[0].path, "/api/v10/channels/987/messages");
    assert_eq!(sent[0].authorization.as_deref(), Some("Bot bot-secret"));
    assert_eq!(sent[0].body, json!({ "content": "Ping", "embeds": [], "tts": false }));
}

#[tokio::test]
async fn channel_routes_need_a_bot_token() {
    let server = server(200).await;

    let error = send(app(&server, None), Route::channel(987), DiscordMessage::new("Ping"))
        .await
        .unwrap_err()
        .to_string();

    assert!(error.contains("`DISCORD_BOT_TOKEN` isn't set"), "{error}");
    assert!(sent(&server).await.is_empty());
}

#[tokio::test]
async fn discord_errors_fail_the_send_without_the_webhook_token() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({ "message": "Unknown Webhook", "code": 10015 })))
        .mount(&server)
        .await;

    let error = send(
        app(&server, None),
        Route::webhook("https://discord.com/api/webhooks/123/webhook-token"),
        DiscordMessage::new("Ping"),
    )
    .await
    .unwrap_err();
    let error = format!("{error:?} {error}");

    assert!(error.contains("Unknown Webhook"), "{error}");
    assert!(!error.contains("webhook-token"), "{error}");
}

async fn rejection(message: DiscordMessage) -> String {
    let server = server(204).await;

    let error = send(app(&server, None), Route::configured(), message)
        .await
        .unwrap_err()
        .to_string();
    assert!(sent(&server).await.is_empty(), "nothing reaches Discord");

    error
}

#[tokio::test]
async fn check_rejects_messages_discord_would_refuse() {
    let error = rejection(DiscordMessage::new("x".repeat(2001))).await;
    assert!(
        error.contains("the message: content has 2001 characters; Discord allows 2000"),
        "{error}"
    );

    let error = rejection(DiscordMessage::new(" ")).await;
    assert!(error.contains("has no content and no embeds"), "{error}");

    let error = rejection(DiscordMessage::embeds((0..11).map(|_| Embed::new().title("x")))).await;
    assert!(error.contains("has 11 embeds; Discord allows 10"), "{error}");

    let error = rejection(DiscordMessage::embeds([Embed::new().title("x".repeat(257))])).await;
    assert!(
        error.contains("embed 1: title has 257 characters; Discord allows 256"),
        "{error}"
    );

    let fields = (0..26).fold(Embed::new(), |embed, _| embed.field("a", "b"));
    let error = rejection(DiscordMessage::embeds([fields])).await;
    assert!(error.contains("embed 1: has 26 fields; Discord allows 25"), "{error}");

    let error = rejection(DiscordMessage::embeds([Embed::new().field("Name", "x".repeat(1025))])).await;
    assert!(
        error.contains("embed 1 field 1: value has 1025 characters; Discord allows 1024"),
        "{error}"
    );

    let big = Embed::new().description("x".repeat(4000));
    let error = rejection(DiscordMessage::embeds([big.clone(), big])).await;
    assert!(
        error.contains("embeds have 8000 characters in all; Discord allows 6000"),
        "{error}"
    );
}

#[tokio::test]
async fn queued_messages_reach_discord_from_the_worker() {
    let server = server(204).await;
    let team = Team {
        discord: Some(Route::configured()),
    };

    app(&server, None)
        .scope(async || {
            notification::to(&team)
                .queue(Send(DiscordMessage::new("Ping")))
                .on_connection("sync")
                .await
                .unwrap();
        })
        .await;

    assert_eq!(sent(&server).await.len(), 1);
}
