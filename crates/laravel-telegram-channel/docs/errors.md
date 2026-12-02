# Failures and Errors

- [Introduction](#introduction)
- [Finding a Telegram error](#finding-a-telegram-error)
- [Errors](#errors)
- [Refusals from Telegram](#refusals-from-telegram)
- [Queued deliveries](#queued-deliveries)
    - [Acting on a refusal](#acting-on-a-refusal)
- [What errors never contain](#what-errors-never-contain)

<a name="introduction"></a>
## Introduction

The channel reports every failure as a `TelegramError`. Some failures happen before anything is sent, such as text over 4,096 characters or a missing bot token. Others come from Telegram, such as a chat the bot can't post in. The variants keep a refusal that sending again can't fix apart from a failure that a later attempt may get past, so your code can tell a user who blocked the bot from an outage.

<a name="finding-a-telegram-error"></a>
## Finding a Telegram error

`notification::to(..).send(..)` returns a `laravel::Error`, which holds the `TelegramError` in its chain of causes. Find it with `chain` and `downcast_ref`:

```rust
use laravel_telegram_channel::TelegramError;

fn telegram_error(error: &laravel::Error) -> Option<&TelegramError> {
    error.chain().find_map(|source| source.downcast_ref())
}

fn is_invalid_message(error: &laravel::Error) -> bool {
    matches!(telegram_error(error), Some(TelegramError::InvalidMessage { .. }))
}
```

`TelegramError` is `#[non_exhaustive]`, so a `match` on it needs a `_` arm.

<a name="errors"></a>
## Errors

| Variant | When | Sending again | What to do |
| --- | --- | --- | --- |
| `MissingToken` | Neither the route nor `TELEGRAM_BOT_TOKEN` has a bot token | Fails until you configure a token | Set `TELEGRAM_BOT_TOKEN`, or give the route a [token](routing.md#sending-as-another-bot) |
| `InvalidApiUrl(source)` | `TELEGRAM_API_URL` isn't a URL. It surfaces on the first send, not at boot | Fails until you fix the variable | Fix the variable, or remove it to use `https://api.telegram.org` |
| `InvalidMessage { problems }` | The message breaks a [limit](sending.md#limits-checked-before-sending). Nothing was sent | Fails the same way | Fix the message. `problems` lists each problem |
| `Rejected { reason }` | Telegram refused the message for a reason its client recognizes. `reason` is Telegram's description | Fails the same way | See [Refusals from Telegram](#refusals-from-telegram) |
| `ChatMigrated { chat_id }` | The group became a supergroup, and `chat_id` is the supergroup's ID | Fails the same way | Store `chat_id` in place of the old ID, and send to it |
| `Request(source)` | Telegram couldn't be reached or didn't answer in time, asked the bot to wait (`Retry after`), or gave a reason its client doesn't recognize | May succeed | Retry later. A [queued delivery](#queued-deliveries) retries on its own. `{error:#}` prints the source's message |

<a name="refusals-from-telegram"></a>
## Refusals from Telegram

`TelegramError::Rejected` carries Telegram's description in `reason`. The ones you'll meet most:

| `reason` contains | Means |
| --- | --- |
| `Bad Request: chat not found` | The chat ID or username is wrong, or the bot was never in that chat |
| `Forbidden: bot was blocked by the user` | The user blocked the bot. Messages fail until they unblock it |
| `bot can't initiate conversation with a user` | The user never pressed Start in a chat with the bot |
| `Forbidden: bot was kicked from the channel chat`, or `from the supergroup chat` | Someone removed the bot from the chat |
| `need administrator rights in the channel chat` | The bot is in the channel, but not as an administrator |
| `can't parse entities` | The [formatted](sending.md#formatting) text has markup Telegram can't parse, usually a character that needed escaping |
| `Invalid bot token` | Telegram answered `Unauthorized` or `Not Found`: the token is wrong or was revoked |

A group that became a supergroup fails with `ChatMigrated` instead, and Telegram's rate limit fails with `Request`, whose source's message says `Retry after` and the time the bot must wait.

A refusal for one chat says nothing about the others. When a user blocks the bot, consider clearing their chat ID, so later notifications skip Telegram for them instead of failing.

Telegram limits how fast a bot sends, roughly one message per second to the same chat and 30 per second overall. Queue notifications, so the worker's [retries](#queued-deliveries) absorb short bursts.

<a name="queued-deliveries"></a>
## Queued deliveries

`notification::to(..).queue(..)` sends each Telegram message from its own job. The framework gives that job three attempts, 10 seconds and then 60 seconds apart, and retries every `TelegramError` the channel returns while sending. A package channel can end its delivery at the first attempt only with a `4xx` error from the framework's own HTTP client, and the Telegram client isn't that client. So `Rejected` and `ChatMigrated` are retried too, even though they fail the same way on every attempt: Telegram receives the refused message three times, and the job fails for good about 70 seconds after the first attempt and lands in your failed jobs.

Messages that break a limit never reach the queue: `queue` runs the [checks](sending.md#limits-checked-before-sending) before it dispatches the job, and returns `InvalidMessage` right away.

`send` stops at the first message that fails, so when you send to many notifiables and want each one to succeed or fail on its own, `queue` the notification, or `send` to one notifiable at a time.

<a name="acting-on-a-refusal"></a>
### Acting on a refusal

A queued send can't tell your code which chat refused the message. When you need to act on a refusal, such as clearing the chat ID of a user who blocked the bot, send with `send` rather than `queue` so your code sees the error. Run that code from a queued job of your own (see the framework's `queues.md` guide) when the request shouldn't wait for Telegram:

```rust
use laravel::notification;
use laravel::notification::Receives;
use laravel_telegram_channel::{Route, Telegram, TelegramError, TelegramMessage};

pub struct User {
    pub id: i64,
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
        TelegramMessage::new(format!("Deploy #{} finished", self.deploy_id))
    }
}

pub async fn notify(user: &User, deploy_id: i64) -> laravel::Result<()> {
    match notification::to(user).send(DeployFinished { deploy_id }).await {
        Err(error) if stopped_listening(&error) => {
            // Clear the chat ID of the user with `user.id`...

            Ok(())
        }
        Err(error) => match supergroup_chat_id(&error) {
            Some(_chat_id) => {
                // Store the new chat ID for the user with `user.id`, then send again...

                Ok(())
            }
            None => Err(error),
        },
        Ok(()) => Ok(()),
    }
}

fn stopped_listening(error: &laravel::Error) -> bool {
    error.chain().any(|source| {
        matches!(
            source.downcast_ref(),
            Some(TelegramError::Rejected { reason })
                if reason.contains("bot was blocked by the user") || reason.contains("chat not found")
        )
    })
}

fn supergroup_chat_id(error: &laravel::Error) -> Option<i64> {
    error.chain().find_map(|source| match source.downcast_ref() {
        Some(TelegramError::ChatMigrated { chat_id }) => Some(*chat_id),
        _ => None,
    })
}
```

<a name="what-errors-never-contain"></a>
## What errors never contain

Errors, logs, and `Debug` output never contain a bot token. The Telegram client puts the token in the request's URL path, and redacts it from its errors, so a printed error chain names the method but not the token. Keep it that way in your own code: don't log `TELEGRAM_BOT_TOKEN` or a stored per-route token.
