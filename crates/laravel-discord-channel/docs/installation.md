# Installation and Configuration

- [Introduction](#introduction)
- [Installation](#installation)
- [Configuration](#configuration)
    - [Webhooks or a bot](#webhooks-or-a-bot)
    - [Creating a webhook](#creating-a-webhook)
    - [Creating a bot](#creating-a-bot)
    - [Sending through a proxy](#sending-through-a-proxy)
    - [Overriding configuration in code](#overriding-configuration-in-code)

<a name="introduction"></a>
## Introduction

`laravel-discord-channel` adds a `Discord` notification channel to Laravel for Rust. It posts messages, with text and rich embeds, to Discord channels through incoming webhooks or as a bot. It wraps `twilight-http` 0.18, Discord's REST client from the twilight project, and keeps twilight's types out of its own API.

The channel sends notifications; it doesn't connect to Discord's gateway, so it can't receive messages or react to button clicks.

The channel plugs into the framework's notifications. Read the framework's `notifications.md` guide first, especially its Package channels section.

<a name="installation"></a>
## Installation

Add the crate to your application:

```shell
cargo add laravel-discord-channel
```

Then register its service provider in `src/app.rs`:

```rust,no_run
use laravel::Application;
use laravel_discord_channel::DiscordServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(DiscordServiceProvider);
});
```

The provider loads the [configuration](#configuration) and registers one shared Discord client, which tracks Discord's rate limits across every message the application sends. A notification uses the channel through a `#[via(Discord)]` method, as [Writing Messages](sending.md) shows.

<a name="configuration"></a>
## Configuration

The channel reads these environment variables into the `DiscordConfig` section. All of them are optional; which you need depends on the [routes](routing.md) you use:

| Variable | Field | Means | Default |
| --- | --- | --- | --- |
| `DISCORD_BOT_TOKEN` | `bot_token` | The bot token that posts to channel and user routes | None |
| `DISCORD_WEBHOOK_URL` | `webhook_url` | The webhook that `Route::configured()` posts to, such as your operations channel | None |
| `DISCORD_API_PROXY` | `api_proxy` | A host, such as `discord-proxy:3000`, that receives API requests in place of `discord.com` | None |
| `DISCORD_API_PROXY_HTTP` | `api_proxy_http` | Reach the proxy over plain HTTP rather than HTTPS | `false` |

```shell
DISCORD_WEBHOOK_URL="https://discord.com/api/webhooks/1234567890/AbCdEf..."
DISCORD_BOT_TOKEN="MTE5..."
```

Both the bot token and a webhook's URL are secrets: anyone with a webhook URL can post to its channel. The `Debug` output of `DiscordConfig`, of a `Route`, and of the `BotToken` and `WebhookUrl` types prints `[redacted]` instead, and errors don't contain them.

The channel builds its client the first time it sends, not at boot, so a missing variable surfaces as an [error](errors.md) on the first send that needs it.

<a name="webhooks-or-a-bot"></a>
### Webhooks or a bot

| | Incoming webhook | Bot |
| --- | --- | --- |
| Setup | A URL per channel, created in the channel's settings | One application with a bot user, invited to each server |
| Configuration | The URL, on the route or in `DISCORD_WEBHOOK_URL` | `DISCORD_BOT_TOKEN`, and a channel or user ID on the route |
| Posts as | Any name and avatar the message sets | The bot's own name and avatar |
| Fits | One or a few channels, such as each team pasting its own webhook URL | Many channels in servers where the bot is a member, and direct messages to users who share a server with it |

Most applications start with webhooks: they need no bot, and a user can paste a webhook URL into a settings page. A bot fits when your application already manages a Discord bot, or sends notifications to each user's direct messages, which a webhook can't do.

<a name="creating-a-webhook"></a>
### Creating a webhook

In Discord, open the channel's settings, choose *Integrations*, then *Webhooks*, and create a webhook. *Copy Webhook URL* gives a URL of the form `https://discord.com/api/webhooks/<id>/<token>`. Store it as `DISCORD_WEBHOOK_URL` for one fixed channel, or on the notifiable for [webhook routes](routing.md#webhooks).

<a name="creating-a-bot"></a>
### Creating a bot

Create an application in the Discord Developer Portal, add a bot to it, and copy the bot's token into `DISCORD_BOT_TOKEN`. Invite the bot to each server with the *View Channels*, *Send Messages*, and *Embed Links* permissions. With Discord's developer mode turned on, right-click a channel and choose *Copy Channel ID* to get the ID a [channel route](routing.md#channels) needs, or a user and *Copy User ID* for a [user route](routing.md#direct-messages).

<a name="sending-through-a-proxy"></a>
### Sending through a proxy

`DISCORD_API_PROXY` sends every API request, for webhooks and for the bot, to another host instead of `discord.com`. It's meant for a server such as twilight's HTTP proxy, which receives Discord's API paths and forwards them; it isn't a general HTTP proxy. Set `DISCORD_API_PROXY_HTTP=true` when the proxy listens on plain HTTP:

```shell
DISCORD_API_PROXY="discord-proxy:3000"
DISCORD_API_PROXY_HTTP=true
```

The same variables point the channel at a local mock server in [tests](testing.md#faking-discord).

<a name="overriding-configuration-in-code"></a>
### Overriding configuration in code

`DiscordServiceProvider` registers the section from the environment before your application's own configuration runs, so you can change a field in `src/app.rs`:

```rust,no_run
use laravel::Application;
use laravel_discord_channel::{DiscordConfig, DiscordServiceProvider};

Application::configure()
    .with_providers(|providers| {
        providers.add(DiscordServiceProvider);
    })
    .with_config(|config, _| {
        config.section_mut::<DiscordConfig>().api_proxy = Some("discord-proxy:3000".to_owned());
    });
```

Read the section anywhere with `laravel::config().section::<DiscordConfig>()`, or take a `Section<DiscordConfig>` argument in a handler. Keep tokens and webhook URLs in the environment, not in code.
