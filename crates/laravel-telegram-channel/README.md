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

Then set `TELEGRAM_BOT_TOKEN` to the token `@BotFather` gave your bot.

## Example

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
            .buttons([Button::url("Open", format!("https://example.com/deploys/{}", self.deploy_id))])
            .silent()
    }
}
```

Before anything is sent, the channel rejects messages Telegram would refuse, such as text over 4,096 characters or callback data over 64 bytes, with [`TelegramError::InvalidMessage`]. The bot token never appears in `Debug` output or in errors.

## Documentation

The guides cover every option, error, and limit. They ship inside the crate, in its `docs/` directory, so the copy in your Cargo registry matches the version in your `Cargo.lock`.

- [Installation and Configuration](https://github.com/sanlilab/laravel-rust-channels/blob/main/crates/laravel-telegram-channel/docs/installation.md): variables, creating a bot, and a self-hosted Bot API server.
- [Writing Messages](https://github.com/sanlilab/laravel-rust-channels/blob/main/crates/laravel-telegram-channel/docs/sending.md): every message option, HTML and `MarkdownV2` with escaping, inline keyboards, and the limits.
- [Routing Notifications](https://github.com/sanlilab/laravel-rust-channels/blob/main/crates/laravel-telegram-channel/docs/routing.md): chat IDs, usernames, per-route bot tokens, and finding a chat ID.
- [Failures and Errors](https://github.com/sanlilab/laravel-rust-channels/blob/main/crates/laravel-telegram-channel/docs/errors.md): each error, Telegram's refusals, and queued retries.
- [Testing](https://github.com/sanlilab/laravel-rust-channels/blob/main/crates/laravel-telegram-channel/docs/testing.md): the notification fake and a mock Bot API.

## Agent skill

The crate also ships an [Agent Skill](https://agentskills.io) that points coding agents at the guides for your installed version and lists the rules they most often get wrong. Install it into your application with:

```shell
npx skills add sanlilab/laravel-rust-channels --skill laravel-telegram-channel
```

## License

MIT
