---
name: laravel-discord-channel
description: Sends Discord notifications from a Laravel for Rust application with the laravel-discord-channel crate (incoming webhooks, or a bot posting to channels and direct messages). Use when adding or changing a notification with a `#[via(Discord)]` method, building a `DiscordMessage` or embeds, storing Discord webhook URLs, channel IDs, or user IDs, setting the `DISCORD_*` variables, or testing Discord notifications.
---

# Discord notifications with laravel-discord-channel

## Read the installed guides first

The crate ships Markdown guides for the exact version in the application's `Cargo.lock`. From the application's root, print their directory with this skill's script, then read the guide for your task before writing code. Never guess this crate's API.

```sh
sh .agents/skills/laravel-discord-channel/scripts/docs-path.sh
```

Adjust the path if the skill is installed elsewhere, such as `.claude/skills/`. `<docs>/documentation.md` lists every guide.

| Task | Guide |
| --- | --- |
| Install, `DISCORD_*` variables, webhooks or a bot, proxy | `installation.md` |
| Build a `DiscordMessage` and embeds, mentions, limits, send or queue | `sending.md` |
| `Receives<Discord>`, webhook, channel, user (direct message), and configured routes | `routing.md` |
| `DiscordError` variants, Discord's refusals, retries | `errors.md` |
| Tests | `testing.md` |

Notifications themselves are the framework's: read its `notifications.md` (Package channels) and `testing.md`, which the `writing-laravel-rust-apps` skill locates.

## Rules

- Register `DiscordServiceProvider` in `src/app.rs`. Configure the channel only through `DISCORD_BOT_TOKEN`, `DISCORD_WEBHOOK_URL`, `DISCORD_API_PROXY`, and `DISCORD_API_PROXY_HTTP`.
- A notifiable implements `Receives<Discord>` and returns `Option<Route>`: `Route::webhook(url)`, `Route::channel(id)` (needs `DISCORD_BOT_TOKEN`), `Route::user(id)` (a direct message from the bot; needs `DISCORD_BOT_TOKEN`), or `Route::configured()` (needs `DISCORD_WEBHOOK_URL`). `None` skips the channel.
- `Route::user` takes the user's Discord ID, not a channel ID. Discord refuses a user who shares no server with the bot or doesn't accept its direct messages, with `Rejected` code `50007`. Don't use it to announce something to many users; post to a channel.
- `username` and `avatar_url` only apply to webhooks; a bot posts as itself, in channels and direct messages alike.
- Mentions in content ping (`@everyone`, `@here`, `<@id>`). Strip them from user-supplied text, or put that text in an embed.
- Keep content within 2,000 characters and embeds within Discord's limits; `sending.md` lists them.
- Discord's refusals are `DiscordError::Rejected { status, code, .. }`, such as code `10015` for a deleted webhook; only `Request` may succeed when sent again. A queued send retries refusals too and can't tell you which route failed, so to clear a deleted webhook, send with `send`, one notifiable at a time, from your own job.
- A webhook URL and the bot token are secrets. Never log, print, or hard-code them, and store webhook URLs encrypted. A queued notification stores a webhook route's URL in the job payload.
- Test with `notification::fake()` and `sent.message::<Discord>()`. To test the request, point `DISCORD_API_PROXY` at a local mock server's address with `DISCORD_API_PROXY_HTTP=true`. Tests never call `discord.com`.
