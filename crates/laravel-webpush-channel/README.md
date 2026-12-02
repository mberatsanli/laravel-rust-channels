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

## Configuration

| Variable | Means | Default |
| --- | --- | --- |
| `WEBPUSH_VAPID_PUBLIC_KEY` | The VAPID public key that browsers pass to `pushManager.subscribe` | None |
| `WEBPUSH_VAPID_PRIVATE_KEY` | The VAPID private key, a URL-safe base64 P-256 scalar | None |
| `WEBPUSH_SUBJECT` | Who push services may contact, as in `mailto:ops@example.com` | None |
| `WEBPUSH_TTL` | Seconds a push service keeps a message for an offline browser | `2419200` (28 days) |

Generate a key pair with `npx web-push generate-vapid-keys`. The application won't boot when the private key isn't a valid key, or when the public key doesn't belong to it.

## Sending

Store the browser's `PushSubscription.toJSON()` and deserialize it into a [`Subscription`]. A notification builds the message with a `#[via(WebPush)]` method:

```rust
use laravel::notification;
use laravel::notification::Receives;
use laravel_webpush_channel::{Action, Subscription, Urgency, WebPush, WebPushMessage};

pub struct User {
    pub push_subscription: Option<String>,
}

impl Receives<WebPush> for User {
    fn route(&self) -> Option<Subscription> {
        serde_json::from_str(self.push_subscription.as_deref()?).ok()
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
            .icon("/icons/invoice.png")
            .url(format!("/invoices/{}", self.invoice_id))
            .action(Action::new("view", "View invoice"))
            .urgency(Urgency::High)
    }
}
```

The service worker receives the payload as JSON with the Notification API's options and a `data` object:

```js
self.addEventListener('push', (event) => {
    const payload = event.data.json();

    event.waitUntil(self.registration.showNotification(payload.title, payload));
});
```

Before anything is sent, the channel rejects an empty title, payloads over 3,993 bytes, `renotify` without a `tag`, and topics that aren't at most 32 URL-safe base64 characters, with [`WebPushError::InvalidMessage`]. Every push service accepts a 4,096-byte body, and the encryption adds 103 bytes to the payload, so 3,993 bytes is the largest payload that every push service delivers.

Each request carries the encrypted payload as one `aes128gcm` record, with a fresh key and salt per message. Its headers are `TTL`, `Content-Encoding: aes128gcm`, and `Authorization: vapid t=<token>, k=<public key>`, plus `Urgency` and `Topic` when the message sets them. The token is an ES256 JWT whose `aud` is the endpoint's origin, port included, whose `exp` is 12 hours ahead, and whose `sub` is `WEBPUSH_SUBJECT`.

When the push service answers `404` or `410`, the browser dropped the subscription and the send fails with [`WebPushError::SubscriptionGone`]. Find it in the error's chain and delete the subscription:

```rust
use laravel_webpush_channel::WebPushError;

fn is_gone(error: &laravel::Error) -> bool {
    error
        .chain()
        .any(|source| matches!(source.downcast_ref(), Some(WebPushError::SubscriptionGone { .. })))
}
```

## Testing

The framework's notification fake records the message instead of sending it:

```rust
# use laravel::notification;
# use laravel::notification::Receives;
# use laravel_webpush_channel::{Subscription, WebPush, WebPushMessage};
# pub struct User { pub push_subscription: Option<Subscription> }
# impl Receives<WebPush> for User {
#     fn route(&self) -> Option<Subscription> { self.push_subscription.clone() }
# }
# pub struct InvoicePaid { pub invoice_id: i64 }
# #[notification]
# impl InvoicePaid {
#     #[via(WebPush)]
#     fn web_push(&self, _user: &User) -> WebPushMessage { WebPushMessage::new("Invoice paid") }
# }
async fn paying_an_invoice_notifies_the_browser(user: &User) -> laravel::Result<()> {
    let notifications = notification::fake();

    notification::to(user).send(InvoicePaid { invoice_id: 42 }).await?;

    notifications.assert_sent_to_where::<InvoicePaid>(user, |sent| {
        sent.message::<WebPush>().is_some_and(|message| message.title == "Invoice paid")
    });
    Ok(())
}
```

## License

MIT
