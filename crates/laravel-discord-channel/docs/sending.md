# Writing Messages

- [Introduction](#introduction)
- [Writing a Discord method](#writing-a-discord-method)
- [Message options](#message-options)
- [Embeds](#embeds)
    - [Embed options](#embed-options)
    - [Fields](#fields)
- [Mentions and markdown in content](#mentions-and-markdown-in-content)
- [Limits checked before sending](#limits-checked-before-sending)
- [Sending and queueing](#sending-and-queueing)
- [Choosing channels per notifiable](#choosing-channels-per-notifiable)
- [What the channel sends](#what-the-channel-sends)

<a name="introduction"></a>
## Introduction

A notification builds one `DiscordMessage` for each notifiable that receives it. A message has text content, up to ten embeds, and for webhooks, the name and avatar to post under. The channel posts it to the notifiable's [route](routing.md): a webhook, or as the bot to a channel or to a user's direct messages.

<a name="writing-a-discord-method"></a>
## Writing a Discord method

Add a method marked `#[via(Discord)]` to the notification's `#[notification]` impl. It takes the notifiable and returns the message:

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

The method may return anything that converts into a `DiscordMessage`. A `String` or `&str` becomes a message with only that content. To build a message that can fail, such as one with a URL from `route!`, return `laravel::Result<DiscordMessage>`; an error aborts the send before any message goes out.

<a name="message-options"></a>
## Message options

Start a message with `DiscordMessage::new(content)`, or with `DiscordMessage::embeds(embeds)` for a message of embeds alone. Each method below returns the message with one more option set:

| Method | Field | Effect |
| --- | --- | --- |
| `new(content)` | `content: Some(..)` | The text, at most 2,000 characters |
| `embeds(embeds)` | `embeds` | Starts a message with these embeds and no text |
| `embed(Embed)` | `embeds` | Adds an [embed](#embeds) |
| `username(name)` | `username` | The name a webhook posts under, 1 to 80 characters |
| `avatar_url(url)` | `avatar_url` | The avatar image a webhook posts with |
| `tts()` | `tts: true` | Has Discord read the message aloud with text-to-speech |

A bot always posts under its own name and avatar, so a [channel](routing.md#channels) or [user](routing.md#direct-messages) route ignores `username` and `avatar_url`.

The fields are public, so tests can read them. The struct is `#[non_exhaustive]`, so build it with the methods above rather than a struct literal.

<a name="embeds"></a>
## Embeds

An embed is a card under the message, with a colored left border, a title that can link somewhere, a description, fields, and images:

```rust
use laravel_discord_channel::{DiscordMessage, Embed};

let message = DiscordMessage::embeds([Embed::new()
    .author("forge-1")
    .title("Deploy #42 finished")
    .url("https://example.com/deploys/42")
    .description("Deployed `main` in 42 seconds.")
    .color(0x58_65F2)
    .inline_field("Branch", "main")
    .inline_field("Duration", "42s")
    .field("Commit", "Fix the invoice total rounding")
    .thumbnail("https://example.com/logo.png")
    .footer("Deployed by Taylor")]);

assert!(message.content.is_none());
assert_eq!(message.embeds[0].fields.len(), 3);
```

<a name="embed-options"></a>
### Embed options

`Embed::new()` starts an empty embed:

| Method | Field | Effect |
| --- | --- | --- |
| `title(text)` | `title` | The title, at most 256 characters |
| `url(url)` | `url` | The URL the title links to |
| `description(text)` | `description` | The text under the title, at most 4,096 characters. It supports Discord's markdown |
| `color(rgb)` | `color` | The left border's color, as a `u32` such as `0x58_65F2` |
| `author(name)` | `author` | The name above the title, at most 256 characters |
| `field(name, value)` | `fields` | A [field](#fields) on a line of its own |
| `inline_field(name, value)` | `fields` | A field that shares its line with the inline fields next to it |
| `image(url)` | `image_url` | A large image under the fields |
| `thumbnail(url)` | `thumbnail_url` | A small image in the top right corner |
| `footer(text)` | `footer` | The footer's text, at most 2,048 characters |

Embeds don't support an author URL or icon, a footer icon, or a timestamp in this version.

<a name="fields"></a>
### Fields

A field is a name over a value. An embed holds up to 25 fields, each with a name of at most 256 characters and a value of at most 1,024, and neither may be empty. Discord lays out consecutive inline fields side by side, up to three on a line, and starts a new line for a field that isn't inline. Each `EmbedField` has public `name`, `value`, and `inline` fields.

<a name="mentions-and-markdown-in-content"></a>
## Mentions and markdown in content

Discord reads its markdown, such as `**bold**` and `` `code` ``, in the content, in embed descriptions, and in field values. It also turns mentions in the content into pings: `@everyone`, `@here`, `<@user-id>`, and `<@&role-id>`. The channel sends content as you wrote it and leaves mention handling to Discord, so text you insert from users can ping a whole server. Strip or escape mentions and markdown from user-supplied text before you put it in the content, or put user text in an embed, where mentions don't ping.

<a name="limits-checked-before-sending"></a>
## Limits checked before sending

The channel checks each message as the notification builds it, before anything is sent. This happens when you `send`, when you `queue`, and under `notification::fake()`, so a message Discord would refuse fails in the code that sends it, and in your tests. The check rejects a message that:

- has no content, or only whitespace, and no embeds;
- has content longer than 2,000 characters;
- has a `username` outside 1 to 80 characters;
- has more than 10 embeds;
- has more than 6,000 characters across all its embeds' titles, descriptions, authors, footers, and field names and values;
- has an embed with a title over 256 characters, a description over 4,096, an author over 256, a footer over 2,048, or more than 25 fields;
- has a field with an empty name or value, a name over 256 characters, or a value over 1,024.

A message that breaks any of these fails with `DiscordError::InvalidMessage`, whose `problems` lists every problem found, such as `embed 2 field 3: value has 1100 characters; Discord allows 1024`. [Failures and Errors](errors.md) shows how to find it.

<a name="sending-and-queueing"></a>
## Sending and queueing

Send or queue the notification as the framework's `notifications.md` guide describes. `send` waits for Discord to accept the message. `queue` sends it from a queue worker, so an HTTP response doesn't wait on Discord:

```rust
use laravel::notification;
use laravel::notification::Receives;
use laravel_discord_channel::{Discord, DiscordMessage, Route};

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
    }
}

pub async fn notify_now(team: &Team) -> laravel::Result<()> {
    notification::to(team).send(InvoicePaid { invoice_id: 42 }).await?;

    Ok(())
}

pub async fn notify_later(team: &Team) -> laravel::Result<()> {
    notification::to(team).queue(InvoicePaid { invoice_id: 42 }).await?;

    Ok(())
}
```

A queued Discord message is its own job, on the default queue connection and queue unless you call `on_connection` or `on_queue`. [Failures and Errors](errors.md#queued-deliveries) describes how the job retries.

<a name="choosing-channels-per-notifiable"></a>
## Choosing channels per notifiable

By default, a notification goes out on every channel it has a method for, and the channel skips a notifiable whose route is `None`. To decide per notifiable, add a `channels` method and add `Discord` to the selection:

```rust
use laravel::notification;
use laravel::notification::{Receives, Selected};
use laravel_discord_channel::{Discord, DiscordMessage, Route};

pub struct Team {
    pub discord_webhook_url: Option<String>,
    pub discord_alerts: bool,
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
    }

    fn channels(&self, team: &Team, channels: &mut Selected<Self, Team>) {
        if team.discord_alerts {
            channels.add(Discord);
        }
    }
}
```

`channels.add(Discord)` compiles only when the notification has a `#[via(Discord)]` method and the notifiable implements `Receives<Discord>`.

<a name="what-the-channel-sends"></a>
## What the channel sends

A webhook route posts to `/api/v10/webhooks/<id>/<token>` without authentication. A channel route posts to `/api/v10/channels/<id>/messages` with `Authorization: Bot <DISCORD_BOT_TOKEN>`. A user route first posts `{"recipient_id": "<user id>"}` to `/api/v10/users/@me/channels` with the same header, then posts the message to the direct message channel in Discord's reply, as a channel route does. All of them go to `discord.com`, or to `DISCORD_API_PROXY` when it's set. The JSON body has `content` when the message has text, `embeds` (each with `"type": "rich"`), `tts`, and for webhooks `username` and `avatar_url` when set. For example, the message in [Writing a Discord method](#writing-a-discord-method) sends:

```json
{
    "content": "Invoice #42 is paid.",
    "username": "Billing",
    "tts": false,
    "embeds": [{
        "type": "rich",
        "title": "Invoice paid",
        "url": "https://example.com/invoices/42",
        "color": 3066993,
        "fields": [{ "name": "Amount", "value": "$1,200.00", "inline": true }]
    }]
}
```

The shared client waits when Discord's rate limit headers say a route is exhausted, and it gives each request 10 seconds.
