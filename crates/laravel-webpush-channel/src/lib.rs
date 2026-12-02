#![doc = include_str!("../README.md")]

mod channel;
mod check;
mod config;
mod encryption;
mod error;
mod message;
mod provider;
mod subscription;
mod vapid;

pub use self::channel::WebPush;
pub use self::config::{VapidPrivateKey, WebPushConfig};
pub use self::error::WebPushError;
pub use self::message::{Action, Urgency, WebPushMessage};
pub use self::provider::WebPushServiceProvider;
pub use self::subscription::Subscription;

/// The guides in `docs/`, whose examples compile and run as doctests.
#[cfg(doctest)]
mod guides {
    #[doc = include_str!("../docs/installation.md")]
    struct Installation;

    #[doc = include_str!("../docs/sending.md")]
    struct Sending;

    #[doc = include_str!("../docs/routing.md")]
    struct Routing;

    #[doc = include_str!("../docs/subscriptions.md")]
    struct Subscriptions;

    #[doc = include_str!("../docs/errors.md")]
    struct Errors;

    #[doc = include_str!("../docs/testing.md")]
    struct Testing;
}
