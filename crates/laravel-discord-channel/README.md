# laravel-discord-channel

<a href="https://sanlilab.dev">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-dark.svg">
    <img alt="Made by SanliLab" src="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-light.svg" height="32">
  </picture>
</a>

Community notification channel for [Laravel for Rust](https://github.com/laravel/rust-framework) that sends notifications to Discord through incoming webhooks or as a bot. It wraps [`twilight-http`](https://crates.io/crates/twilight-http) 0.18.

## Installation

```shell
cargo add laravel-discord-channel
```

Register the provider in `src/app.rs`:

```rust,no_run
use laravel::Application;
use laravel_discord_channel::DiscordServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(DiscordServiceProvider);
});
```

Webhook routes need no configuration. Set `DISCORD_BOT_TOKEN` to post as a bot to channels or to users' direct messages, and `DISCORD_WEBHOOK_URL` for `Route::configured()`.

## Example

A notifiable returns where it receives messages, and a notification builds the message with a `#[via(Discord)]` method:

```rust
use laravel::notification;
use laravel::notification::Receives;
use laravel_discord_channel::{Discord, DiscordMessage, Embed, Route};

pub struct Team {
    pub discord_webhook_url: Option<String>,
}

impl Receives<Discord> for Team {
    fn route(&self) -> Option<Route> {
        self.discord_webhook_url.clone().map(Route::webhook)
    }
}

pub struct InvoicePaid {
    pub invoice_id: i64,
}

#[notification]
impl InvoicePaid {
    #[via(Discord)]
    fn discord(&self, _team: &Team) -> DiscordMessage {
        DiscordMessage::new(format!("Invoice #{} is paid.", self.invoice_id))
            .embed(Embed::new().title("Invoice paid").color(0x2E_CC71))
            .username("Billing")
    }
}
```

`Route::channel(id)` posts to a channel as the bot, `Route::user(id)` sends the user a direct message as the bot, and `Route::configured()` posts to `DISCORD_WEBHOOK_URL`. Before anything is sent, the channel rejects messages Discord would refuse, such as content over 2,000 characters or more than 10 embeds, with [`DiscordError::InvalidMessage`]. Neither the bot token nor a webhook's URL ever appears in `Debug` output or in errors.

## Documentation

The guides cover every option, error, and limit. They ship inside the crate, in its `docs/` directory, so the copy in your Cargo registry matches the version in your `Cargo.lock`.

- [Installation and Configuration](https://github.com/sanlilab/laravel-rust-channels/blob/main/crates/laravel-discord-channel/docs/installation.md): variables, webhooks or a bot, and the API proxy.
- [Writing Messages](https://github.com/sanlilab/laravel-rust-channels/blob/main/crates/laravel-discord-channel/docs/sending.md): every message and embed option, mentions, and the limits.
- [Routing Notifications](https://github.com/sanlilab/laravel-rust-channels/blob/main/crates/laravel-discord-channel/docs/routing.md): webhook, channel, direct message, and configured routes.
- [Failures and Errors](https://github.com/sanlilab/laravel-rust-channels/blob/main/crates/laravel-discord-channel/docs/errors.md): each error, Discord's refusals, and queued retries.
- [Testing](https://github.com/sanlilab/laravel-rust-channels/blob/main/crates/laravel-discord-channel/docs/testing.md): the notification fake and a mock Discord API.

## Agent skill

The crate also ships an [Agent Skill](https://agentskills.io) that points coding agents at the guides for your installed version and lists the rules they most often get wrong. Install it into your application with:

```shell
npx skills add sanlilab/laravel-rust-channels --skill laravel-discord-channel
```

## License

MIT
