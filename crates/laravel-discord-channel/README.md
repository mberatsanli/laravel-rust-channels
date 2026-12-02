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

## Configuration

| Variable | Means | Default |
| --- | --- | --- |
| `DISCORD_BOT_TOKEN` | The bot token that posts to channel routes | None |
| `DISCORD_WEBHOOK_URL` | The webhook that `Route::configured()` posts to | None |
| `DISCORD_API_PROXY` | A host, as in `discord-proxy:3000`, that receives API requests in place of `discord.com` | None |
| `DISCORD_API_PROXY_HTTP` | Reach the proxy over plain HTTP | `false` |

## Sending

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
    pub amount: String,
}

#[notification]
impl InvoicePaid {
    #[via(Discord)]
    fn discord(&self, _team: &Team) -> DiscordMessage {
        DiscordMessage::new(format!("Invoice #{} is paid.", self.invoice_id))
            .embed(
                Embed::new()
                    .title("Invoice paid")
                    .url(format!("https://example.com/invoices/{}", self.invoice_id))
                    .color(0x2E_CC71)
                    .inline_field("Amount", self.amount.clone()),
            )
            .username("Billing")
    }
}
```

`Route::channel(id)` posts as the bot in `DISCORD_BOT_TOKEN`, and `Route::configured()` posts to `DISCORD_WEBHOOK_URL`. Neither the token nor a webhook's URL ever appears in `Debug` output or in errors.

Before anything is sent, the channel checks Discord's documented limits: 2,000 characters of content, 10 embeds, 6,000 embed characters in all, 256-character titles, 4,096-character descriptions, and 25 fields of up to 1,024 characters. A message over a limit fails with [`DiscordError::InvalidMessage`].

## Testing

The framework's notification fake records the message instead of sending it:

```rust
# use laravel::notification;
# use laravel::notification::Receives;
# use laravel_discord_channel::{Discord, DiscordMessage, Embed, Route};
# pub struct Team { pub discord_webhook_url: Option<String> }
# impl Receives<Discord> for Team {
#     fn route(&self) -> Option<Route> { self.discord_webhook_url.clone().map(Route::webhook) }
# }
# pub struct InvoicePaid { pub invoice_id: i64 }
# #[notification]
# impl InvoicePaid {
#     #[via(Discord)]
#     fn discord(&self, _team: &Team) -> DiscordMessage { DiscordMessage::embeds([Embed::new().title("Invoice paid")]) }
# }
async fn paying_an_invoice_notifies_the_team(team: &Team) -> laravel::Result<()> {
    let notifications = notification::fake();

    notification::to(team).send(InvoicePaid { invoice_id: 42 }).await?;

    notifications.assert_sent_to_where::<InvoicePaid>(team, |sent| {
        sent.message::<Discord>().is_some_and(|message| message.embeds.len() == 1)
    });
    Ok(())
}
```

## License

MIT
