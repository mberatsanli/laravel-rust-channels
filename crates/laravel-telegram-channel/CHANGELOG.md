# Changelog

Notable changes to `laravel-telegram-channel`. A `0.y.z` release bumps `y` for a breaking change and `z` otherwise.

## 0.1.0 (2026-12-03)

The first release.

- `Telegram` is a notification channel that sends a `TelegramMessage` through the Bot API with `teloxide-core`. teloxide's types stay out of the crate's API.
- `TelegramMessage` takes plain text, HTML (`html()`) or MarkdownV2 (`markdown_v2()`), rows of inline keyboard buttons (`Button::url`, `Button::callback`), and the `silent()`, `protected()` and `without_link_preview()` options.
- `Route::chat(id)` sends to a chat ID and `Route::username(name)` to a public channel or group by username. A route's `.token(token)` sends it through another bot.
- `TelegramServiceProvider` reads `TELEGRAM_BOT_TOKEN` and `TELEGRAM_API_URL`, the latter for a self-hosted Bot API server or a mock server in tests.
- The `check` hook rejects a message Telegram would refuse, such as text over 4,096 characters or callback data over 64 bytes, with `TelegramError::InvalidMessage`, before anything is sent.
- `TelegramError::Rejected { reason }` is a refusal that sending again can't fix, such as a chat that doesn't exist or a bot the user blocked. `ChatMigrated { chat_id }` carries the new ID of a group that became a supergroup. `Request` is a failure that a later attempt may get past.
- Errors, logs, and `Debug` output never contain a bot token.
- Guides in `docs/`, shipped in the crate so they match the installed version: installation and configuration, writing messages, routing notifications, failures and errors, and testing. Their Rust examples compile as doctests.
- An Agent Skill in `skills/laravel-telegram-channel/`, also shipped in the crate, that points coding agents at the installed guides. Install it with `npx skills add sanlilab/laravel-rust-channels --skill laravel-telegram-channel`.
