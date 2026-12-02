# Installation and Configuration

- [Introduction](#introduction)
- [Installation](#installation)
- [Configuration](#configuration)
    - [Generating VAPID keys](#generating-vapid-keys)
    - [Checks at boot](#checks-at-boot)
    - [Overriding configuration in code](#overriding-configuration-in-code)

<a name="introduction"></a>
## Introduction

`laravel-webpush-channel` adds a `WebPush` notification channel to Laravel for Rust. It sends browser push notifications with the Web Push protocol: it encrypts each payload as RFC 8291 specifies (`aes128gcm`), signs a VAPID token (RFC 8292) that identifies your server, and posts the result to the push service that the browser chose, such as Mozilla's or Google's.

The cryptography comes from the RustCrypto crates `p256`, `aes-gcm`, `hkdf`, and `sha2`. The request goes out through the framework's HTTP client, so no system OpenSSL is needed and `client::fake()` intercepts it in tests.

The channel plugs into the framework's notifications. Read the framework's `notifications.md` guide first, especially its Package channels section.

<a name="installation"></a>
## Installation

Add the crate to your application:

```shell
cargo add laravel-webpush-channel
```

Then register its service provider in `src/app.rs`:

```rust,no_run
use laravel::Application;
use laravel_webpush_channel::WebPushServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(WebPushServiceProvider);
});
```

The provider loads the [configuration](#configuration) and [checks the VAPID keys](#checks-at-boot) when the application boots. The channel itself needs no registration: a notification uses it through a `#[via(WebPush)]` method, as [Writing Messages](sending.md) shows.

<a name="configuration"></a>
## Configuration

The channel reads these environment variables into the `WebPushConfig` section:

| Variable | Field | Means | Default |
| --- | --- | --- | --- |
| `WEBPUSH_VAPID_PUBLIC_KEY` | `public_key` | The VAPID public key, URL-safe base64, that browsers pass to `pushManager.subscribe` | None |
| `WEBPUSH_VAPID_PRIVATE_KEY` | `private_key` | The VAPID private key, a URL-safe base64 P-256 scalar, that signs each request | None |
| `WEBPUSH_SUBJECT` | `subject` | Who push services may contact about your messages, a `mailto:` or `https:` URL | None |
| `WEBPUSH_TTL` | `ttl` | Seconds a push service keeps a message for an offline browser, unless the message sets its own | `2419200` (28 days) |

Sending needs `WEBPUSH_VAPID_PRIVATE_KEY` and `WEBPUSH_SUBJECT`. Without them, each send fails with `WebPushError::MissingPrivateKey` or `WebPushError::MissingSubject`. `WEBPUSH_VAPID_PUBLIC_KEY` is for your frontend, which passes it to the browser when it [subscribes](subscriptions.md#subscribing-the-browser).

The private key is a secret. The `Debug` output of `WebPushConfig` and of its `VapidPrivateKey` prints `[redacted]` instead of the key, and no error message contains it.

<a name="generating-vapid-keys"></a>
### Generating VAPID keys

Generate one key pair per application and keep it. The `web-push` npm package prints a pair in the format the channel reads:

```shell
npx web-push generate-vapid-keys
```

Put the printed keys in `.env`, with a subject that reaches you:

```shell
WEBPUSH_VAPID_PUBLIC_KEY="<the public key>"
WEBPUSH_VAPID_PRIVATE_KEY="<the private key>"
WEBPUSH_SUBJECT="mailto:ops@example.com"
```

Every browser subscription is bound to the public key it was created with. If you replace the key pair, push services refuse messages to the existing subscriptions, and each browser has to subscribe again.

<a name="checks-at-boot"></a>
### Checks at boot

When `WEBPUSH_VAPID_PRIVATE_KEY` is set, the provider checks it as the application boots, so a bad key stops a deployment instead of failing every message:

- A private key that isn't URL-safe base64 without padding, doesn't decode to 32 bytes, or isn't a valid P-256 scalar fails with `WebPushError::InvalidPrivateKey`.
- A `WEBPUSH_VAPID_PUBLIC_KEY` that doesn't belong to the private key fails with `WebPushError::KeyMismatch`. Browsers subscribed with that public key would refuse every message.

The boot doesn't require `WEBPUSH_SUBJECT`, and it passes when `WEBPUSH_VAPID_PRIVATE_KEY` isn't set.

<a name="overriding-configuration-in-code"></a>
### Overriding configuration in code

`WebPushServiceProvider` registers the section from the environment before your application's own configuration runs, so you can change a field in `src/app.rs`:

```rust,no_run
use laravel::Application;
use laravel_webpush_channel::{WebPushConfig, WebPushServiceProvider};

Application::configure()
    .with_providers(|providers| {
        providers.add(WebPushServiceProvider);
    })
    .with_config(|config, _| {
        config.section_mut::<WebPushConfig>().ttl = 24 * 60 * 60;
    });
```

Read the section anywhere with `laravel::config().section::<WebPushConfig>()`, or take a `Section<WebPushConfig>` argument in a handler.
