# Routing Notifications

- [Introduction](#introduction)
- [Routes](#routes)
- [Devices](#devices)
    - [One user, many devices](#one-user-many-devices)
- [Topics and conditions](#topics-and-conditions)
- [Queued messages](#queued-messages)

<a name="introduction"></a>
## Introduction

An FCM message goes to one device, to every device subscribed to a topic, or to the devices whose topics match a condition. A notifiable says where its messages go by implementing `Receives<Fcm>`, whose `route` method returns a `Route`, or `None` to skip FCM for that notifiable.

When `route` returns `None`, the send skips FCM for that notifiable without an error, and the notification's other channels still go out. A notifiable needs `Receives<Fcm>` for every notification it receives that has a `#[via(Fcm)]` method; without it, the send doesn't compile. `route` can't fail or wait, so load what it needs onto the notifiable before you send.

<a name="routes"></a>
## Routes

`Route` is an enum with a constructor for each target:

| Constructor | Variant | Sends to |
| --- | --- | --- |
| `Route::token(token)` | `Route::Token(String)` | One app instance, by the registration token the Firebase SDK gave it |
| `Route::topic(name)` | `Route::Topic(String)` | Every app instance subscribed to the topic |
| `Route::condition(expression)` | `Route::Condition(String)` | The app instances whose topics match the condition |

```rust
use laravel_fcm_channel::Route;

let device = Route::token("fGw0qy4TGgk:APA91bG...");
let topic = Route::topic("invoices");
let condition = Route::condition("'invoices' in topics && 'eu' in topics");

assert_eq!(topic, Route::Topic("invoices".to_owned()));
```

The enum is `#[non_exhaustive]`, so a `match` on it needs a `_` arm.

<a name="devices"></a>
## Devices

Your app gets a registration token from the Firebase SDK and sends it to your application, which stores it. A token identifies one install of your app on one device, and it changes from time to time, such as when the user reinstalls the app or clears its data; the SDK tells your app when that happens, and the app sends the new one.

Suppose a `devices` table has a nullable `fcm_token` column:

```rust
use laravel::notification::Receives;
use laravel_fcm_channel::{Fcm, Route};

pub struct Device {
    pub fcm_token: Option<String>,
}

impl Receives<Fcm> for Device {
    fn route(&self) -> Option<Route> {
        self.fcm_token.clone().map(Route::token)
    }
}
```

When FCM answers that a token is no longer registered, delete it, as [Stale tokens](errors.md#stale-tokens) shows.

<a name="one-user-many-devices"></a>
### One user, many devices

`route` returns one route, but a user may have the app on a phone and a tablet. Make each device a notifiable of its own, as `Device` above is, and send to all of a user's devices at once:

```rust
use laravel::notification;
use laravel::notification::Receives;
use laravel_fcm_channel::{Fcm, FcmMessage, Route};

pub struct Device {
    pub user_id: i64,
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

pub async fn notify_every_device(devices: &[Device]) -> laravel::Result<()> {
    notification::to(devices).queue(InvoicePaid { invoice_id: 42 }).await?;

    Ok(())
}
```

Each device then fails or succeeds on its own.

<a name="topics-and-conditions"></a>
## Topics and conditions

Apps subscribe to topics with the Firebase SDK. A topic route sends one message that FCM fans out to every subscriber, so a notifiable that stands for a whole audience, such as a team's channel or a region, can route to a topic:

```rust
use laravel::notification::Receives;
use laravel_fcm_channel::{Fcm, Route};

pub struct Region {
    pub slug: String,
}

impl Receives<Fcm> for Region {
    fn route(&self) -> Option<Route> {
        Some(Route::condition(format!("'invoices' in topics && '{}' in topics", self.slug)))
    }
}
```

A topic name may contain letters, digits, and `-_.~%`. A condition combines up to five topics with `&&`, `||`, `!`, and parentheses. FCM refuses a malformed topic or condition when you send.

<a name="queued-messages"></a>
## Queued messages

When you queue a notification, each job stores its route and message as JSON in the queue's payload, so the worker can send them later. For a device route, that's the registration token, which identifies one person's device. Keep tokens out of logs, and treat your queue's storage, such as the `jobs` and `failed_jobs` tables or Redis, like the table that holds them.

The channel's queued jobs are named `laravel-fcm-channel.send.v1`. The name doesn't change when the crate's modules move, so jobs already in the queue keep running after you upgrade.
