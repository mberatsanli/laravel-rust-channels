# laravel-webpush-channel

Community notification channel for [Laravel for Rust](https://github.com/laravel/rust-framework): send browser push notifications with the Web Push protocol and VAPID. Payloads are encrypted (`aes128gcm`) and signed with [`web-push`](https://crates.io/crates/web-push) 0.11.0, then sent through the framework's HTTP client.

## Installation

```shell
cargo add laravel-webpush-channel
```

Register the provider in `src/app.rs`:

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(laravel_webpush_channel::WebPushServiceProvider);
    })
```

## Configuration

| Variable | Means | Default |
| --- | --- | --- |
| `WEBPUSH_VAPID_PUBLIC_KEY` | The VAPID public key that browsers pass to `pushManager.subscribe` | None |
| `WEBPUSH_VAPID_PRIVATE_KEY` | The VAPID private key, a URL-safe base64 P-256 scalar | None |
| `WEBPUSH_SUBJECT` | Who push services may contact, as in `mailto:ops@example.com` | None |
| `WEBPUSH_TTL` | Seconds a push service keeps a message for an offline browser | `2419200` (28 days) |

Generate a key pair with `npx web-push generate-vapid-keys`. When both keys are set, the application won't boot if the public key doesn't belong to the private key.

## Routing

Store the browser's `PushSubscription.toJSON()` and deserialize it into a `Subscription`:

```rust
use laravel::notification::Receives;
use laravel_webpush_channel::{Subscription, WebPush};

impl Receives<WebPush> for User {
    fn route(&self) -> Option<Subscription> {
        serde_json::from_str(self.push_subscription.as_deref()?).ok()
    }
}
```

## Sending

```rust
use laravel::notification;
use laravel_webpush_channel::{Action, Urgency, WebPush, WebPushMessage};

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

Before anything is sent, the channel rejects an empty title, payloads over 3,052 bytes, `renotify` without a `tag`, and topics that aren't at most 32 URL-safe base64 characters, with a `WebPushError::InvalidMessage`.

When the push service answers `404` or `410`, the browser dropped the subscription and the send fails with `WebPushError::SubscriptionGone`; find it in the error's chain and delete the subscription.

## Testing

```rust
let notifications = notification::fake();

notification::to(&user).send(InvoicePaid { invoice_id: 42 }).await?;

notifications.assert_sent_to_where::<InvoicePaid>(&user, |sent| {
    sent.message::<WebPush>().is_some_and(|message| message.title == "Invoice paid")
});
```

## License

MIT
