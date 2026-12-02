# Changelog

Notable changes to `laravel-webpush-channel`. A `0.y.z` release bumps `y` for a breaking change and `z` otherwise.

## 0.1.1 (unreleased)

The API is the same as in 0.1.0. One behavior changed:

- A subscription whose endpoint isn't an `http` or `https` URL, such as `ftp://` or `wss://`, now fails with `WebPushError::Encryption` before anything is sent, as that error's message always said. It used to fail with `WebPushError::Unreachable`, which says a later attempt may succeed, although the framework's HTTP client can't post to such an endpoint at all.

The rest is documentation:

- Guides in `docs/`, shipped in the crate so they match the installed version: installation and configuration, writing messages, routing notifications, subscriptions and the service worker, failures and errors, and testing. Their Rust examples compile as doctests.
- An Agent Skill in `skills/laravel-webpush-channel/`, also shipped in the crate, that points coding agents at the installed guides with `scripts/docs-path.sh`. Install it with `npx skills add sanlilab/laravel-rust-channels --skill laravel-webpush-channel`.
- The README is now a short front page that links each guide.
- The errors guide says, for each `WebPushError`, whether sending the same message again can succeed. It also says that a queued delivery retries every error, `SubscriptionGone` and a `4xx` `Rejected` included, because the framework gives a package channel no supported way to end its delivery at the first attempt without putting the endpoint in the error.

## 0.1.0 (2026-12-02)

The first release.

- `WebPush` is a notification channel that sends a `WebPushMessage` to a browser's `Subscription` through the framework's HTTP client.
- Each payload is encrypted as RFC 8291 specifies, in one `aes128gcm` record (RFC 8188), with a fresh P-256 key and salt per message.
- Each request carries a VAPID token (RFC 8292). The token is an ES256 JWT whose `aud` is the endpoint's origin, port included, whose `exp` is 12 hours ahead, and whose `sub` is `WEBPUSH_SUBJECT`.
- Requests always send `TTL`. They send `Urgency` and `Topic` when the message sets them.
- The `check` hook rejects an empty title, `renotify` without a `tag`, a topic that isn't at most 32 URL-safe base64 characters, and a payload over 3,993 bytes, the most that fits in the 4,096-byte body every push service accepts.
- `WebPushServiceProvider` registers `WebPushConfig` and stops the boot when the VAPID private key is invalid or the public key doesn't belong to it.
- A `404` or `410` from the push service fails with `WebPushError::SubscriptionGone`. Errors, logs, and `Debug` output never contain the endpoint, the VAPID private key, or the subscription's keys.
- The cryptography comes from the RustCrypto crates `p256` 0.14, `aes-gcm` 0.11, `hkdf` 0.13, and `sha2` 0.11. No system OpenSSL is needed.
