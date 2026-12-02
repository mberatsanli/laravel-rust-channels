# Testing

- [Introduction](#introduction)
- [Faking notifications](#faking-notifications)
    - [Inspecting the message](#inspecting-the-message)
    - [Invalid messages fail under the fake](#invalid-messages-fail-under-the-fake)
- [Faking the Bot API](#faking-the-bot-api)

<a name="introduction"></a>
## Introduction

Most tests should check that your code sent a notification with the right message, not that Telegram delivered it. The framework's `notification::fake()` records notifications instead of sending them, and you inspect the `TelegramMessage` each one built. To test the request the channel makes, point `TELEGRAM_API_URL` at a local mock server instead.

The examples use the `User` and `DeployFinished` items from [Writing Messages](sending.md). The framework's `testing.md` and `notifications.md` guides cover the rest of the test setup.

<a name="faking-notifications"></a>
## Faking notifications

Call `notification::fake()` before the code that sends, then assert on what it recorded. `message::<Telegram>()` returns the message built for the notifiable, or `None` when the notification skipped Telegram for it:

```rust
use laravel::notification;
use laravel::testing::prelude::*;
use laravel_telegram_channel::Telegram;

#[laravel::test]
async fn finishing_a_deploy_notifies_the_user(_app: Application) -> laravel::Result<()> {
    let user = User { telegram_chat_id: Some(123_456_789) };
    let notifications = notification::fake();

    notification::to(&user).send(DeployFinished { deploy_id: 42 }).await?;

    notifications.assert_sent_to_where::<DeployFinished>(&user, |sent| {
        sent.message::<Telegram>().is_some_and(|message| message.text.contains("#42"))
    });

    Ok(())
}
```

The test takes an `Application` argument even though it doesn't use it, so it runs inside the application, where `notification::fake()` and `send` work.

The fake records queued notifications too, so the same assertions work when your code calls `queue`. `sent.queued()` tells you which it was. A notifiable whose `route` returns `None` gets no Telegram message: `message::<Telegram>()` is `None` for it, and if no channel reached it, `notifications.assert_not_sent_to::<DeployFinished>(&user)` passes.

<a name="inspecting-the-message"></a>
### Inspecting the message

`TelegramMessage`'s fields are public, so a predicate can read any option: `text`, `parse_mode`, `keyboard`, `silent`, `protected`, and `link_preview`. Each button in `keyboard` has a `text` and an `action`:

```rust
use laravel::notification;
use laravel::testing::prelude::*;
use laravel_telegram_channel::{ButtonAction, ParseMode, Telegram};

#[laravel::test]
async fn the_message_links_to_the_deploy(_app: Application) -> laravel::Result<()> {
    let user = User { telegram_chat_id: Some(123_456_789) };
    let notifications = notification::fake();

    notification::to(&user).send(DeployFinished { deploy_id: 42 }).await?;

    notifications.assert_sent_to_where::<DeployFinished>(&user, |sent| {
        sent.message::<Telegram>().is_some_and(|message| {
            message.parse_mode == Some(ParseMode::Html)
                && message.keyboard[0][0].action
                    == ButtonAction::Url("https://example.com/deploys/42".to_owned())
        })
    });

    Ok(())
}
```

<a name="invalid-messages-fail-under-the-fake"></a>
### Invalid messages fail under the fake

The fake builds every message as a real send does, and runs the channel's [checks](sending.md#limits-checked-before-sending). A notification that builds text over 4,096 characters, or a callback button with more than 64 bytes of data, fails `send` with `TelegramError::InvalidMessage` in your test, the same as in production. Telegram's own parsing of HTML or MarkdownV2 doesn't run under the fake, so test your escaping function directly.

<a name="faking-the-bot-api"></a>
## Faking the Bot API

The channel sends through its own HTTP client, not the framework's, so `client::fake()` doesn't see its requests. To test the request itself, run a mock HTTP server such as [`wiremock`](https://crates.io/crates/wiremock) (a dev-dependency) and point `TELEGRAM_API_URL` at it. Telegram's reply to `sendMessage` must contain a message for the channel to accept it:

```rust
use laravel::notification;
use laravel::testing::prelude::*;
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[laravel::test]
async fn the_deploy_message_reaches_the_bot_api() -> laravel::Result<()> {
    let telegram = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/bot123:test-token/SendMessage"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": true,
            "result": {
                "message_id": 1,
                "date": 1_700_000_000,
                "chat": { "id": 123_456_789, "type": "private", "first_name": "Taylor" },
                "text": "Deploy #42 finished.",
            },
        })))
        .expect(1)
        .mount(&telegram)
        .await;
    let app = app::testing::configure()
        .with_env("TELEGRAM_API_URL", telegram.uri())
        .with_env("TELEGRAM_BOT_TOKEN", "123:test-token")
        .create();
    let user = User { telegram_chat_id: Some(123_456_789) };

    app.scope(async || notification::to(&user).send(DeployFinished { deploy_id: 42 }).await)
        .await
}
```

This test builds its own application, because the mock server's address is known only once the server starts, so it takes no `Application` argument and runs the send inside `app.scope`. The mock server checks the expected request count when it's dropped. [What the channel sends](sending.md#what-the-channel-sends) shows the request body to match against.
