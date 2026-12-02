# Writing Messages

- [Introduction](#introduction)
- [Writing a Web Push method](#writing-a-web-push-method)
- [Message options](#message-options)
    - [Actions](#actions)
    - [Data for the service worker](#data-for-the-service-worker)
    - [Delivery options](#delivery-options)
- [The payload](#the-payload)
- [Limits checked before sending](#limits-checked-before-sending)
- [Sending and queueing](#sending-and-queueing)
- [Choosing channels per notifiable](#choosing-channels-per-notifiable)
- [What the channel sends](#what-the-channel-sends)

<a name="introduction"></a>
## Introduction

A notification builds one `WebPushMessage` for each notifiable that receives it. The message holds what the browser displays, such as the title, body, icon, and buttons, and how push services deliver it, such as how long to keep it for an offline browser. The channel turns the display options into a JSON payload, encrypts it for the notifiable's [subscription](routing.md), and posts it to the subscription's push service.

<a name="writing-a-web-push-method"></a>
## Writing a Web Push method

Add a method marked `#[via(WebPush)]` to the notification's `#[notification]` impl. It takes the notifiable and returns the message:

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
            .icon("/icons/invoice.png")
            .url(format!("/invoices/{}", self.invoice_id))
    }
}
```

The method may return anything that converts into a `WebPushMessage`. A `String` or `&str` becomes a message with only that title. To build a message that can fail, such as one with a URL from `route!`, return `laravel::Result<WebPushMessage>`; an error aborts the send before any message goes out.

The notifiable implements `Receives<WebPush>` to say which subscription receives the message. [Routing Notifications](routing.md) covers it.

<a name="message-options"></a>
## Message options

`WebPushMessage::new(title)` starts a message, and each method below returns the message with one more option set. The first column of the table is the builder method, and the second is where the option ends up: a key of the [payload](#the-payload) the browser receives, or a header of the request to the push service.

| Method | Sends | Effect |
| --- | --- | --- |
| `new(title)` | `title` | The notification's title. It can't be empty |
| `body(text)` | `body` | The text under the title |
| `icon(url)` | `icon` | The notification's icon |
| `badge(url)` | `badge` | The small monochrome badge, such as on Android's status bar |
| `image(url)` | `image` | A large image |
| `tag(tag)` | `tag` | Replaces a displayed notification with the same tag |
| `require_interaction()` | `requireInteraction: true` | Keeps the notification on screen until the user dismisses it |
| `silent()` | `silent: true` | Shows the notification without a sound or vibration |
| `renotify()` | `renotify: true` | Alerts the user again when the notification replaces one with the same tag. Needs `tag` |
| `action(Action)` | An entry in `actions` | Adds a button. See [Actions](#actions) |
| `url(url)` | `data.url` | The page to open on click, for your service worker |
| `data(key, value)` | `data.<key>` | Any value for your service worker. See [Data for the service worker](#data-for-the-service-worker) |
| `ttl(seconds)` | The `TTL` header | How long a push service keeps the message for an offline browser, instead of `WEBPUSH_TTL` |
| `urgency(Urgency)` | The `Urgency` header | How urgent the message is. See [Delivery options](#delivery-options) |
| `topic(topic)` | The `Topic` header | Replaces an undelivered message with the same topic |

The options are public fields of the same names (`title`, `body`, `icon`, `badge`, `image`, `tag`, `require_interaction`, `silent`, `renotify`, `actions`, `data`, `ttl`, `urgency`, `topic`), so tests can read them. The struct is `#[non_exhaustive]`, so build it with the methods above rather than a struct literal.

Icons, badges, and images are URLs the browser fetches when it shows the notification. A path such as `/icons/invoice.png` resolves against your service worker's origin.

<a name="actions"></a>
### Actions

`Action::new(action, title)` is a button. `action` is the identifier your service worker's `notificationclick` event receives as `event.action`, and `title` is the button's label. `icon` adds an icon to the button:

```rust
use laravel_webpush_channel::{Action, WebPushMessage};

let message = WebPushMessage::new("New comment")
    .body("Taylor replied to your post.")
    .action(Action::new("reply", "Reply"))
    .action(Action::new("archive", "Archive").icon("/icons/archive.png"));

assert_eq!(message.actions.len(), 2);
```

Browsers show only as many buttons as they support, often two, and some show none. Handle a click without an action too, as the [service worker example](subscriptions.md#the-service-worker) does.

<a name="data-for-the-service-worker"></a>
### Data for the service worker

`data(key, value)` adds a value to the payload's `data` object. The value is anything that converts into a `serde_json::Value`, such as a string, a number, a `bool`, or a `json!` value. `url(url)` is a shorthand for `data("url", url)`:

```rust
use laravel_webpush_channel::WebPushMessage;
use serde_json::json;

let message = WebPushMessage::new("Deploy finished")
    .url("/deploys/42")
    .data("deploy_id", 42)
    .data("server", json!({ "name": "forge-1", "region": "eu" }));

assert_eq!(message.data["deploy_id"], 42);
```

Adding a key twice keeps the last value. The browser shows nothing from `data`; your service worker reads it, for example to open `data.url` on click.

<a name="delivery-options"></a>
### Delivery options

These options go to the push service as headers and never reach the browser:

- `ttl(seconds)` sets how many seconds the push service keeps the message while the browser is offline. Without it, the channel sends `WEBPUSH_TTL`, 28 days by default.
- `urgency(Urgency)` lets a browser on battery decide when to wake up for the message. `Urgency::VeryLow` sends `very-low`, for messages such as advertisements. `Urgency::Low` sends `low`, `Urgency::Normal` sends `normal`, and `Urgency::High` sends `high`, for messages such as incoming calls. Without it, the request has no `Urgency` header, which push services treat as `normal`.
- `topic(topic)` makes the message replace an undelivered message with the same topic, so an offline browser receives only the latest one. A topic is at most 32 URL-safe base64 characters: `A` to `Z`, `a` to `z`, `0` to `9`, `-`, and `_`.

```rust
use laravel_webpush_channel::{Urgency, WebPushMessage};

let message = WebPushMessage::new("Build 42 is running")
    .tag("build-status")
    .topic("build-status")
    .urgency(Urgency::Low)
    .ttl(15 * 60);
```

`topic` replaces messages still waiting at the push service. `tag` replaces a notification the browser already displays. Use both for a status that changes.

<a name="the-payload"></a>
## The payload

The browser receives the display options as one JSON object, with the keys of the Notification API's options. Keys of options you didn't set are left out. `payload()` returns that object, so you can check it in a test:

```rust
use laravel_webpush_channel::{Action, WebPushMessage};
use serde_json::json;

let message = WebPushMessage::new("Deploy finished")
    .body("forge-1 is live.")
    .tag("deploy-42")
    .renotify()
    .action(Action::new("logs", "View logs"))
    .url("/deploys/42");

assert_eq!(
    message.payload(),
    json!({
        "title": "Deploy finished",
        "body": "forge-1 is live.",
        "tag": "deploy-42",
        "renotify": true,
        "actions": [{ "action": "logs", "title": "View logs" }],
        "data": { "url": "/deploys/42" },
    })
);
```

Because the keys match the Notification API, a service worker can pass the whole payload to `showNotification` as its options. `ttl`, `urgency`, and `topic` aren't part of the payload.

<a name="limits-checked-before-sending"></a>
## Limits checked before sending

The channel checks each message as the notification builds it, before anything is sent. This happens when you `send`, when you `queue`, and under `notification::fake()`, so a message that a push service or a browser would refuse fails in the code that sends it, and in your tests. The check rejects:

- a title that is empty or only whitespace;
- `renotify` without a `tag`, which browsers refuse;
- an action whose `action` or `title` is empty;
- a topic longer than 32 characters, or with a character outside URL-safe base64;
- a payload over 3,993 bytes of JSON.

A message that breaks any of these fails with `WebPushError::InvalidMessage`, whose `problems` lists every problem found, not only the first. [Failures and Errors](errors.md) shows how to find it.

The payload limit comes from the request body. Every push service accepts a body of 4,096 bytes (RFC 8030), and encryption adds 103 bytes to the payload: an 86-byte header, a 1-byte delimiter, and a 16-byte authentication tag. So 3,993 bytes is the largest payload that every push service delivers. Long text, many actions, or large `data` values count toward it. Send an ID in `data` and load the rest when the user clicks, rather than sending a whole record.

<a name="sending-and-queueing"></a>
## Sending and queueing

Send or queue the notification as the framework's `notifications.md` guide describes. `send` waits for the push service to accept the message. `queue` sends it from a queue worker, so an HTTP response doesn't wait on the push service:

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
        WebPushMessage::new(format!("Invoice #{} is paid", self.invoice_id))
    }
}

pub async fn notify_now(user: &User) -> laravel::Result<()> {
    notification::to(user).send(InvoicePaid { invoice_id: 42 }).await?;

    Ok(())
}

pub async fn notify_later(user: &User) -> laravel::Result<()> {
    notification::to(user).queue(InvoicePaid { invoice_id: 42 }).await?;

    Ok(())
}
```

A queued Web Push message is its own job, on the default queue connection and queue unless you call `on_connection` or `on_queue`. [Failures and Errors](errors.md#queued-deliveries) describes how the job retries.

<a name="choosing-channels-per-notifiable"></a>
## Choosing channels per notifiable

By default, a notification goes out on every channel it has a method for, and the channel skips a notifiable whose route is `None`. To decide per notifiable, such as when users turn browser alerts on or off, add a `channels` method and add `WebPush` to the selection:

```rust
use laravel::notification;
use laravel::notification::{Receives, Selected};
use laravel_webpush_channel::{Subscription, WebPush, WebPushMessage};

pub struct User {
    pub push_subscription: Option<Subscription>,
    pub browser_alerts: bool,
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
        WebPushMessage::new(format!("Invoice #{} is paid", self.invoice_id))
    }

    fn channels(&self, user: &User, channels: &mut Selected<Self, User>) {
        if user.browser_alerts {
            channels.add(WebPush);
        }
    }
}
```

`channels.add(WebPush)` compiles only when the notification has a `#[via(WebPush)]` method and the notifiable implements `Receives<WebPush>`.

<a name="what-the-channel-sends"></a>
## What the channel sends

For each message, the channel posts one request to the subscription's endpoint:

- The body is the payload, encrypted as one `aes128gcm` record (RFC 8188) with keys derived as RFC 8291 specifies, from a fresh P-256 key and a fresh 16-byte salt for every message.
- `Content-Encoding: aes128gcm` and `Content-Type: application/octet-stream`.
- `TTL`, from the message or `WEBPUSH_TTL`.
- `Urgency` and `Topic`, when the message sets them.
- `Authorization: vapid t=<token>, k=<public key>`. The token is an ES256 JWT signed with `WEBPUSH_VAPID_PRIVATE_KEY`. Its `aud` is the endpoint's origin, port included, its `exp` is 12 hours after the send, and its `sub` is `WEBPUSH_SUBJECT`. `k` is the public key that belongs to the private key.

A `2xx` response means the push service accepted the message. It delivers the message when the browser is next online, within the TTL.
