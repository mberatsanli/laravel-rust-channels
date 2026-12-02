---
name: laravel-webpush-channel
description: Sends browser push notifications from a Laravel for Rust application with the laravel-webpush-channel crate (Web Push with VAPID). Use when adding or changing a notification with a `#[via(WebPush)]` method, storing or deleting browser push subscriptions, writing the service worker or the subscribe code, setting the `WEBPUSH_*` variables, or testing Web Push notifications.
---

# Web Push notifications with laravel-webpush-channel

## Read the installed guides first

The crate ships Markdown guides for the exact version in the application's `Cargo.lock`. From the application's root, print their directory with this skill's script, then read the guide for your task before writing code. Never guess this crate's API.

```sh
sh .agents/skills/laravel-webpush-channel/scripts/docs-path.sh
```

Adjust the path if the skill is installed elsewhere, such as `.claude/skills/`. `<docs>/documentation.md` lists every guide.

| Task | Guide |
| --- | --- |
| Install, `WEBPUSH_*` variables, VAPID keys, boot checks | `installation.md` |
| Build a `WebPushMessage`, payload, limits, send or queue | `sending.md` |
| `Receives<WebPush>`, `Subscription`, several browsers per user | `routing.md` |
| Subscribe code, storing subscriptions, the service worker | `subscriptions.md` |
| `WebPushError` variants, gone subscriptions, retries | `errors.md` |
| Tests | `testing.md` |

Notifications themselves are the framework's: read its `notifications.md` (Package channels) and `testing.md`, which the `writing-laravel-rust-apps` skill locates.

## Rules

- Register `WebPushServiceProvider` in `src/app.rs`. Configure the channel only through `WEBPUSH_VAPID_PUBLIC_KEY`, `WEBPUSH_VAPID_PRIVATE_KEY`, `WEBPUSH_SUBJECT`, and `WEBPUSH_TTL`.
- A notifiable implements `Receives<WebPush>` and returns `Option<Subscription>`. `None` skips the channel. A user with several browsers needs one notifiable per subscription, such as a `PushSubscription` model.
- Build messages with `WebPushMessage::new(title)` and its builder methods. Keep the payload under 3,993 bytes: put IDs in `data`, not whole records.
- Never log, print, or `{:?}`-format a subscription's endpoint or keys, its stored JSON, or the VAPID private key. Never send the private key to the browser.
- Accept only `https://` endpoints on known push service hosts from the browser, and keep one row per endpoint.
- When a send fails with `WebPushError::SubscriptionGone`, delete that subscription. A queued send retries it and can't tell you which one failed, so send with `send`, one subscription at a time, from your own job.
- Test with `notification::fake()` and `sent.message::<WebPush>()`. Use `client::fake()` to fake the push service. Tests never call a real push service.
