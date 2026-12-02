//! Community notification channel for Laravel for Rust that sends browser push notifications
//! with the Web Push protocol and VAPID, encrypting each message with
//! [`web-push`](https://docs.rs/web-push).
//!
//! Register [`WebPushServiceProvider`], set `WEBPUSH_VAPID_PUBLIC_KEY`,
//! `WEBPUSH_VAPID_PRIVATE_KEY`, and `WEBPUSH_SUBJECT`, and add a `#[via(WebPush)]` method to a
//! notification:
//!
//! ```
//! use laravel::notification;
//! use laravel::notification::Receives;
//! use laravel_webpush_channel::{Action, Subscription, WebPush, WebPushMessage};
//!
//! pub struct User {
//!     pub push_subscription: Option<Subscription>,
//! }
//!
//! impl Receives<WebPush> for User {
//!     fn route(&self) -> Option<Subscription> {
//!         self.push_subscription.clone()
//!     }
//! }
//!
//! pub struct InvoicePaid {
//!     pub invoice_id: i64,
//! }
//!
//! #[notification]
//! impl InvoicePaid {
//!     #[via(WebPush)]
//!     fn web_push(&self, _user: &User) -> WebPushMessage {
//!         WebPushMessage::new("Invoice paid")
//!             .body(format!("Invoice #{} is paid.", self.invoice_id))
//!             .icon("/icons/invoice.png")
//!             .url(format!("/invoices/{}", self.invoice_id))
//!             .action(Action::new("view", "View invoice"))
//!     }
//! }
//! ```
//!
//! The browser's service worker receives the message's [payload](WebPushMessage) as JSON and
//! shows it with `self.registration.showNotification(payload.title, payload)`.

mod channel;
mod check;
mod config;
mod error;
mod message;
mod provider;
mod subscription;

pub use self::channel::WebPush;
pub use self::config::{VapidPrivateKey, WebPushConfig};
pub use self::error::WebPushError;
pub use self::message::{Action, Urgency, WebPushMessage};
pub use self::provider::WebPushServiceProvider;
pub use self::subscription::Subscription;
