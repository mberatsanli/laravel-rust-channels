# Routing Notifications

- [Introduction](#introduction)
- [Routes](#routes)
    - [Webhooks](#webhooks)
    - [Channels](#channels)
    - [Direct messages](#direct-messages)
    - [The configured webhook](#the-configured-webhook)
- [Queued messages](#queued-messages)

<a name="introduction"></a>
## Introduction

A Discord message goes to one Discord channel through a webhook, or as the bot to a channel or to a user's direct messages. A notifiable, such as a `Team` or a `User`, says where its messages go by implementing `Receives<Discord>`, whose `route` method returns a `Route`, or `None` to skip Discord for that notifiable.

When `route` returns `None`, the send skips Discord for that notifiable without an error, and the notification's other channels still go out. A notifiable needs `Receives<Discord>` for every notification it receives that has a `#[via(Discord)]` method; without it, the send doesn't compile. `route` can't fail or wait, so load what it needs onto the notifiable before you send.

<a name="routes"></a>
## Routes

| Constructor | Posts | Needs |
| --- | --- | --- |
| `Route::webhook(url)` | To the channel of this incoming webhook | The webhook URL |
| `Route::channel(id)` | To this channel, as the bot | `DISCORD_BOT_TOKEN`, and the bot in the channel's server |
| `Route::user(id)` | To this user's direct messages, as the bot | `DISCORD_BOT_TOKEN`, and a user who accepts the bot's direct messages |
| `Route::configured()` | To the webhook in `DISCORD_WEBHOOK_URL` | `DISCORD_WEBHOOK_URL` |

A `Route` serializes so that queued messages can store it. Its `Debug` output prints `[redacted]` in place of a webhook URL.

<a name="webhooks"></a>
### Webhooks

Suppose your teams table has a nullable `discord_webhook_url` column, which a team admin fills in on a settings page. `route` returns `None` for teams without one:

```rust
use laravel::notification::Receives;
use laravel_discord_channel::{Discord, Route};

pub struct Team {
    pub discord_webhook_url: Option<String>,
}

impl Receives<Discord> for Team {
    fn route(&self) -> Option<Route> {
        self.discord_webhook_url.clone().map(Route::webhook)
    }
}
```

The channel reads the webhook's ID and token from the URL's last two path segments, after `/webhooks/`, so `https://discord.com/api/webhooks/<id>/<token>`, the same URL with an API version such as `/api/v10/`, and URLs with a query string all work. It sends to the host in `DISCORD_API_PROXY`, or to `discord.com`, never to the URL's own host. A URL in another shape fails the send with `DiscordError::InvalidWebhookUrl`. Check the shape when a user saves the URL, rather than on the first notification:

```rust
fn is_discord_webhook_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://discord.com/api/webhooks/") else {
        return false;
    };
    let mut parts = rest.trim_end_matches('/').split('/');

    matches!(
        (parts.next(), parts.next(), parts.next()),
        (Some(id), Some(token), None) if id.parse::<u64>().is_ok_and(|id| id > 0) && !token.is_empty()
    )
}

assert!(is_discord_webhook_url("https://discord.com/api/webhooks/1234567890/AbCdEf"));
assert!(!is_discord_webhook_url("https://example.com/hook"));
```

A webhook URL lets anyone post to its channel, so store it encrypted, as the framework's `encryption.md` guide describes, and never log it.

<a name="channels"></a>
### Channels

A channel route posts as the bot in `DISCORD_BOT_TOKEN`. Store the channel's ID, a 64-bit snowflake such as `1234567890123456789`:

```rust
use laravel::notification::Receives;
use laravel_discord_channel::{Discord, Route};

pub struct Team {
    pub discord_channel_id: Option<u64>,
}

impl Receives<Discord> for Team {
    fn route(&self) -> Option<Route> {
        self.discord_channel_id.map(Route::channel)
    }
}
```

The bot must be a member of the channel's server, with permission to view the channel, send messages, and embed links. Without `DISCORD_BOT_TOKEN`, a channel route fails with `DiscordError::MissingBotToken`, and a channel ID of `0` fails with `DiscordError::InvalidChannelId`.

Discord's IDs exceed JavaScript's safe integer range, so keep them as strings in JSON you send to a browser, and parse them into `u64` on the server.

<a name="direct-messages"></a>
### Direct messages

A user route sends the message to a Discord user's direct messages, as the bot in `DISCORD_BOT_TOKEN`. Store the user's Discord ID, which your application gets when the user signs in with Discord (see the framework's `social-login.md` guide), or which the user copies in Discord with developer mode turned on:

```rust
use laravel::notification::Receives;
use laravel_discord_channel::{Discord, Route};

pub struct User {
    pub discord_user_id: Option<u64>,
}

impl Receives<Discord> for User {
    fn route(&self) -> Option<Route> {
        self.discord_user_id.map(Route::user)
    }
}
```

Each send makes two requests. The first opens the bot's direct message channel with the user. Discord creates that channel the first time and returns the same channel after that. The second posts the message to it, exactly as a [channel route](#channels) does. The channel doesn't remember the direct message channel between sends, so it never posts to a stale one, and it needs no cache store.

Discord refuses the message when the user shares no server with the bot, turned off direct messages from that server's members, or blocked the bot. The send then fails with `DiscordError::Rejected` and code `50007`, `Cannot send messages to this user`. See [Refusals from Discord](errors.md#refusals-from-discord). Without `DISCORD_BOT_TOKEN`, a user route fails with `DiscordError::MissingBotToken`, and a user ID of `0` fails with `DiscordError::InvalidUserId`.

Discord asks bots to open direct messages in response to something the user did, and may rate limit or block a bot that opens many of them quickly. To announce something to many users, post to a channel instead.

<a name="the-configured-webhook"></a>
### The configured webhook

`Route::configured()` posts to `DISCORD_WEBHOOK_URL`. Use it for a channel your application owns, such as an operations channel that hears about every failed payment, where the notifiable has no Discord settings of its own:

```rust
use laravel::notification::Receives;
use laravel_discord_channel::{Discord, Route};

pub struct Operations;

impl Receives<Discord> for Operations {
    fn route(&self) -> Option<Route> {
        Some(Route::configured())
    }
}
```

The route reads the variable when the message is sent, not when it's built, so a queued message goes to the webhook configured on the worker. Without `DISCORD_WEBHOOK_URL`, it fails with `DiscordError::MissingWebhookUrl`.

<a name="queued-messages"></a>
## Queued messages

When you queue a notification, each job stores its route and message as JSON in the queue's payload, so the worker can send them later. A webhook route stores the webhook's URL, token included, in the payload. Treat your queue's storage, such as the `jobs` and `failed_jobs` tables or Redis, as holding secrets when you use webhook routes. Channel routes store only the channel ID, user routes only the user ID, and `Route::configured()` stores nothing but its kind.

The channel's queued jobs are named `laravel-discord-channel.send.v1`. The name doesn't change when the crate's modules move, so jobs already in the queue keep running after you upgrade.
