//! Community notification channel for Laravel for Rust that sends notifications to Discord,
//! through an incoming webhook or as a bot, using [`twilight-http`](https://docs.rs/twilight-http).
//!
//! Register [`DiscordServiceProvider`] and add a `#[via(Discord)]` method to a notification:
//!
//! ```
//! use laravel::notification;
//! use laravel::notification::Receives;
//! use laravel_discord_channel::{Discord, DiscordMessage, Embed, Route};
//!
//! pub struct Team {
//!     pub discord_webhook_url: Option<String>,
//! }
//!
//! impl Receives<Discord> for Team {
//!     fn route(&self) -> Option<Route> {
//!         self.discord_webhook_url.clone().map(Route::webhook)
//!     }
//! }
//!
//! pub struct InvoicePaid {
//!     pub invoice_id: i64,
//! }
//!
//! #[notification]
//! impl InvoicePaid {
//!     #[via(Discord)]
//!     fn discord(&self, _team: &Team) -> DiscordMessage {
//!         DiscordMessage::new(format!("Invoice #{} is paid.", self.invoice_id))
//!             .embed(Embed::new().title("Invoice paid").color(0x2ECC71).field("Amount", "$1,200.00"))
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

pub use self::channel::Discord;
pub use self::config::{BotToken, DiscordConfig, WebhookUrl};
pub use self::error::DiscordError;
pub use self::message::{DiscordMessage, Embed, EmbedField};
pub use self::provider::DiscordServiceProvider;
pub use self::route::Route;
