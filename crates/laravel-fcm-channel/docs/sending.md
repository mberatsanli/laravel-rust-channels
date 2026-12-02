# Writing Messages

- [Introduction](#introduction)
- [Writing an FCM method](#writing-an-fcm-method)
- [Notification and data messages](#notification-and-data-messages)
- [Message options](#message-options)
- [Limits checked before sending](#limits-checked-before-sending)
- [Sending and queueing](#sending-and-queueing)
- [Choosing channels per notifiable](#choosing-channels-per-notifiable)
- [What the channel sends](#what-the-channel-sends)

<a name="introduction"></a>
## Introduction

A notification builds one `FcmMessage` for each notifiable that receives it. The message is shaped like FCM's HTTP v1 `Message` resource: a notification that every platform displays, data for your app, and options for each platform. The channel adds the notifiable's [route](routing.md), a device token, a topic, or a condition, and sends it.

<a name="writing-an-fcm-method"></a>
## Writing an FCM method

Add a method marked `#[via(Fcm)]` to the notification's `#[notification]` impl. It takes the notifiable and returns the message:

```rust
use laravel::notification;
use laravel::notification::Receives;
use laravel_fcm_channel::{AndroidConfig, Fcm, FcmMessage, Route};

pub struct Device {
    pub fcm_token: Option<String>,
}

impl Receives<Fcm> for Device {
    fn route(&self) -> Option<Route> {
        self.fcm_token.clone().map(Route::token)
    }
}

pub struct InvoicePaid {
    pub invoice_id: i64,
}

#[notification]
impl InvoicePaid {
    #[via(Fcm)]
    fn fcm(&self, _device: &Device) -> FcmMessage {
        FcmMessage::notification("Invoice paid", format!("Invoice #{} is paid.", self.invoice_id))
            .data("invoice_id", self.invoice_id.to_string())
            .android(AndroidConfig::new().channel_id("billing"))
    }
}
```

To build a message that can fail, such as one with a URL from `route!`, return `laravel::Result<FcmMessage>`; an error aborts the send before any message goes out.

<a name="notification-and-data-messages"></a>
## Notification and data messages

FCM has two kinds of message, and an `FcmMessage` can be either or both:

- `FcmMessage::notification(title, body)` starts a notification message. The device's system shows it, even when your app isn't running, and hands any `data` to your app when the user taps it.
- `FcmMessage::new()` starts a data-only message. Nothing is shown; your app receives the `data` and decides what to do, such as refreshing a screen or showing a notification it builds itself. Data messages to a backgrounded app can be delayed or dropped by the operating system, so use them for work that can wait.

```rust
use laravel_fcm_channel::FcmMessage;

let shown = FcmMessage::notification("Invoice paid", "Invoice #42 is paid.").data("invoice_id", "42");
let silent = FcmMessage::new().data("sync", "invoices");

assert!(shown.notification.is_some());
assert!(silent.notification.is_none());
```

<a name="message-options"></a>
## Message options

Each method below returns the message with one more option set:

| Method | Field | Sends | Effect |
| --- | --- | --- | --- |
| `notification(title, body)` | `notification` | `notification.title`, `notification.body` | Starts a message with a notification to display |
| `new()` | | | Starts a data-only message |
| `image(url)` | `notification.image` | `notification.image` | An image the notification displays. On a data-only message, it adds a notification with only the image |
| `data(key, value)` | `data` | `data.<key>` | A key and value your app receives. Both are strings |
| `android(AndroidConfig)` | `android` | `android` | [Android options](platforms.md#android) |
| `apns(ApnsConfig)` | `apns` | `apns` | [Apple options](platforms.md#apple-devices) |
| `webpush(WebpushConfig)` | `webpush` | `webpush` | [Web options](platforms.md#web-apps) |

The fields are public, so tests can read them: `notification` is an `Option<Notification>` with `title`, `body`, and `image`, and `data` is a `BTreeMap<String, String>`. The structs are `#[non_exhaustive]`, so build them with the methods above rather than struct literals.

FCM's data values are strings only. Convert numbers with `to_string()`, and send structured values as a JSON string your app parses:

```rust
use laravel_fcm_channel::FcmMessage;
use serde_json::json;

let message = FcmMessage::new()
    .data("invoice_id", 42.to_string())
    .data("totals", json!({ "net": 1000, "tax": 200 }).to_string());

assert_eq!(message.data["totals"], r#"{"net":1000,"tax":200}"#);
```

<a name="limits-checked-before-sending"></a>
## Limits checked before sending

The channel checks each message as the notification builds it, before anything is sent. This happens when you `send`, when you `queue`, and under `notification::fake()`, so a message FCM would refuse fails in the code that sends it, and in your tests. The check rejects a message that:

- has no notification, no data, and no platform options;
- uses a reserved data key: `from`, `notification`, `message_type`, or any key starting with `google` or `gcm`;
- sets an Android color that isn't in `#rrggbb` form;
- sets a web push link that isn't an `https://` URL;
- is over 4,096 bytes as JSON, without the route.

A message that breaks any of these fails with `FcmError::InvalidMessage`, whose `problems` lists every problem found. [Failures and Errors](errors.md) shows how to find it. FCM checks the rest itself, such as an APNs payload's shape, and [refuses](errors.md#refusals-from-fcm) what it doesn't accept.

<a name="sending-and-queueing"></a>
## Sending and queueing

Send or queue the notification as the framework's `notifications.md` guide describes. `send` waits for FCM to accept the message. `queue` sends it from a queue worker, so an HTTP response doesn't wait on FCM:

```rust
use laravel::notification;
use laravel::notification::Receives;
use laravel_fcm_channel::{Fcm, FcmMessage, Route};

pub struct Device {
    pub fcm_token: Option<String>,
}

impl Receives<Fcm> for Device {
    fn route(&self) -> Option<Route> {
        self.fcm_token.clone().map(Route::token)
    }
}

pub struct InvoicePaid {
    pub invoice_id: i64,
}

#[notification]
impl InvoicePaid {
    #[via(Fcm)]
    fn fcm(&self, _device: &Device) -> FcmMessage {
        FcmMessage::notification("Invoice paid", format!("Invoice #{} is paid.", self.invoice_id))
    }
}

pub async fn notify_now(device: &Device) -> laravel::Result<()> {
    notification::to(device).send(InvoicePaid { invoice_id: 42 }).await?;

    Ok(())
}

pub async fn notify_later(devices: &[Device]) -> laravel::Result<()> {
    notification::to(devices).queue(InvoicePaid { invoice_id: 42 }).await?;

    Ok(())
}
```

A queued FCM message is its own job, on the default queue connection and queue unless you call `on_connection` or `on_queue`. [Failures and Errors](errors.md#queued-deliveries) describes how the job retries.

<a name="choosing-channels-per-notifiable"></a>
## Choosing channels per notifiable

By default, a notification goes out on every channel it has a method for, and the channel skips a notifiable whose route is `None`. To decide per notifiable, add a `channels` method and add `Fcm` to the selection:

```rust
use laravel::notification;
use laravel::notification::{Receives, Selected};
use laravel_fcm_channel::{Fcm, FcmMessage, Route};

pub struct Device {
    pub fcm_token: Option<String>,
    pub billing_alerts: bool,
}

impl Receives<Fcm> for Device {
    fn route(&self) -> Option<Route> {
        self.fcm_token.clone().map(Route::token)
    }
}

pub struct InvoicePaid {
    pub invoice_id: i64,
}

#[notification]
impl InvoicePaid {
    #[via(Fcm)]
    fn fcm(&self, _device: &Device) -> FcmMessage {
        FcmMessage::notification("Invoice paid", format!("Invoice #{} is paid.", self.invoice_id))
    }

    fn channels(&self, device: &Device, channels: &mut Selected<Self, Device>) {
        if device.billing_alerts {
            channels.add(Fcm);
        }
    }
}
```

`channels.add(Fcm)` compiles only when the notification has a `#[via(Fcm)]` method and the notifiable implements `Receives<Fcm>`.

<a name="what-the-channel-sends"></a>
## What the channel sends

For each message, the channel posts one JSON request to `<FCM_API_URL>/v1/projects/<project>/messages:send`, with `Authorization: Bearer <access token>` from the service account. The body is `{"message": ...}`: the route's `token`, `topic`, or `condition`, and the options you set. For example, the message in [Writing an FCM method](#writing-an-fcm-method) to a device sends:

```json
{
    "message": {
        "token": "fGw0qy4TGgk:APA91bG...",
        "notification": { "title": "Invoice paid", "body": "Invoice #42 is paid." },
        "data": { "invoice_id": "42" },
        "android": { "notification": { "channel_id": "billing" } }
    }
}
```

The access token comes from Google's token endpoint, which the channel gives 30 seconds to answer. `gcp_auth` caches the token until shortly before it expires, so most sends make only the FCM request. A `2xx` response means FCM accepted the message.
