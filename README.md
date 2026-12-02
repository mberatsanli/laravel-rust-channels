# laravel-rust-channels

Community notification channels for [Laravel for Rust](https://github.com/laravel/rust-framework) (`laravel-rust` 0.1.4). Each channel is its own crate with a service provider, an env-backed config section, a typed message builder, a route type for your notifiables, and a `check` hook that rejects messages the provider would refuse before anything is sent.

Every crate wraps a popular, maintained Rust client instead of reimplementing the provider's API.

| Crate | Sends to | Wraps | Downloads (crates.io, 2 Dec 2026) |
| --- | --- | --- | --- |
| [`laravel-telegram-channel`](crates/laravel-telegram-channel) | Telegram chats, through a bot | [`teloxide-core`](https://crates.io/crates/teloxide-core) 0.13.0 | 2.48M |
| [`laravel-discord-channel`](crates/laravel-discord-channel) | Discord webhooks and channels | [`twilight-http`](https://crates.io/crates/twilight-http) 0.18.0 + [`twilight-model`](https://crates.io/crates/twilight-model) 0.18.0 | 4.17M / 4.52M |
| [`laravel-fcm-channel`](crates/laravel-fcm-channel) | Android, iOS, and web apps through Firebase Cloud Messaging (HTTP v1) | [`gcp_auth`](https://crates.io/crates/gcp_auth) 0.12.7, plus the framework's HTTP client | 20.17M |
| [`laravel-webpush-channel`](crates/laravel-webpush-channel) | Browsers, with Web Push and VAPID | [`web-push`](https://crates.io/crates/web-push) 0.11.0 | 1.37M |

Each crate's README covers installation, configuration, and an example notification.

## Install one channel

```shell
cargo add laravel-telegram-channel
```

```rust
// src/app.rs
use laravel::Application;

Application::configure()
    .with_providers(|providers| {
        providers.add(laravel_telegram_channel::TelegramServiceProvider);
    })
```

## One notification, every channel

```rust
use laravel::notification;
use laravel_discord_channel::{Discord, DiscordMessage, Embed};
use laravel_fcm_channel::{Fcm, FcmMessage};
use laravel_telegram_channel::{Telegram, TelegramMessage};
use laravel_webpush_channel::{WebPush, WebPushMessage};

pub struct InvoicePaid {
    pub invoice_id: i64,
}

#[notification]
impl InvoicePaid {
    #[via(Telegram)]
    fn telegram(&self, _user: &User) -> TelegramMessage {
        TelegramMessage::new(format!("<b>Invoice #{}</b> is paid.", self.invoice_id)).html()
    }

    #[via(Discord)]
    fn discord(&self, _user: &User) -> DiscordMessage {
        DiscordMessage::embeds([Embed::new().title(format!("Invoice #{} is paid", self.invoice_id))])
    }

    #[via(Fcm)]
    fn fcm(&self, _user: &User) -> FcmMessage {
        FcmMessage::notification("Invoice paid", format!("Invoice #{} is paid.", self.invoice_id))
    }

    #[via(WebPush)]
    fn web_push(&self, _user: &User) -> WebPushMessage {
        WebPushMessage::new("Invoice paid").url(format!("/invoices/{}", self.invoice_id))
    }
}
```

`User` implements `Receives<Telegram>`, `Receives<Discord>`, `Receives<Fcm>`, and `Receives<WebPush>`; a channel whose route is `None` is skipped for that user.

## Why these crates

- **Telegram: `teloxide-core`.** The most used Telegram Bot API client, with typed payloads, a configurable API URL (so a self-hosted Bot API server or a test server works), and errors that redact the bot token. Only the core crate is used, not the `teloxide` bot framework.
- **Discord: `twilight-http` over `serenity`.** Both are popular; twilight's HTTP crate is separate from its gateway and cache, so the channel compiles only the REST client and models. It tracks Discord's rate limits per client and takes a proxy host, which the tests point at a local mock server.
- **FCM: `gcp_auth` plus a thin typed HTTP v1 call.** No popular dedicated FCM crate exists (`fcm` and `fcm_v1` haven't been maintained since 2022–23). `gcp_auth` signs and caches the service account's OAuth tokens. The message itself is one typed `POST` through the framework's HTTP client, rather than the generated `google-fcm1` client, which would add a second HTTP stack and an adapter for its token trait for a single endpoint. Using the framework client also means FCM's `4xx` refusals stop a queued delivery from retrying.
- **Web Push: `web-push`.** It encrypts each payload (RFC 8291, `aes128gcm`) and signs VAPID headers. The channel sends the request through the framework's HTTP client rather than `web-push`'s own isahc or hyper clients.

## Development

Every gate runs with one command from the workspace root: format, Clippy with warnings denied, tests on stable and on the MSRV (1.99, the same as `laravel-rust`), docs with warnings denied, and a check of each crate alone.

```shell
sh .agents/skills/rust-crate-packaging/scripts/check.sh
```

The tests run each channel against a local [`wiremock`](https://crates.io/crates/wiremock) server, assert the exact request it sends, and cover every error the channel can return. They make no network calls. Each crate's README is its crate documentation, so its examples compile as doctests.

Dependency requirements are ranges whose lower bound is the version the tests ran against; the exact versions are in the committed `Cargo.lock`. `.cargo/config.toml` keeps the resolver away from releases younger than two weeks.

## License

MIT
