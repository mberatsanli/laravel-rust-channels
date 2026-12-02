# Changelog

Notable changes to `laravel-discord-channel`. A `0.y.z` release bumps `y` for a breaking change and `z` otherwise.

## 0.1.0 (unreleased)

The first release.

- `Discord` is a notification channel that sends a `DiscordMessage`, with text content and up to ten `Embed`s, through `twilight-http` 0.18. twilight's types stay out of the crate's API.
- `Route::webhook(url)` executes an incoming webhook. `Route::configured()` executes the webhook in `DISCORD_WEBHOOK_URL`.
- `Route::channel(id)` posts to a channel as the bot in `DISCORD_BOT_TOKEN`.
- `Route::user(id)` sends a user a direct message as the bot. Each send opens the bot's direct message channel with the user, which Discord creates once and returns after that, then posts to it as `Route::channel` does. The channel ID isn't cached between sends.
- `DiscordServiceProvider` registers `DiscordConfig` and one shared client, which tracks Discord's rate limits across every message. `DISCORD_API_PROXY` and `DISCORD_API_PROXY_HTTP` send API requests to a proxy, or to a mock server in tests.
- The `check` hook rejects a message Discord would refuse, such as content over 2,000 characters, more than 10 embeds, or more than 6,000 embed characters in all, with `DiscordError::InvalidMessage`, before anything is sent.
- `DiscordError::Rejected { status, code, .. }` is a refusal that sending again can't fix, such as code `10015` for a deleted webhook or `50007` for a user who doesn't accept the bot's direct messages. `DiscordError::Request` is a failure that a later attempt may get past. A channel or user route without `DISCORD_BOT_TOKEN` fails with `MissingBotToken`, and an ID of `0` with `InvalidChannelId` or `InvalidUserId`.
- Errors, logs, and `Debug` output never contain the bot token or a webhook's URL.
- Guides in `docs/`, shipped in the crate so they match the installed version: installation and configuration, writing messages, routing notifications, failures and errors, and testing. Their Rust examples compile as doctests.
- An Agent Skill in `skills/laravel-discord-channel/`, also shipped in the crate, that points coding agents at the installed guides. Install it with `npx skills add sanlilab/laravel-rust-channels --skill laravel-discord-channel`.
