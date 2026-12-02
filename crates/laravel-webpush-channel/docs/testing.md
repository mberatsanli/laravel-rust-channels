# Testing

- [Introduction](#introduction)
- [Faking notifications](#faking-notifications)
    - [Inspecting the message](#inspecting-the-message)
    - [Invalid messages fail under the fake](#invalid-messages-fail-under-the-fake)
- [Faking the push service](#faking-the-push-service)

<a name="introduction"></a>
## Introduction

Most tests should check that your code sent a notification with the right message, not that a push service delivered it. The framework's `notification::fake()` records notifications instead of sending them, and you inspect the `WebPushMessage` each one built. To test how your code handles the push service's answers, such as [deleting a gone subscription](errors.md#deleting-gone-subscriptions), fake the push service with the framework's HTTP client fake instead.

The examples use the `User`, `PushSubscription`, `InvoicePaid`, and `notify` items from [Writing Messages](sending.md), [Routing Notifications](routing.md), and [Failures and Errors](errors.md). The framework's `testing.md` and `notifications.md` guides cover the rest of the test setup.

<a name="faking-notifications"></a>
## Faking notifications

Call `notification::fake()` before the code that sends, then assert on what it recorded. `message::<WebPush>()` returns the message built for the notifiable, or `None` when the notification skipped Web Push for it:

```rust
use laravel::notification;
use laravel::testing::prelude::*;
use laravel_webpush_channel::{Subscription, WebPush};

#[laravel::test]
async fn paying_an_invoice_notifies_the_browser(_app: Application) -> laravel::Result<()> {
    let subscription = Subscription::new("https://push.example.com/send/1", "p256dh", "auth");
    let user = User { push_subscription: Some(subscription) };
    let notifications = notification::fake();

    notification::to(&user).send(InvoicePaid { invoice_id: 42 }).await?;

    notifications.assert_sent_to_where::<InvoicePaid>(&user, |sent| {
        sent.message::<WebPush>()
            .is_some_and(|message| message.body.as_deref() == Some("Invoice #42 is paid."))
    });

    Ok(())
}
```

The test takes an `Application` argument even though it doesn't use it, so it runs inside the application, where `notification::fake()` and `send` work.

The fake records queued notifications too, so the same assertions work when your code calls `queue`. `sent.queued()` tells you which it was. A notifiable whose `route` returns `None` gets no Web Push message: `message::<WebPush>()` is `None` for it, and if no channel reached it, `notifications.assert_not_sent_to::<InvoicePaid>(&user)` passes.

<a name="inspecting-the-message"></a>
### Inspecting the message

`WebPushMessage`'s fields are public, so a predicate can read any option: `title`, `body`, `icon`, `badge`, `image`, `tag`, `require_interaction`, `silent`, `renotify`, `actions`, `data`, `ttl`, `urgency`, and `topic`. To check exactly what the service worker receives, compare `payload()`:

```rust
use laravel::notification;
use laravel::testing::prelude::*;
use laravel_webpush_channel::{Subscription, WebPush};
use serde_json::json;

#[laravel::test]
async fn the_message_opens_the_invoice(_app: Application) -> laravel::Result<()> {
    let subscription = Subscription::new("https://push.example.com/send/1", "p256dh", "auth");
    let user = User { push_subscription: Some(subscription) };
    let notifications = notification::fake();

    notification::to(&user).send(InvoicePaid { invoice_id: 42 }).await?;

    notifications.assert_sent_to_where::<InvoicePaid>(&user, |sent| {
        sent.message::<WebPush>().is_some_and(|message| {
            message.payload()["data"] == json!({ "url": "/invoices/42" })
                && message.icon.as_deref() == Some("/icons/invoice.png")
        })
    });

    Ok(())
}
```

<a name="invalid-messages-fail-under-the-fake"></a>
### Invalid messages fail under the fake

The fake doesn't encrypt anything, so the subscription's keys in these tests can be any text. It does build every message as a real send does, and runs the channel's [checks](sending.md#limits-checked-before-sending). A notification that builds a message over 3,993 bytes, or with `renotify` and no `tag`, fails `send` with `WebPushError::InvalidMessage` in your test, the same as in production. You don't need a separate test for the limits; a test that sends the notification catches them.

<a name="faking-the-push-service"></a>
## Faking the push service

The channel posts to the push service through the framework's HTTP client, so `client::fake()` intercepts the request. Answer `201` for a message the push service accepts, `410` for a gone subscription, or `client::failed_connection()` for an unreachable one.

Sending for real needs VAPID keys and a subscription whose keys are valid. RFC 8291's example keys work for tests. Never use them outside tests: they're published. Add these variables to the `with_envs` list in your application's `src/testing.rs`, or to `.env.testing`:

```shell
WEBPUSH_VAPID_PRIVATE_KEY=yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw
WEBPUSH_VAPID_PUBLIC_KEY=BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8
WEBPUSH_SUBJECT=mailto:tests@example.com
```

Then give the subscription RFC 8291's example browser keys, and an endpoint on a host the fake answers:

```rust
use laravel::http::client;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_gone_subscription_is_deleted(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with("push.example.com/*", 410);
    let subscription = PushSubscription {
        id: 1,
        endpoint: "https://push.example.com/send/browser-1".to_owned(),
        p256dh: "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4".to_owned(),
        auth: "BTBZMqHH6r4Tts7J_aSIgg".to_owned(),
    };

    notify(&subscription, 42).await?;

    http.assert_sent_count(1);
    // Assert that the subscription's row is gone...

    Ok(())
}
```

The request body is encrypted for the subscription, so a test can't read the payload from the faked request. Check the message itself with `notification::fake()`, and the push service's answers with `client::fake()`.
