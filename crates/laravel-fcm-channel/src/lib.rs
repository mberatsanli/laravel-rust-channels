//! Community notification channel for Laravel for Rust that sends push notifications through
//! [Firebase Cloud Messaging's HTTP v1 API](https://firebase.google.com/docs/reference/fcm/rest/v1/projects.messages),
//! with service account tokens from [`gcp_auth`](https://docs.rs/gcp_auth).
//!
//! Register [`FcmServiceProvider`], set `FCM_CREDENTIALS` to a service account JSON file, and add
//! a `#[via(Fcm)]` method to a notification:
//!
//! ```
//! use laravel::notification;
//! use laravel::notification::Receives;
//! use laravel_fcm_channel::{AndroidConfig, Fcm, FcmMessage, Route};
//!
//! pub struct Device {
//!     pub fcm_token: Option<String>,
//! }
//!
//! impl Receives<Fcm> for Device {
//!     fn route(&self) -> Option<Route> {
//!         self.fcm_token.clone().map(Route::token)
//!     }
//! }
//!
//! pub struct InvoicePaid {
//!     pub invoice_id: i64,
//! }
//!
//! #[notification]
//! impl InvoicePaid {
//!     #[via(Fcm)]
//!     fn fcm(&self, _device: &Device) -> FcmMessage {
//!         FcmMessage::notification("Invoice paid", format!("Invoice #{} is paid.", self.invoice_id))
//!             .data("invoice_id", self.invoice_id.to_string())
//!             .android(AndroidConfig::new().high_priority().channel_id("billing"))
//!     }
//! }
//! ```

mod auth;
mod channel;
mod check;
mod config;
mod error;
mod message;
mod provider;
mod route;

pub use self::channel::Fcm;
pub use self::config::FcmConfig;
pub use self::error::FcmError;
pub use self::message::{
    AndroidConfig, AndroidNotification, AndroidPriority, ApnsConfig, FcmMessage, Notification, WebpushConfig,
};
pub use self::provider::FcmServiceProvider;
pub use self::route::Route;
