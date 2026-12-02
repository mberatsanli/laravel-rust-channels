# laravel-webpush-channel

<a href="https://sanlilab.dev">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-dark.svg">
    <img alt="Made by SanliLab" src="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-light.svg" height="32">
  </picture>
</a>

Community notification channel for [Laravel for Rust](https://github.com/laravel/rust-framework) that sends browser push notifications with the Web Push protocol and VAPID. The channel encrypts each payload as RFC 8291 specifies (`aes128gcm`) and signs a VAPID token (RFC 8292) with the [RustCrypto](https://github.com/RustCrypto) crates [`p256`](https://crates.io/crates/p256), [`aes-gcm`](https://crates.io/crates/aes-gcm), [`hkdf`](https://crates.io/crates/hkdf), and [`sha2`](https://crates.io/crates/sha2). It sends the request through the framework's HTTP client and needs no system OpenSSL.

## Installation

```shell
cargo add laravel-webpush-channel
```

Register the provider in `src/app.rs`:

```rust,no_run
use laravel::Application;
use laravel_webpush_channel::WebPushServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(WebPushServiceProvider);
});
```

Then generate a VAPID key pair with `npx web-push generate-vapid-keys` and set `WEBPUSH_VAPID_PUBLIC_KEY`, `WEBPUSH_VAPID_PRIVATE_KEY`, and `WEBPUSH_SUBJECT` (a `mailto:` or `https:` URL). The application won't boot when the private key is invalid or the public key doesn't belong to it.

## Example

A notifiable returns the browser subscription it receives messages at, and a notification builds the message with a `#[via(WebPush)]` method:

```rust
use laravel::notification;
use laravel::notification::Receives;
use laravel_webpush_channel::{Subscription, WebPush, WebPushMessage};

pub struct User {
    pub push_subscription: Option<Subscription>,
}

impl Receives<WebPush> for User {
    fn route(&self) -> Option<Subscription> {
        self.push_subscription.clone()
    }
}

pub struct InvoicePaid {
    pub invoice_id: i64,
}

#[notification]
impl InvoicePaid {
    #[via(WebPush)]
    fn web_push(&self, _user: &User) -> WebPushMessage {
        WebPushMessage::new("Invoice paid")
            .body(format!("Invoice #{} is paid.", self.invoice_id))
            .url(format!("/invoices/{}", self.invoice_id))
    }
}
```

A `Subscription` deserializes from the browser's `PushSubscription.toJSON()`. Before anything is sent, the channel rejects messages a push service or browser would refuse, such as a payload over 3,993 bytes, with [`WebPushError::InvalidMessage`]. When the push service answers `404` or `410`, the send fails with [`WebPushError::SubscriptionGone`], and you delete the subscription.

## Documentation

The guides cover every option, error, and limit. They ship inside the crate, in its `docs/` directory, so the copy in your Cargo registry matches the version in your `Cargo.lock`.

- [Installation and Configuration](https://github.com/sanlilab/laravel-rust-channels/blob/main/crates/laravel-webpush-channel/docs/installation.md): variables, VAPID keys, and the boot checks.
- [Writing Messages](https://github.com/sanlilab/laravel-rust-channels/blob/main/crates/laravel-webpush-channel/docs/sending.md): every message option, the payload, the limits, and the request the channel sends.
- [Routing Notifications](https://github.com/sanlilab/laravel-rust-channels/blob/main/crates/laravel-webpush-channel/docs/routing.md): subscriptions, `Receives<WebPush>`, and users with several browsers.
- [Subscriptions and the Service Worker](https://github.com/sanlilab/laravel-rust-channels/blob/main/crates/laravel-webpush-channel/docs/subscriptions.md): subscribing the browser, storing subscriptions, and the service worker.
- [Failures and Errors](https://github.com/sanlilab/laravel-rust-channels/blob/main/crates/laravel-webpush-channel/docs/errors.md): each error, deleting gone subscriptions, and queued retries.
- [Testing](https://github.com/sanlilab/laravel-rust-channels/blob/main/crates/laravel-webpush-channel/docs/testing.md): the notification fake and faking the push service.

## Agent skill

The crate also ships an [Agent Skill](https://agentskills.io) that points coding agents at the guides for your installed version and lists the rules they most often get wrong. Install it into your application with:

```shell
npx skills add sanlilab/laravel-rust-channels --skill laravel-webpush-channel
```

## License

MIT
