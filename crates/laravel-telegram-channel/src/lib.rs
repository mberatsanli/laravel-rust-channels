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
