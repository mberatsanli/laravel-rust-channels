# laravel-fcm-channel

<a href="https://sanlilab.dev">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-dark.svg">
    <img alt="Made by SanliLab" src="https://raw.githubusercontent.com/sanlilab/assets/main/logo/made-by-sanlilab-light.svg" height="32">
  </picture>
</a>

Community notification channel for [Laravel for Rust](https://github.com/laravel/rust-framework) that sends push notifications to Android, iOS, and web apps through [Firebase Cloud Messaging's HTTP v1 API](https://firebase.google.com/docs/reference/fcm/rest/v1/projects.messages). Service account tokens come from [`gcp_auth`](https://crates.io/crates/gcp_auth) 0.12, which caches them until they expire, and the message goes out through the framework's HTTP client.

## Installation

```shell
cargo add laravel-fcm-channel
```

Register the provider in `src/app.rs`:

```rust,no_run
use laravel::Application;
use laravel_fcm_channel::FcmServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(FcmServiceProvider);
});
```

## Configuration

| Variable | Means | Default |
| --- | --- | --- |
| `FCM_CREDENTIALS` | The path to a service account's JSON key file | Google's application default credentials |
| `FCM_PROJECT_ID` | The Firebase project to send through | The credentials' project |
| `FCM_API_URL` | The FCM API's base URL | `https://fcm.googleapis.com` |

Download the key file from the Firebase console under *Project settings → Service accounts*. Without `FCM_CREDENTIALS`, `gcp_auth` looks for `GOOGLE_APPLICATION_CREDENTIALS`, gcloud's credentials, or the metadata server on Google Cloud.

## Sending

A notifiable returns the device, topic, or condition it receives messages at, and a notification builds the message with a `#[via(Fcm)]` method:

```rust
use laravel::notification;
use laravel::notification::Receives;
use laravel_fcm_channel::{AndroidConfig, ApnsConfig, Fcm, FcmMessage, Route, WebpushConfig};
use serde_json::json;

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
            .android(AndroidConfig::new().high_priority().channel_id("billing").ttl(3600))
            .apns(ApnsConfig::new().payload(json!({ "aps": { "sound": "default" } })))
            .webpush(WebpushConfig::new().link(format!("https://example.com/invoices/{}", self.invoice_id)))
    }
}
```

`Route::topic("invoices")` and `Route::condition("'a' in topics && 'b' in topics")` reach many devices. `FcmMessage::new()` starts a data-only message that the app handles without displaying anything.

Before anything is sent, the channel rejects an empty message, reserved data keys (`from`, `notification`, `message_type`, and keys starting with `google` or `gcm`), payloads over 4,096 bytes, Android colors outside `#rrggbb`, and web push links that aren't HTTPS, with [`FcmError::InvalidMessage`]. When FCM refuses a message with a `4xx`, such as for a stale registration token, a queued delivery fails for good instead of retrying.

## Testing

The framework's notification fake records the message instead of sending it:

```rust
# use laravel::notification;
# use laravel::notification::Receives;
# use laravel_fcm_channel::{Fcm, FcmMessage, Route};
# pub struct Device { pub fcm_token: Option<String> }
# impl Receives<Fcm> for Device {
#     fn route(&self) -> Option<Route> { self.fcm_token.clone().map(Route::token) }
# }
# pub struct InvoicePaid { pub invoice_id: i64 }
# #[notification]
# impl InvoicePaid {
#     #[via(Fcm)]
#     fn fcm(&self, _device: &Device) -> FcmMessage { FcmMessage::new().data("invoice_id", "42") }
# }
async fn paying_an_invoice_notifies_the_device(device: &Device) -> laravel::Result<()> {
    let notifications = notification::fake();

    notification::to(device).send(InvoicePaid { invoice_id: 42 }).await?;

    notifications.assert_sent_to_where::<InvoicePaid>(device, |sent| {
        sent.message::<Fcm>().is_some_and(|message| message.data["invoice_id"] == "42")
    });
    Ok(())
}
```

## License

MIT
