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
