# laravel-telegram-channel

<a href="https://sanlilab.dev">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-dark.svg">
    <img alt="Made by SanliLab" src="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-light.svg" height="32">
  </picture>
</a>

Community notification channel for [Laravel for Rust](https://github.com/laravel/rust-framework) that sends notifications to Telegram chats through a bot. It wraps [`teloxide-core`](https://crates.io/crates/teloxide-core) 0.13.

## Installation

```shell
cargo add laravel-telegram-channel
```

Register the provider in `src/app.rs`:

```rust,no_run
use laravel::Application;
use laravel_telegram_channel::TelegramServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(TelegramServiceProvider);
});
```

## Configuration

| Variable | Means | Default |
| --- | --- | --- |
| `TELEGRAM_BOT_TOKEN` | The bot token from `BotFather` | None |
| `TELEGRAM_API_URL` | The Bot API's base URL, such as a self-hosted Bot API server | `https://api.telegram.org` |

## Sending

A notifiable returns the chat it receives messages in, and a notification builds the message with a `#[via(Telegram)]` method:

```rust
use laravel::notification;
use laravel::notification::Receives;
use laravel_telegram_channel::{Button, Route, Telegram, TelegramMessage};

pub struct User {
    pub telegram_chat_id: Option<i64>,
}

impl Receives<Telegram> for User {
    fn route(&self) -> Option<Route> {
        self.telegram_chat_id.map(Route::chat)
    }
}

pub struct DeployFinished {
    pub deploy_id: i64,
}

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

`Route::username("@acme_status")` posts to a public channel, and `Route::chat(id).token("123:other")` sends as another bot. A `#[via(Telegram)]` method may also return a `String` for a plain-text message.

Before anything is sent, the channel rejects text that is empty or longer than 4,096 characters, callback data outside 1 to 64 bytes, and button URLs that don't parse, with [`TelegramError::InvalidMessage`]. The bot token never appears in `Debug` output or in errors.

## Testing

The framework's notification fake records the message instead of sending it:

```rust
# use laravel::notification;
# use laravel::notification::Receives;
# use laravel_telegram_channel::{Route, Telegram, TelegramMessage};
# pub struct User { pub telegram_chat_id: Option<i64> }
# impl Receives<Telegram> for User {
#     fn route(&self) -> Option<Route> { self.telegram_chat_id.map(Route::chat) }
# }
# pub struct DeployFinished { pub deploy_id: i64 }
# #[notification]
# impl DeployFinished {
#     #[via(Telegram)]
#     fn telegram(&self, _user: &User) -> TelegramMessage { TelegramMessage::new("Deploy #42 finished.") }
# }
async fn finishing_a_deploy_notifies_the_user(user: &User) -> laravel::Result<()> {
    let notifications = notification::fake();

    notification::to(user).send(DeployFinished { deploy_id: 42 }).await?;

    notifications.assert_sent_to_where::<DeployFinished>(user, |sent| {
        sent.message::<Telegram>().is_some_and(|message| message.text.contains("#42"))
    });
    Ok(())
}
```

## License

MIT
