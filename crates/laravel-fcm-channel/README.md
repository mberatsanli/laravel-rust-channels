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

Then download a service account key from the Firebase console (*Project settings*, *Service accounts*) and set `FCM_CREDENTIALS` to its path. Without it, the channel uses Google's application default credentials.

## Example

A notifiable returns the device, topic, or condition it receives messages at, and a notification builds the message with a `#[via(Fcm)]` method:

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
            .android(AndroidConfig::new().high_priority().channel_id("billing"))
    }
}
```

Before anything is sent, the channel rejects messages FCM would refuse, such as reserved data keys or a payload over 4,096 bytes, with [`FcmError::InvalidMessage`]. When FCM refuses a message with a `4xx`, such as `404` for a stale registration token, a queued delivery fails for good instead of retrying.

## Documentation

The guides cover every option, error, and limit. They ship inside the crate, in its `docs/` directory, so the copy in your Cargo registry matches the version in your `Cargo.lock`.

- [Installation and Configuration](https://github.com/sanlilab/laravel-rust-channels/blob/main/crates/laravel-fcm-channel/docs/installation.md): variables, service account credentials, and the project.
- [Writing Messages](https://github.com/sanlilab/laravel-rust-channels/blob/main/crates/laravel-fcm-channel/docs/sending.md): notification and data messages, every option, and the limits.
- [Platform Options](https://github.com/sanlilab/laravel-rust-channels/blob/main/crates/laravel-fcm-channel/docs/platforms.md): Android, Apple, and web push options.
- [Routing Notifications](https://github.com/sanlilab/laravel-rust-channels/blob/main/crates/laravel-fcm-channel/docs/routing.md): device tokens, topics, and conditions.
- [Failures and Errors](https://github.com/sanlilab/laravel-rust-channels/blob/main/crates/laravel-fcm-channel/docs/errors.md): each error, FCM's refusals, stale tokens, and queued retries.
- [Testing](https://github.com/sanlilab/laravel-rust-channels/blob/main/crates/laravel-fcm-channel/docs/testing.md): the notification fake.

## Agent skill

The crate also ships an [Agent Skill](https://agentskills.io) that points coding agents at the guides for your installed version and lists the rules they most often get wrong. Install it into your application with:

```shell
npx skills add sanlilab/laravel-rust-channels --skill laravel-fcm-channel
```

## License

MIT
