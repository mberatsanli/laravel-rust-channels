# Testing

- [Introduction](#introduction)
- [Faking notifications](#faking-notifications)
    - [Inspecting the message](#inspecting-the-message)
    - [Invalid messages fail under the fake](#invalid-messages-fail-under-the-fake)
- [Faking Discord](#faking-discord)

<a name="introduction"></a>
## Introduction

Most tests should check that your code sent a notification with the right message, not that Discord delivered it. The framework's `notification::fake()` records notifications instead of sending them, and you inspect the `DiscordMessage` each one built. To test the request the channel makes, point `DISCORD_API_PROXY` at a local mock server instead.

The examples use the `Team` and `InvoicePaid` items from [Writing Messages](sending.md). The framework's `testing.md` and `notifications.md` guides cover the rest of the test setup.

<a name="faking-notifications"></a>
## Faking notifications

Call `notification::fake()` before the code that sends, then assert on what it recorded. `message::<Discord>()` returns the message built for the notifiable, or `None` when the notification skipped Discord for it:

```rust
use laravel::notification;
use laravel::testing::prelude::*;
use laravel_discord_channel::Discord;

#[laravel::test]
async fn paying_an_invoice_notifies_the_team(_app: Application) -> laravel::Result<()> {
    let team = Team {
        discord_webhook_url: Some("https://discord.com/api/webhooks/1/token".to_owned()),
    };
    let notifications = notification::fake();

    notification::to(&team)
        .send(InvoicePaid { invoice_id: 42, amount: "$1,200.00".to_owned() })
        .await?;

    notifications.assert_sent_to_where::<InvoicePaid>(&team, |sent| {
        sent.message::<Discord>()
            .is_some_and(|message| message.content.as_deref() == Some("Invoice #42 is paid."))
    });

    Ok(())
}
```

The test takes an `Application` argument even though it doesn't use it, so it runs inside the application, where `notification::fake()` and `send` work.

The fake records queued notifications too, so the same assertions work when your code calls `queue`. `sent.queued()` tells you which it was. A notifiable whose `route` returns `None` gets no Discord message: `message::<Discord>()` is `None` for it, and if no channel reached it, `notifications.assert_not_sent_to::<InvoicePaid>(&team)` passes.

<a name="inspecting-the-message"></a>
### Inspecting the message

`DiscordMessage`'s fields are public: `content`, `embeds`, `username`, `avatar_url`, and `tts`. So are each `Embed`'s (`title`, `description`, `url`, `color`, `author`, `fields`, `image_url`, `thumbnail_url`, `footer`) and each field's (`name`, `value`, `inline`):

```rust
use laravel::notification;
use laravel::testing::prelude::*;
use laravel_discord_channel::Discord;

#[laravel::test]
async fn the_embed_shows_the_amount(_app: Application) -> laravel::Result<()> {
    let team = Team {
        discord_webhook_url: Some("https://discord.com/api/webhooks/1/token".to_owned()),
    };
    let notifications = notification::fake();

    notification::to(&team)
        .send(InvoicePaid { invoice_id: 42, amount: "$1,200.00".to_owned() })
        .await?;

    notifications.assert_sent_to_where::<InvoicePaid>(&team, |sent| {
        sent.message::<Discord>().is_some_and(|message| {
            message.embeds[0].fields[0].name == "Amount" && message.embeds[0].fields[0].value == "$1,200.00"
        })
    });

    Ok(())
}
```

<a name="invalid-messages-fail-under-the-fake"></a>
### Invalid messages fail under the fake

The fake builds every message as a real send does, and runs the channel's [checks](sending.md#limits-checked-before-sending). A notification that builds content over 2,000 characters, or an embed field with an empty value, fails `send` with `DiscordError::InvalidMessage` in your test, the same as in production. Test with realistic data, such as a long invoice description, so the checks see what production will send.

<a name="faking-discord"></a>
## Faking Discord

The channel sends through its own HTTP client, not the framework's, so `client::fake()` doesn't see its requests. To test the request itself, run a mock HTTP server such as [`wiremock`](https://crates.io/crates/wiremock) (a dev-dependency), and point `DISCORD_API_PROXY` at its address with `DISCORD_API_PROXY_HTTP=true`. Discord answers a webhook with `204 No Content`:

```rust
use laravel::notification;
use laravel::testing::prelude::*;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[laravel::test]
async fn the_invoice_message_reaches_the_webhook() -> laravel::Result<()> {
    let discord = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v10/webhooks/123/webhook-token"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&discord)
        .await;
    let app = app::testing::configure()
        .with_env("DISCORD_API_PROXY", discord.address().to_string())
        .with_env("DISCORD_API_PROXY_HTTP", "true")
        .create();
    let team = Team {
        discord_webhook_url: Some("https://discord.com/api/webhooks/123/webhook-token".to_owned()),
    };

    app.scope(async || {
        notification::to(&team)
            .send(InvoicePaid { invoice_id: 42, amount: "$1,200.00".to_owned() })
            .await
    })
    .await
}
```

`DISCORD_API_PROXY` takes a host and port, not a URL, so pass `discord.address()` rather than `discord.uri()`. This test builds its own application, because the mock server's address is known only once the server starts, so it takes no `Application` argument and runs the send inside `app.scope`. The mock server checks the expected request count when it's dropped. [What the channel sends](sending.md#what-the-channel-sends) shows the request body to match against.

A [user route](routing.md#direct-messages) makes two requests, so mock both. Answer `POST /api/v10/users/@me/channels` with a direct message channel, such as `{"id": "555", "type": 1}`, and the channel then posts the message to `/api/v10/channels/555/messages`.
