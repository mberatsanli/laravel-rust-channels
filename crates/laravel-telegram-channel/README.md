# laravel-telegram-channel

Community notification channel for [Laravel for Rust](https://github.com/laravel/rust-framework): send notifications to Telegram chats through a bot. Built on [`teloxide-core`](https://crates.io/crates/teloxide-core) 0.13.0.

## Installation

```shell
cargo add laravel-telegram-channel
```

Register the provider in `src/app.rs`:

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(laravel_telegram_channel::TelegramServiceProvider);
    })
```

## Configuration

| Variable | Means | Default |
| --- | --- | --- |
| `TELEGRAM_BOT_TOKEN` | The bot token from BotFather | None |
| `TELEGRAM_API_URL` | The Bot API's base URL, such as a self-hosted Bot API server | `https://api.telegram.org` |

## Routing

A notifiable returns the chat it receives messages in. A route may carry its own bot token, which replaces `TELEGRAM_BOT_TOKEN`:

```rust
use laravel::notification::Receives;
use laravel_telegram_channel::{Route, Telegram};

impl Receives<Telegram> for User {
    fn route(&self) -> Option<Route> {
        self.telegram_chat_id.map(Route::chat)
    }
}

// Route::username("@acme_status") posts to a public channel.
// Route::chat(id).token("123:other-bot") sends as another bot.
```

## Sending

```rust
use laravel::notification;
use laravel_telegram_channel::{Button, Telegram, TelegramMessage};

#[notification]
impl DeployFinished {
    #[via(Telegram)]
    fn telegram(&self, _user: &User) -> TelegramMessage {
        TelegramMessage::new(format!("<b>Deploy #{}</b> finished.", self.deploy_id))
            .html()
            .buttons([
                Button::url("Open", format!("https://example.com/deploys/{}", self.deploy_id)),
                Button::callback("Roll back", format!("rollback:{}", self.deploy_id)),
            ])
            .silent()
    }
}
```

A method may also return a `String` or `&str` for a plain-text message.

Before anything is sent, the channel rejects text that is empty or longer than 4,096 characters, callback data outside 1 to 64 bytes, and button URLs that don't parse, with a `TelegramError::InvalidMessage`.

## Testing

```rust
let notifications = notification::fake();

notification::to(&user).send(DeployFinished { deploy_id: 42 }).await?;

notifications.assert_sent_to_where::<DeployFinished>(&user, |sent| {
    sent.message::<Telegram>().is_some_and(|message| message.text.contains("#42"))
});
```

## License

MIT
