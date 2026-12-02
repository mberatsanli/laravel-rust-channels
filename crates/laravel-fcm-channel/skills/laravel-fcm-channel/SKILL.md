---
name: laravel-fcm-channel
description: Sends push notifications to Android, iOS, and web apps from a Laravel for Rust application with the laravel-fcm-channel crate (Firebase Cloud Messaging HTTP v1). Use when adding or changing a notification with a `#[via(Fcm)]` method, building an `FcmMessage` with Android, APNs, or web push options, storing FCM registration tokens or topics, configuring Firebase credentials, or testing FCM notifications.
---

# FCM notifications with laravel-fcm-channel

## Read the installed guides first

The crate ships Markdown guides for the exact version in the application's `Cargo.lock`. From the application's root, print their directory with this skill's script, then read the guide for your task before writing code. Never guess this crate's API.

```sh
sh .agents/skills/laravel-fcm-channel/scripts/docs-path.sh
```

Adjust the path if the skill is installed elsewhere, such as `.claude/skills/`. `<docs>/documentation.md` lists every guide.

| Task | Guide |
| --- | --- |
| Install, `FCM_*` variables, service account credentials, the project | `installation.md` |
| Build an `FcmMessage`, notification or data messages, limits, send or queue | `sending.md` |
| `AndroidConfig`, `ApnsConfig`, `WebpushConfig` | `platforms.md` |
| `Receives<Fcm>`, device tokens, topics, conditions | `routing.md` |
| `FcmError` variants, FCM's refusals, stale tokens, retries | `errors.md` |
| Tests | `testing.md` |

Notifications themselves are the framework's: read its `notifications.md` (Package channels) and `testing.md`, which the `writing-laravel-rust-apps` skill locates.

## Rules

- Register `FcmServiceProvider` in `src/app.rs`. Configure the channel only through `FCM_CREDENTIALS`, `FCM_PROJECT_ID`, and `FCM_API_URL`. Never commit the service account key file or log its contents.
- A notifiable implements `Receives<Fcm>` and returns `Option<Route>`: `Route::token`, `Route::topic`, or `Route::condition`. `None` skips the channel. A user with several devices needs one notifiable per device.
- `FcmMessage::notification(title, body)` shows a notification; `FcmMessage::new()` starts a data-only message. Data values are strings, and keys `from`, `notification`, `message_type`, `google*`, and `gcm*` are reserved.
- Keep the message under 4,096 bytes of JSON, and web push links on `https://`.
- FCM's refusals are `laravel::http::client::Error`s, not `FcmError`s. When FCM answers `404` (`UNREGISTERED`), delete that token. A queued send can't tell you which token failed, so send with `send`, one device at a time, from your own job.
- Test with `notification::fake()` and `sent.message::<Fcm>()`; it needs no credentials. Tests never call Google or FCM.
