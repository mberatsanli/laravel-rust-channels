#![doc = include_str!("../README.md")]

mod channel;
mod check;
mod config;
mod error;
mod message;
mod provider;
mod route;

pub use self::channel::Telegram;
pub use self::config::{BotToken, TelegramConfig};
pub use self::error::TelegramError;
pub use self::message::{Button, ButtonAction, ParseMode, TelegramMessage};
pub use self::provider::TelegramServiceProvider;
pub use self::route::Route;

/// The guides in `docs/`, whose examples compile and run as doctests.
#[cfg(doctest)]
mod guides {
    #[doc = include_str!("../docs/installation.md")]
    struct Installation;

    #[doc = include_str!("../docs/sending.md")]
    struct Sending;

    #[doc = include_str!("../docs/routing.md")]
    struct Routing;

    #[doc = include_str!("../docs/errors.md")]
    struct Errors;

    #[doc = include_str!("../docs/testing.md")]
    struct Testing;
}
