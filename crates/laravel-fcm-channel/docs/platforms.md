# Platform Options

- [Introduction](#introduction)
- [Android](#android)
- [Apple devices](#apple-devices)
- [Web apps](#web-apps)

<a name="introduction"></a>
## Introduction

FCM delivers one message to Android, Apple, and web apps, and each platform takes options of its own. Set them with `android`, `apns`, and `webpush` on the `FcmMessage`. FCM applies each block only on its platform, so one message can carry all three:

```rust
use laravel_fcm_channel::{AndroidConfig, ApnsConfig, FcmMessage, WebpushConfig};
use serde_json::json;

let message = FcmMessage::notification("Deploy finished", "forge-1 is live.")
    .android(AndroidConfig::new().high_priority().channel_id("deploys"))
    .apns(ApnsConfig::new().payload(json!({ "aps": { "sound": "default" } })))
    .webpush(WebpushConfig::new().link("https://example.com/deploys/42"));
```

<a name="android"></a>
## Android

`AndroidConfig::new()` starts empty. Its methods set how FCM delivers the message, and how Android displays its notification:

| Method | Sends | Effect |
| --- | --- | --- |
| `high_priority()` | `android.priority: "HIGH"` | Delivers at once and wakes a sleeping device. Use it for messages the user must see now |
| `ttl(seconds)` | `android.ttl: "<seconds>s"` | How long FCM keeps the message for an offline device |
| `collapse_key(key)` | `android.collapse_key` | Replaces an undelivered message with the same key, so an offline device receives only the latest |
| `channel_id(id)` | `android.notification.channel_id` | The Android notification channel the notification posts to. Your app creates the channel |
| `icon(name)` | `android.notification.icon` | The notification's small icon, a drawable resource in your app |
| `color(hex)` | `android.notification.color` | The icon's color, in `#rrggbb` form |
| `sound(name)` | `android.notification.sound` | The sound to play: `default`, or a raw resource in your app |
| `tag(tag)` | `android.notification.tag` | Replaces a displayed notification with the same tag |
| `click_action(action)` | `android.notification.click_action` | The intent filter action to open when the user taps the notification |

`AndroidConfig`'s fields are public: `collapse_key`, `priority`, `ttl`, and `notification`, an `Option<AndroidNotification>` with `channel_id`, `icon`, `color`, `sound`, `tag`, and `click_action`. Without `high_priority`, the request has no priority, and FCM delivers notification messages at high priority and data messages at normal priority. To send normal priority explicitly, set the field:

```rust
use laravel_fcm_channel::{AndroidConfig, AndroidPriority};

let mut android = AndroidConfig::new().collapse_key("sync").ttl(3600);
android.priority = Some(AndroidPriority::Normal);

assert_eq!(android.ttl.as_deref(), Some("3600s"));
```

<a name="apple-devices"></a>
## Apple devices

FCM passes the `apns` block to Apple's push service. `ApnsConfig` holds APNs request headers and the raw APNs payload, so anything Apple documents works:

| Method | Sends | Effect |
| --- | --- | --- |
| `header(name, value)` | `apns.headers.<name>` | An APNs header, such as `apns-priority` or `apns-collapse-id` |
| `payload(value)` | `apns.payload` | The APNs payload, a JSON object with an `aps` dictionary |

```rust
use laravel_fcm_channel::{ApnsConfig, FcmMessage};
use serde_json::json;

let message = FcmMessage::notification("New message", "Taylor: are we still on for 3pm?").apns(
    ApnsConfig::new()
        .header("apns-priority", "10")
        .header("apns-collapse-id", "chat-7")
        .payload(json!({
            "aps": { "sound": "default", "badge": 3, "thread-id": "chat-7" },
        })),
);
```

A data-only message to an app in the background needs `"content-available": 1` in `aps`, `apns-push-type: background`, and `apns-priority: 5`, and iOS limits how often it wakes the app for them. The channel doesn't check the `apns` block; FCM and Apple do.

`ApnsConfig`'s fields are public: `headers`, a `BTreeMap<String, String>`, and `payload`, an `Option<serde_json::Value>`.

<a name="web-apps"></a>
## Web apps

The `webpush` block applies to web apps that receive messages through the Firebase JavaScript SDK. It isn't the [`laravel-webpush-channel`](https://crates.io/crates/laravel-webpush-channel) crate, which sends Web Push to browsers directly, without Firebase.

| Method | Sends | Effect |
| --- | --- | --- |
| `header(name, value)` | `webpush.headers.<name>` | A Web Push protocol header, such as `TTL` or `Urgency` |
| `notification(value)` | `webpush.notification` | The browser notification's options, as the Notification API takes them, such as `icon` and `actions` |
| `link(url)` | `webpush.fcm_options.link` | The page to open when the user clicks the notification. It must be `https://` |

```rust
use laravel_fcm_channel::{FcmMessage, WebpushConfig};
use serde_json::json;

let message = FcmMessage::notification("Invoice paid", "Invoice #42 is paid.").webpush(
    WebpushConfig::new()
        .header("Urgency", "high")
        .notification(json!({ "icon": "https://example.com/icon.png", "requireInteraction": true }))
        .link("https://example.com/invoices/42"),
);
```

`WebpushConfig`'s fields are public: `headers`, `notification`, and `fcm_options`, an `Option<WebpushOptions>` whose `link` is the URL.
