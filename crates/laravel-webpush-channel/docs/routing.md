# Routing Notifications

- [Introduction](#introduction)
- [Subscriptions](#subscriptions)
    - [Storing a subscription](#storing-a-subscription)
- [Implementing `Receives<WebPush>`](#implementing-receives)
- [One user, many browsers](#one-user-many-browsers)
- [Queued messages](#queued-messages)

<a name="introduction"></a>
## Introduction

A Web Push message goes to one browser's push subscription. A notifiable, such as a `User`, says which subscription receives its messages by implementing `Receives<WebPush>`, whose `route` method returns a `Subscription`, or `None` to skip Web Push for that notifiable.

<a name="subscriptions"></a>
## Subscriptions

A `Subscription` is what a browser returns from `pushManager.subscribe`: the push service's endpoint URL, and the `p256dh` and `auth` keys that the channel encrypts messages with. It has the shape of the browser's `PushSubscription.toJSON()`, so the JSON your frontend posts deserializes into it:

```rust
use laravel_webpush_channel::Subscription;

const FROM_THE_BROWSER: &str = r#"{
    "endpoint": "https://updates.push.services.mozilla.com/wpush/v2/gAAAAABh",
    "expirationTime": null,
    "keys": {
        "p256dh": "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4",
        "auth": "BTBZMqHH6r4Tts7J_aSIgg"
    }
}"#;

let subscription: Result<Subscription, _> = serde_json::from_str(FROM_THE_BROWSER);

assert!(subscription.is_ok());
```

Fields other than `endpoint` and `keys`, such as `expirationTime`, are ignored. You can also build one from its parts with `Subscription::new(endpoint, p256dh, auth)`.

Deserializing doesn't check the keys. A malformed endpoint or key fails when a message is sent to it, with `WebPushError::Encryption`.

The endpoint and keys let anyone send notifications to that browser, so the `Debug` output of a `Subscription` prints only the push service's host, such as `Subscription { host: "updates.push.services.mozilla.com", .. }`, and no error message contains the endpoint.

<a name="storing-a-subscription"></a>
### Storing a subscription

`Subscription` implements `Serialize` and `Deserialize`, so store it as JSON in a text column and parse it back:

```rust
use laravel_webpush_channel::Subscription;

fn to_column(subscription: &Subscription) -> serde_json::Result<String> {
    serde_json::to_string(subscription)
}

fn from_column(column: &str) -> serde_json::Result<Subscription> {
    serde_json::from_str(column)
}
```

Or store the endpoint and both keys in columns of their own and call `Subscription::new` in `route`. Either way, make the endpoint unique: it identifies one subscription in one browser, and [Subscriptions and the Service Worker](subscriptions.md#storing-the-subscription) shows how to keep one row per endpoint.

<a name="implementing-receives"></a>
## Implementing `Receives<WebPush>`

Suppose your users table has a nullable `push_subscription` text column holding the JSON. `route` parses it, and returns `None` when the user hasn't subscribed:

```rust
use laravel::notification::Receives;
use laravel_webpush_channel::{Subscription, WebPush};

pub struct User {
    pub push_subscription: Option<String>,
}

impl Receives<WebPush> for User {
    fn route(&self) -> Option<Subscription> {
        serde_json::from_str(self.push_subscription.as_deref()?).ok()
    }
}
```

When `route` returns `None`, the send skips Web Push for that notifiable without an error, and the notification's other channels still go out. A notifiable needs `Receives<WebPush>` for every notification it receives that has a `#[via(WebPush)]` method; without it, the send doesn't compile.

`route` can't fail or wait, so load what it needs onto the notifiable before you send.

<a name="one-user-many-browsers"></a>
## One user, many browsers

`route` returns one subscription, but a user may subscribe on a laptop, a phone, and a work computer. To reach every browser, make each subscription a notifiable of its own, such as a `PushSubscription` model with a `user_id`, and send to all of a user's subscriptions at once:

```rust
use laravel::notification;
use laravel::notification::Receives;
use laravel_webpush_channel::{Subscription, WebPush, WebPushMessage};

pub struct PushSubscription {
    pub user_id: i64,
    pub endpoint: String,
    pub p256dh: String,
    pub auth: String,
}

impl Receives<WebPush> for PushSubscription {
    fn route(&self) -> Option<Subscription> {
        Some(Subscription::new(&self.endpoint, &self.p256dh, &self.auth))
    }
}

pub struct InvoicePaid {
    pub invoice_id: i64,
}

#[notification]
impl InvoicePaid {
    #[via(WebPush)]
    fn web_push(&self, _subscription: &PushSubscription) -> WebPushMessage {
        WebPushMessage::new(format!("Invoice #{} is paid", self.invoice_id))
    }
}

pub async fn notify_every_browser(subscriptions: &[PushSubscription]) -> laravel::Result<()> {
    notification::to(subscriptions).queue(InvoicePaid { invoice_id: 42 }).await?;

    Ok(())
}
```

Each subscription then fails or succeeds on its own, and you can delete exactly the one the push service reports as [gone](errors.md#deleting-gone-subscriptions).

<a name="queued-messages"></a>
## Queued messages

When you queue a notification, each job stores its route and message as JSON in the queue's payload, so the worker can send them later. For Web Push, the route is the whole subscription, endpoint and keys included. Treat your queue's storage, such as the `jobs` and `failed_jobs` tables or Redis, with the same care as the table that holds the subscriptions.

The channel's queued jobs are named `laravel-webpush-channel.send.v1`. The name doesn't change when the crate's modules move, so jobs already in the queue keep running after you upgrade.
