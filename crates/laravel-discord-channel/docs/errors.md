# Failures and Errors

- [Introduction](#introduction)
- [Finding a Discord error](#finding-a-discord-error)
- [Errors](#errors)
- [Refusals from Discord](#refusals-from-discord)
- [Queued deliveries](#queued-deliveries)
- [What errors never contain](#what-errors-never-contain)

<a name="introduction"></a>
## Introduction

The channel reports every failure as a `DiscordError`. Some failures happen before anything is sent, such as content over 2,000 characters or a channel route without a bot token. Others come from Discord, such as a webhook someone deleted.

<a name="finding-a-discord-error"></a>
## Finding a Discord error

`notification::to(..).send(..)` returns a `laravel::Error`, which holds the `DiscordError` in its chain of causes. Find it with `chain` and `downcast_ref`:

```rust
use laravel_discord_channel::DiscordError;

fn discord_error(error: &laravel::Error) -> Option<&DiscordError> {
    error.chain().find_map(|source| source.downcast_ref())
}

fn is_misconfigured(error: &laravel::Error) -> bool {
    matches!(
        discord_error(error),
        Some(DiscordError::MissingBotToken | DiscordError::MissingWebhookUrl)
    )
}
```

`DiscordError` is `#[non_exhaustive]`, so a `match` on it needs a `_` arm.

<a name="errors"></a>
## Errors

| Variant | When | What to do |
| --- | --- | --- |
| `MissingBotToken` | A [channel route](routing.md#channels) was sent without `DISCORD_BOT_TOKEN` | Set the variable, or use a webhook route |
| `MissingWebhookUrl` | `Route::configured()` was sent without `DISCORD_WEBHOOK_URL` | Set the variable |
| `InvalidWebhookUrl` | A webhook URL doesn't end in `/webhooks/<id>/<token>` with a non-zero numeric ID | Fix the stored URL. [Check it when it's saved](routing.md#webhooks) |
| `InvalidChannelId` | A channel route's ID is `0`, which Discord never assigns | Fix the stored ID |
| `InvalidMessage { problems }` | The message breaks a [limit](sending.md#limits-checked-before-sending). Nothing was sent | Fix the message. `problems` lists each problem |
| `Request(source)` | Discord refused the message, or couldn't be reached in 10 seconds | Read the source's message. See [Refusals from Discord](#refusals-from-discord) |

<a name="refusals-from-discord"></a>
## Refusals from Discord

`DiscordError::Request` holds the Discord client's error as its source, and `{error:#}` prints it with the rest of the chain. When Discord refused the message, the source's message reads `response error: status code <status>, error: <Discord's JSON reply>`, and the reply's `code` says why. The ones you'll meet most:

| Status | Discord's `code` and message | Means |
| --- | --- | --- |
| `404` | `10015`, `Unknown Webhook` | The webhook was deleted, or its URL is wrong. Every later message to it fails too |
| `404` | `10003`, `Unknown Channel` | The channel was deleted, or the ID is wrong |
| `403` | `50001`, `Missing Access` | The bot can't see the channel, or isn't in its server |
| `403` | `50013`, `Missing Permissions` | The bot can see the channel but can't send messages or embed links there |
| `400` | `50035`, `Invalid Form Body` | Discord rejected a field, such as an image URL that isn't `http` or `https` |

A `401` means `DISCORD_BOT_TOKEN` is wrong or was revoked. After one, the shared client stops making bot requests: every later channel-route message fails with `token in use is invalid, expired, or is revoked`, without reaching Discord, until the application and its queue workers restart with a valid token. Webhook routes don't use the token and keep working.

A deleted webhook or channel stays deleted. When a send fails with `Unknown Webhook` or `Unknown Channel` for a route a user configured, clear the stored URL or ID and tell the user, so later notifications skip Discord for them instead of failing.

<a name="queued-deliveries"></a>
## Queued deliveries

`notification::to(..).queue(..)` sends each Discord message from its own job. The framework gives that job three attempts, 10 seconds and then 60 seconds apart. Every `DiscordError` the channel returns while sending, refusals included, fails the attempt, so the job retries it, and after the third failure the job fails for good and lands in your failed jobs.

Messages that break a limit never reach the queue: `queue` runs the [checks](sending.md#limits-checked-before-sending) before it dispatches the job, and returns `InvalidMessage` right away.

`send` stops at the first message that fails, so when you send to many notifiables and want each one to succeed or fail on its own, `queue` the notification, or `send` to one notifiable at a time.

<a name="what-errors-never-contain"></a>
## What errors never contain

Errors, logs, and `Debug` output never contain the bot token or a webhook's URL. The Discord client's errors name the status and Discord's reply, never the request's URL, so a webhook's token stays out of them. Keep it that way in your own code: don't log a stored webhook URL or `DISCORD_BOT_TOKEN`.
