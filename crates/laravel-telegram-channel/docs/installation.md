# Installation and Configuration

- [Introduction](#introduction)
- [Installation](#installation)
- [Configuration](#configuration)
    - [Creating a bot](#creating-a-bot)
    - [A self-hosted Bot API server](#a-self-hosted-bot-api-server)
    - [Overriding configuration in code](#overriding-configuration-in-code)

<a name="introduction"></a>
## Introduction

`laravel-telegram-channel` adds a `Telegram` notification channel to Laravel for Rust. It sends text messages, with optional formatting and inline keyboard buttons, to Telegram chats through a bot. It wraps `teloxide-core` 0.13, the client underneath the `teloxide` bot framework, and keeps teloxide's types out of its own API.

The channel sends notifications; it doesn't receive updates or answer button presses. A bot that reacts to callback buttons needs a webhook or a polling loop of its own.

The channel plugs into the framework's notifications. Read the framework's `notifications.md` guide first, especially its Package channels section.

<a name="installation"></a>
## Installation

Add the crate to your application:

```shell
cargo add laravel-telegram-channel
```

Then register its service provider in `src/app.rs`:

```rust,no_run
use laravel::Application;
use laravel_telegram_channel::TelegramServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(TelegramServiceProvider);
});
```

The provider loads the [configuration](#configuration) and registers one shared HTTP client for every bot token the application sends with. A notification uses the channel through a `#[via(Telegram)]` method, as [Writing Messages](sending.md) shows.

<a name="configuration"></a>
## Configuration

The channel reads these environment variables into the `TelegramConfig` section:

| Variable | Field | Means | Default |
| --- | --- | --- | --- |
| `TELEGRAM_BOT_TOKEN` | `bot_token` | The bot token that `@BotFather` gave you | None |
| `TELEGRAM_API_URL` | `api_url` | The Bot API's base URL, such as a self-hosted Bot API server | `https://api.telegram.org` |

```shell
TELEGRAM_BOT_TOKEN="123456789:AAE..."
```

A [route](routing.md#sending-as-another-bot) can carry a token of its own, which it uses instead of `TELEGRAM_BOT_TOKEN`. A send with neither fails with `TelegramError::MissingToken`.

The bot token is a secret. The `Debug` output of `TelegramConfig`, of a `Route`, and of the `BotToken` type prints `[redacted]` instead of the token, and errors don't contain it.

The channel builds its client the first time it sends, not at boot, so a `TELEGRAM_API_URL` that isn't a URL fails the first send with `TelegramError::InvalidApiUrl`.

<a name="creating-a-bot"></a>
### Creating a bot

Telegram creates bots through its own bot, `@BotFather`. Send it `/newbot`, choose a name and a username, and it replies with the token. Set that token as `TELEGRAM_BOT_TOKEN`.

A bot can't start a conversation. It can message a user only after the user has opened a chat with the bot and pressed Start, and it can post in a group or channel only after someone adds it there, as an administrator for channels. [Routing Notifications](routing.md#finding-a-chat-id) describes how to find the chat ID to store.

<a name="a-self-hosted-bot-api-server"></a>
### A self-hosted Bot API server

If you run Telegram's Bot API server yourself, point the channel at it with `TELEGRAM_API_URL`:

```shell
TELEGRAM_API_URL="http://telegram-bot-api:8081"
```

The channel then posts to `<TELEGRAM_API_URL>/bot<token>/SendMessage`. The same variable points the channel at a local mock server in [tests](testing.md#faking-the-bot-api).

<a name="overriding-configuration-in-code"></a>
### Overriding configuration in code

`TelegramServiceProvider` registers the section from the environment before your application's own configuration runs, so you can change a field in `src/app.rs`:

```rust,no_run
use laravel::Application;
use laravel_telegram_channel::{TelegramConfig, TelegramServiceProvider};

Application::configure()
    .with_providers(|providers| {
        providers.add(TelegramServiceProvider);
    })
    .with_config(|config, _| {
        config.section_mut::<TelegramConfig>().api_url = "http://telegram-bot-api:8081".to_owned();
    });
```

Read the section anywhere with `laravel::config().section::<TelegramConfig>()`, or take a `Section<TelegramConfig>` argument in a handler. Keep the token itself in the environment, not in code: `BotToken::new` wraps a token, and nothing reads it back out.
