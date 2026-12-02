# Testing

- [Introduction](#introduction)
- [Faking notifications](#faking-notifications)
    - [Inspecting the message](#inspecting-the-message)
    - [Invalid messages fail under the fake](#invalid-messages-fail-under-the-fake)
- [Faking FCM](#faking-fcm)

<a name="introduction"></a>
## Introduction

Most tests should check that your code sent a notification with the right message, not that FCM delivered it. The framework's `notification::fake()` records notifications instead of sending them, and you inspect the `FcmMessage` each one built. No credentials are needed under the fake, because nothing is sent.

The examples use the `Device` and `InvoicePaid` items from [Writing Messages](sending.md). The framework's `testing.md` and `notifications.md` guides cover the rest of the test setup.

<a name="faking-notifications"></a>
## Faking notifications

Call `notification::fake()` before the code that sends, then assert on what it recorded. `message::<Fcm>()` returns the message built for the notifiable, or `None` when the notification skipped FCM for it:

```rust
use laravel::notification;
use laravel::testing::prelude::*;
use laravel_fcm_channel::Fcm;

#[laravel::test]
async fn paying_an_invoice_notifies_the_device(_app: Application) -> laravel::Result<()> {
    let device = Device { fcm_token: Some("fGw0qy4TGgk:APA91bG".to_owned()) };
    let notifications = notification::fake();

    notification::to(&device).send(InvoicePaid { invoice_id: 42 }).await?;

    notifications.assert_sent_to_where::<InvoicePaid>(&device, |sent| {
        sent.message::<Fcm>().is_some_and(|message| message.data["invoice_id"] == "42")
    });

    Ok(())
}
```

The test takes an `Application` argument even though it doesn't use it, so it runs inside the application, where `notification::fake()` and `send` work.

The fake records queued notifications too, so the same assertions work when your code calls `queue`. `sent.queued()` tells you which it was. A notifiable whose `route` returns `None` gets no FCM message: `message::<Fcm>()` is `None` for it, and if no channel reached it, `notifications.assert_not_sent_to::<InvoicePaid>(&device)` passes.

<a name="inspecting-the-message"></a>
### Inspecting the message

`FcmMessage`'s fields are public: `notification`, `data`, `android`, `apns`, and `webpush`, and so are the fields of the platform options inside them:

```rust
use laravel::notification;
use laravel::testing::prelude::*;
use laravel_fcm_channel::Fcm;

#[laravel::test]
async fn the_notification_posts_to_the_billing_channel(_app: Application) -> laravel::Result<()> {
    let device = Device { fcm_token: Some("fGw0qy4TGgk:APA91bG".to_owned()) };
    let notifications = notification::fake();

    notification::to(&device).send(InvoicePaid { invoice_id: 42 }).await?;

    notifications.assert_sent_to_where::<InvoicePaid>(&device, |sent| {
        sent.message::<Fcm>().is_some_and(|message| {
            message.notification.as_ref().and_then(|shown| shown.title.as_deref()) == Some("Invoice paid")
                && message
                    .android
                    .as_ref()
                    .and_then(|android| android.notification.as_ref()?.channel_id.as_deref())
                    == Some("billing")
        })
    });

    Ok(())
}
```

<a name="invalid-messages-fail-under-the-fake"></a>
### Invalid messages fail under the fake

The fake builds every message as a real send does, and runs the channel's [checks](sending.md#limits-checked-before-sending). A notification that uses a reserved data key, or builds a message over 4,096 bytes, fails `send` with `FcmError::InvalidMessage` in your test, the same as in production.

<a name="faking-fcm"></a>
## Faking FCM

A real send makes two requests: one to Google's token endpoint, through `gcp_auth`'s own HTTP client, and one to FCM, through the framework's. `client::fake()` intercepts only the second, so faking a whole send needs a mock HTTP server for the token request as well. Prefer the notification fake.

To test code that reacts to FCM's answers, such as [deleting stale tokens](errors.md#stale-tokens), you need that whole round trip. The crate's own tests show it: they write a service account key file whose `token_uri` is a mock server, set `FCM_CREDENTIALS` to it, and point `FCM_API_URL` at the same server. See `crates/laravel-fcm-channel/tests/fcm.rs` in the [repository](https://github.com/sanlilab/laravel-rust-channels).
