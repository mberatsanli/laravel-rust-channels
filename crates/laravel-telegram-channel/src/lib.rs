//! Community notification channel for Laravel for Rust that sends notifications to Telegram
//! chats through a bot, using [`teloxide-core`](https://docs.rs/teloxide-core).
//!
//! Register [`TelegramServiceProvider`], set `TELEGRAM_BOT_TOKEN`, and add a `#[via(Telegram)]`
//! method to a notification:
//!
//! ```
//! use laravel::notification;
//! use laravel::notification::Receives;
//! use laravel_telegram_channel::{Button, Route, Telegram, TelegramMessage};
//!
//! pub struct User {
//!     pub telegram_chat_id: Option<i64>,
//! }
//!
//! impl Receives<Telegram> for User {
//!     fn route(&self) -> Option<Route> {
//!         self.telegram_chat_id.map(Route::chat)
//!     }
//! }
//!
//! pub struct InvoicePaid {
//!     pub invoice_id: i64,
//! }
//!
//! #[notification]
//! impl InvoicePaid {
//!     #[via(Telegram)]
//!     fn telegram(&self, _user: &User) -> TelegramMessage {
//!         TelegramMessage::new(format!("<b>Invoice #{}</b> is paid.", self.invoice_id))
//!             .html()
//!             .buttons([Button::url("View invoice", "https://example.com/invoices/1")])
//!     }
//! }
//! ```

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
