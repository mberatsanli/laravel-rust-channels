# Routing Notifications

- [Introduction](#introduction)
- [Routes](#routes)
- [Implementing `Receives<Telegram>`](#implementing-receives)
- [Sending as another bot](#sending-as-another-bot)
- [Finding a chat ID](#finding-a-chat-id)
- [Queued messages](#queued-messages)

<a name="introduction"></a>
## Introduction

A Telegram message goes to one chat. A notifiable, such as a `User` or a `Team`, says which chat receives its messages by implementing `Receives<Telegram>`, whose `route` method returns a `Route`, or `None` to skip Telegram for that notifiable.

<a name="routes"></a>
## Routes

A `Route` names the chat, and optionally the bot that sends to it:

| Constructor | Sends to |
| --- | --- |
| `Route::chat(id)` | A chat by its numeric ID: a user's private chat with the bot, a group, a supergroup, or a channel. Group IDs are negative, and supergroup and channel IDs start with `-100` |
| `Route::username("@acme_status")` | A public channel or supergroup by its username |
| `Route::from(id)` | The same as `Route::chat(id)`, for an `i64` |

`.token(token)` on either route sends with that bot token instead of `TELEGRAM_BOT_TOKEN`. See [Sending as another bot](#sending-as-another-bot).

```rust
use laravel_telegram_channel::Route;

let user = Route::chat(123_456_789);
let group = Route::chat(-1_001_234_567_890);
let channel = Route::username("@acme_status");
let other_bot = Route::chat(123_456_789).token("987654321:AAH...");
```

A `Route` serializes so that queued messages can store it. Its `Debug` output prints the chat and `[redacted]` in place of a token.

<a name="implementing-receives"></a>
## Implementing `Receives<Telegram>`

Suppose your users table has a nullable `telegram_chat_id` column. `route` returns `None` for users who haven't connected Telegram:

```rust
use laravel::notification::Receives;
use laravel_telegram_channel::{Route, Telegram};

pub struct User {
    pub telegram_chat_id: Option<i64>,
}

impl Receives<Telegram> for User {
    fn route(&self) -> Option<Route> {
        self.telegram_chat_id.map(Route::chat)
    }
}
```

When `route` returns `None`, the send skips Telegram for that notifiable without an error, and the notification's other channels still go out. A notifiable needs `Receives<Telegram>` for every notification it receives that has a `#[via(Telegram)]` method; without it, the send doesn't compile.

`route` can't fail or wait, so load what it needs onto the notifiable before you send.

<a name="sending-as-another-bot"></a>
## Sending as another bot

`TELEGRAM_BOT_TOKEN` is the default bot. When notifiables bring their own bots, such as teams that connect a bot to their channel, store each token and put it on the route. Every token shares one HTTP connection pool:

```rust
use laravel::notification::Receives;
use laravel_telegram_channel::{Route, Telegram};

pub struct Team {
    pub telegram_channel: Option<String>,
    pub telegram_bot_token: Option<String>,
}

impl Receives<Telegram> for Team {
    fn route(&self) -> Option<Route> {
        let route = Route::username(self.telegram_channel.as_deref()?);

        Some(match &self.telegram_bot_token {
            Some(token) => route.token(token),
            None => route,
        })
    }
}
```

A token is a secret: store it encrypted, as the framework's `encryption.md` guide describes, and never log it.

<a name="finding-a-chat-id"></a>
## Finding a chat ID

Telegram gives your bot a chat's ID only when something happens in that chat, so the user has to act first. A common way to link a user's account:

1. Show the user a link to your bot with a one-time code, such as `https://t.me/acme_bot?start=3f9a1c`.
2. The user opens it and presses Start. Telegram sends your bot the message `/start 3f9a1c` from the user's chat.
3. Your bot's update handling (a webhook route or a `getUpdates` loop, which this crate doesn't provide) looks up the code, and stores the message's `chat.id` on that user.

For a group or channel, add the bot to it; your bot then receives the chat's ID with the first update from there. A public channel can also be addressed by its username with `Route::username`, as long as the bot is an administrator of the channel.

<a name="queued-messages"></a>
## Queued messages

When you queue a notification, each job stores its route and message as JSON in the queue's payload, so the worker can send them later. A route made with `.token(..)` stores that bot token in the payload. Treat your queue's storage, such as the `jobs` and `failed_jobs` tables or Redis, as holding secrets when you use per-route tokens. Routes without a token store only the chat.

The channel's queued jobs are named `laravel-telegram-channel.send.v1`. The name doesn't change when the crate's modules move, so jobs already in the queue keep running after you upgrade.
