# Failures and Errors

- [Introduction](#introduction)
- [Finding a Discord error](#finding-a-discord-error)
- [Errors](#errors)
- [Refusals from Discord](#refusals-from-discord)
- [Queued deliveries](#queued-deliveries)
    - [Acting on a refusal](#acting-on-a-refusal)
- [What errors never contain](#what-errors-never-contain)

<a name="introduction"></a>
## Introduction

The channel reports every failure as a `DiscordError`. Some failures happen before anything is sent, such as content over 2,000 characters or a channel route without a bot token. Others come from Discord, such as a webhook someone deleted. The variants keep a refusal that sending again can't fix apart from a failure that a later attempt may get past, so your code can tell a deleted webhook from an outage.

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

| Variant | When | Sending again | What to do |
| --- | --- | --- | --- |
| `MissingBotToken` | A [channel](routing.md#channels) or [user](routing.md#direct-messages) route was sent without `DISCORD_BOT_TOKEN` | Fails until you configure a token | Set the variable, or use a webhook route |
| `MissingWebhookUrl` | `Route::configured()` was sent without `DISCORD_WEBHOOK_URL` | Fails until you configure the URL | Set the variable |
| `InvalidWebhookUrl` | A webhook URL doesn't end in `/webhooks/<id>/<token>` with a non-zero numeric ID | Fails the same way | Fix the stored URL. [Check it when it's saved](routing.md#webhooks) |
| `InvalidChannelId` | A channel route's ID is `0`, which Discord never assigns | Fails the same way | Fix the stored ID |
| `InvalidUserId` | A user route's ID is `0`, which Discord never assigns | Fails the same way | Fix the stored ID |
| `InvalidMessage { problems }` | The message breaks a [limit](sending.md#limits-checked-before-sending). Nothing was sent | Fails the same way | Fix the message. `problems` lists each problem |
| `Rejected { status, code, source }` | Discord refused the message with a `4xx` status other than `408`, `409`, and `429`. `code` is Discord's JSON error code, when its reply has one | Fails the same way | See [Refusals from Discord](#refusals-from-discord) |
| `Request(source)` | Discord couldn't be reached in 10 seconds, answered with a server error, or sent a direct message channel that couldn't be read in 10 seconds | May succeed | Retry later. A [queued delivery](#queued-deliveries) retries on its own. `{error:#}` prints the source's message |

The Discord client waits out Discord's rate limits and sends again on its own, so a `429` never reaches your code.

<a name="refusals-from-discord"></a>
## Refusals from Discord

`DiscordError::Rejected` holds the response's `status`, Discord's JSON error `code`, and the Discord client's error as its `source`, which `{error:#}` prints with the rest of the chain. The source's message reads `response error: status code <status>, error: <Discord's JSON reply>`, so it shows which field Discord rejected. The refusals you'll meet most:

| `status` | `code` | Discord's message | Means |
| --- | --- | --- | --- |
| `404` | `10015` | `Unknown Webhook` | The webhook was deleted, or its URL is wrong. Every later message to it fails too |
| `404` | `10003` | `Unknown Channel` | The channel was deleted, or the ID is wrong |
| `403` | `50001` | `Missing Access` | The bot can't see the channel, or isn't in its server |
| `403` | `50013` | `Missing Permissions` | The bot can see the channel but can't send messages or embed links there |
| `403` | `50007` | `Cannot send messages to this user` | A [user route](routing.md#direct-messages)'s user shares no server with the bot, doesn't accept direct messages from that server's members, or blocked the bot |
| `400` | `50035` | `Invalid Form Body` | Discord rejected a field, such as an image URL that isn't `http` or `https` |

A user route makes two requests, and Discord can refuse either: opening the direct message channel, or posting to it. Both fail with `Rejected`, and when opening fails, nothing is posted.

A `401` means `DISCORD_BOT_TOKEN` is wrong or was revoked. After one, the shared client stops making bot requests: every later channel-route or user-route message fails with `Rejected { status: 401, code: None, .. }` and the message `token in use is invalid, expired, or is revoked`, without reaching Discord, until the application and its queue workers restart with a valid token. Webhook routes don't use the token and keep working.

A deleted webhook or channel stays deleted. When a send fails with `Unknown Webhook` or `Unknown Channel` for a route a user configured, clear the stored URL or ID and tell the user, so later notifications skip Discord for them instead of failing. Code `50007` lasts until the user changes their privacy settings or shares a server with the bot again, so turn off Discord notifications for that user and let them turn the setting back on.

<a name="queued-deliveries"></a>
## Queued deliveries

`notification::to(..).queue(..)` sends each Discord message from its own job. The framework gives that job three attempts, 10 seconds and then 60 seconds apart, and retries every `DiscordError` the channel returns while sending. A package channel can end its delivery at the first attempt only with a `4xx` error from the framework's own HTTP client, and the Discord client isn't that client. So `Rejected` is retried too, even though it fails the same way on every attempt: Discord receives the refused message three times, and the job fails for good about 70 seconds after the first attempt and lands in your failed jobs.

Messages that break a limit never reach the queue: `queue` runs the [checks](sending.md#limits-checked-before-sending) before it dispatches the job, and returns `InvalidMessage` right away.

`send` stops at the first message that fails, so when you send to many notifiables and want each one to succeed or fail on its own, `queue` the notification, or `send` to one notifiable at a time.

<a name="acting-on-a-refusal"></a>
### Acting on a refusal

A queued send can't tell your code which route Discord refused. When you need to act on a refusal, such as clearing a deleted webhook's URL, send with `send` rather than `queue` so your code sees the error. Run that code from a queued job of your own (see the framework's `queues.md` guide) when the request shouldn't wait for Discord:

```rust
use laravel::notification;
use laravel::notification::Receives;
use laravel_discord_channel::{Discord, DiscordError, DiscordMessage, Route};

const UNKNOWN_WEBHOOK: u64 = 10015;
const UNKNOWN_CHANNEL: u64 = 10003;

pub struct Team {
    pub id: i64,
    pub discord_webhook_url: Option<String>,
}

impl Receives<Discord> for Team {
    fn route(&self) -> Option<Route> {
        self.discord_webhook_url.clone().map(Route::webhook)
    }
}

pub struct DeployFinished {
    pub deploy_id: i64,
}

#[notification]
impl DeployFinished {
    #[via(Discord)]
    fn discord(&self, _team: &Team) -> DiscordMessage {
        DiscordMessage::new(format!("Deploy #{} finished", self.deploy_id))
    }
}

pub async fn notify(team: &Team, deploy_id: i64) -> laravel::Result<()> {
    match notification::to(team).send(DeployFinished { deploy_id }).await {
        Err(error) if is_gone(&error) => {
            // Clear the webhook URL of the team with `team.id`, and tell its owner...

            Ok(())
        }
        result => result,
    }
}

fn is_gone(error: &laravel::Error) -> bool {
    error.chain().any(|source| {
        matches!(
            source.downcast_ref(),
            Some(DiscordError::Rejected { code: Some(UNKNOWN_WEBHOOK | UNKNOWN_CHANNEL), .. })
        )
    })
}
```

<a name="what-errors-never-contain"></a>
## What errors never contain

Errors, logs, and `Debug` output never contain the bot token or a webhook's URL. The Discord client's errors name the status and Discord's reply, never the request's URL, so a webhook's token stays out of them. Keep it that way in your own code: don't log a stored webhook URL or `DISCORD_BOT_TOKEN`.
