# laravel-discord-channel

Community notification channel for [Laravel for Rust](https://github.com/laravel/rust-framework): send notifications to Discord through incoming webhooks or as a bot. Built on [`twilight-http`](https://crates.io/crates/twilight-http) 0.18.0 and [`twilight-model`](https://crates.io/crates/twilight-model) 0.18.0.

## Installation

```shell
cargo add laravel-discord-channel
```

Register the provider in `src/app.rs`:

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(laravel_discord_channel::DiscordServiceProvider);
    })
```

## Configuration

| Variable | Means | Default |
| --- | --- | --- |
| `DISCORD_BOT_TOKEN` | The bot token that posts to channel routes | None |
| `DISCORD_WEBHOOK_URL` | The webhook that `Route::configured()` posts to | None |
| `DISCORD_API_PROXY` | A host, as in `discord-proxy:3000`, that receives API requests in place of `discord.com` | None |
| `DISCORD_API_PROXY_HTTP` | Reach the proxy over plain HTTP | `false` |

## Routing

```rust
use laravel::notification::Receives;
use laravel_discord_channel::{Discord, Route};

impl Receives<Discord> for Team {
    fn route(&self) -> Option<Route> {
        self.discord_webhook_url.clone().map(Route::webhook)
    }
}

// Route::channel(channel_id) posts as the bot in DISCORD_BOT_TOKEN.
// Route::configured() posts to DISCORD_WEBHOOK_URL.
```

Neither the token nor a webhook's URL ever appears in `Debug` output or in errors.

## Sending

```rust
use laravel::notification;
use laravel_discord_channel::{Discord, DiscordMessage, Embed};

#[notification]
impl InvoicePaid {
    #[via(Discord)]
    fn discord(&self, _team: &Team) -> DiscordMessage {
        DiscordMessage::new(format!("Invoice #{} is paid.", self.invoice_id))
            .embed(
                Embed::new()
                    .title("Invoice paid")
                    .url(format!("https://example.com/invoices/{}", self.invoice_id))
                    .color(0x2ECC71)
                    .inline_field("Amount", self.amount.clone()),
            )
            .username("Billing")
    }
}
```

Before anything is sent, the channel checks Discord's documented limits: 2,000 characters of content, 10 embeds, 6,000 embed characters in all, 256-character titles, 4,096-character descriptions, and 25 fields of up to 1,024 characters. A message over a limit fails with `DiscordError::InvalidMessage`.

## Testing

```rust
let notifications = notification::fake();

notification::to(&team).send(InvoicePaid { invoice_id: 42, amount: "$12.00".into() }).await?;

notifications.assert_sent_to_where::<InvoicePaid>(&team, |sent| {
    sent.message::<Discord>().is_some_and(|message| message.embeds.len() == 1)
});
```

## License

MIT
