#![doc = include_str!("../README.md")]

mod channel;
mod check;
mod config;
mod error;
mod message;
mod provider;
mod route;

pub use self::channel::Discord;
pub use self::config::{BotToken, DiscordConfig, WebhookUrl};
pub use self::error::DiscordError;
pub use self::message::{DiscordMessage, Embed, EmbedField};
pub use self::provider::DiscordServiceProvider;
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
