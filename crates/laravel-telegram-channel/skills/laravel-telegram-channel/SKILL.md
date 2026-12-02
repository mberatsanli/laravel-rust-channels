---
name: laravel-telegram-channel
description: Sends Telegram notifications from a Laravel for Rust application with the laravel-telegram-channel crate (a bot posting to chats, groups, and channels). Use when adding or changing a notification with a `#[via(Telegram)]` method, building a `TelegramMessage` with HTML, MarkdownV2, or inline keyboard buttons, storing Telegram chat IDs, setting `TELEGRAM_BOT_TOKEN`, or testing Telegram notifications.
---

# Telegram notifications with laravel-telegram-channel

## Read the installed guides first

The crate ships Markdown guides for the exact version in the application's `Cargo.lock`. From the application's root, print their directory with this skill's script, then read the guide for your task before writing code. Never guess this crate's API.

```sh
sh .agents/skills/laravel-telegram-channel/scripts/docs-path.sh
```

Adjust the path if the skill is installed elsewhere, such as `.claude/skills/`. `<docs>/documentation.md` lists every guide.

| Task | Guide |
| --- | --- |
| Install, `TELEGRAM_*` variables, creating a bot | `installation.md` |
| Build a `TelegramMessage`, parse modes, escaping, keyboards, limits, send or queue | `sending.md` |
| `Receives<Telegram>`, `Route`, per-route bot tokens, finding chat IDs | `routing.md` |
| `TelegramError` variants, Telegram's refusals, retries | `errors.md` |
| Tests | `testing.md` |

Notifications themselves are the framework's: read its `notifications.md` (Package channels) and `testing.md`, which the `writing-laravel-rust-apps` skill locates.

## Rules

- Register `TelegramServiceProvider` in `src/app.rs`. Configure the channel only through `TELEGRAM_BOT_TOKEN` and `TELEGRAM_API_URL`.
- A notifiable implements `Receives<Telegram>` and returns `Option<Route>`, such as `self.telegram_chat_id.map(Route::chat)`. `None` skips the channel.
- The channel sends text only. Don't look for photo, document, or poll support.
- With `.html()` or `.markdown_v2()`, escape every inserted value: `&`, `<`, `>` for HTML, and every MarkdownV2 special character with a backslash. Unescaped text fails with `can't parse entities`. Prefer HTML.
- Keep text within 4,096 characters, markup included, and callback data within 1 to 64 bytes.
- Telegram's refusals are `TelegramError::Rejected { reason }` and `ChatMigrated { chat_id }`; only `Request` may succeed when sent again. A queued send retries refusals too and can't tell you which chat failed, so to clear a blocked user's chat ID, send with `send`, one user at a time, from your own job.
- Never log, print, or hard-code a bot token, and store per-route tokens encrypted. A queued notification stores a route's token in the job payload.
- Test with `notification::fake()` and `sent.message::<Telegram>()`. To test the request, point `TELEGRAM_API_URL` at a local mock server. Tests never call `api.telegram.org`.
