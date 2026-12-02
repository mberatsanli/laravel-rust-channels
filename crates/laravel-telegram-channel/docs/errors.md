# Failures and Errors

- [Introduction](#introduction)
- [Finding a Telegram error](#finding-a-telegram-error)
- [Errors](#errors)
- [Refusals from Telegram](#refusals-from-telegram)
- [Queued deliveries](#queued-deliveries)
- [What errors never contain](#what-errors-never-contain)

<a name="introduction"></a>
## Introduction

The channel reports every failure as a `TelegramError`. Some failures happen before anything is sent, such as text over 4,096 characters or a missing bot token. Others come from Telegram, such as a chat the bot can't post in.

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

| Variant | When | What to do |
| --- | --- | --- |
| `MissingToken` | Neither the route nor `TELEGRAM_BOT_TOKEN` has a bot token | Set `TELEGRAM_BOT_TOKEN`, or give the route a [token](routing.md#sending-as-another-bot) |
| `InvalidApiUrl(source)` | `TELEGRAM_API_URL` isn't a URL. It surfaces on the first send, not at boot | Fix the variable, or remove it to use `https://api.telegram.org` |
| `InvalidMessage { problems }` | The message breaks a [limit](sending.md#limits-checked-before-sending). Nothing was sent | Fix the message. `problems` lists each problem |
| `Request(source)` | Telegram refused the message, or couldn't be reached | Read the source's message. See [Refusals from Telegram](#refusals-from-telegram) |

<a name="refusals-from-telegram"></a>
## Refusals from Telegram

`TelegramError::Request` holds the Telegram client's error as its source, and `{error:#}` prints it with the rest of the chain. When Telegram refused the message, the source's message carries Telegram's reason. The ones you'll meet most:

| The source's message contains | Means |
| --- | --- |
| `Bad Request: chat not found` | The chat ID or username is wrong, or the bot was never in that chat |
| `Forbidden: bot was blocked by the user` | The user blocked the bot. Messages fail until they unblock it |
| `bot can't initiate conversation with a user` | The user never pressed Start in a chat with the bot |
| `Forbidden: bot was kicked from the channel chat`, or `from the supergroup chat` | Someone removed the bot from the chat |
| `need administrator rights in the channel chat` | The bot is in the channel, but not as an administrator |
| `can't parse entities` | The [formatted](sending.md#formatting) text has markup Telegram can't parse, usually a character that needed escaping |
| `Invalid bot token` | Telegram answered `Unauthorized` or `Not Found`: the token is wrong or was revoked |
| `The group has been migrated to a supergroup with ID` | The group became a supergroup with a new chat ID. Store the new ID from the message |
| `Retry after` | The bot hit Telegram's rate limit and must wait the given time |
| `Unknown error` | A reason the client doesn't list, quoted in the message |

A refusal for one chat says nothing about the others. When a user blocks the bot, consider clearing their chat ID, so later notifications skip Telegram for them instead of failing.

Telegram limits how fast a bot sends, roughly one message per second to the same chat and 30 per second overall. Queue notifications, so the worker's [retries](#queued-deliveries) absorb short bursts.

<a name="queued-deliveries"></a>
## Queued deliveries

`notification::to(..).queue(..)` sends each Telegram message from its own job. The framework gives that job three attempts, 10 seconds and then 60 seconds apart. Every `TelegramError` the channel returns while sending, refusals included, fails the attempt, so the job retries it, and after the third failure the job fails for good and lands in your failed jobs.

Messages that break a limit never reach the queue: `queue` runs the [checks](sending.md#limits-checked-before-sending) before it dispatches the job, and returns `InvalidMessage` right away.

`send` stops at the first message that fails, so when you send to many notifiables and want each one to succeed or fail on its own, `queue` the notification, or `send` to one notifiable at a time.

<a name="what-errors-never-contain"></a>
## What errors never contain

Errors, logs, and `Debug` output never contain a bot token. The Telegram client puts the token in the request's URL path, and redacts it from its errors, so a printed error chain names the method but not the token. Keep it that way in your own code: don't log `TELEGRAM_BOT_TOKEN` or a stored per-route token.
