#![doc = include_str!("../README.md")]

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
    WebpushOptions,
};
pub use self::provider::FcmServiceProvider;
pub use self::route::Route;

/// The guides in `docs/`, whose examples compile and run as doctests.
#[cfg(doctest)]
mod guides {
    #[doc = include_str!("../docs/installation.md")]
    struct Installation;

    #[doc = include_str!("../docs/sending.md")]
    struct Sending;

    #[doc = include_str!("../docs/platforms.md")]
    struct Platforms;

    #[doc = include_str!("../docs/routing.md")]
    struct Routing;

    #[doc = include_str!("../docs/errors.md")]
    struct Errors;

    #[doc = include_str!("../docs/testing.md")]
    struct Testing;
}
