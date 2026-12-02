use serde::{Deserialize, Serialize};

use crate::WebhookUrl;

/// Where a notifiable receives Discord messages: an incoming webhook, a channel the bot posts to,
/// or a user the bot sends a direct message.
///
/// ```
/// use laravel_discord_channel::Route;
///
/// let webhook = Route::webhook("https://discord.com/api/webhooks/123/secret");
/// let channel = Route::channel(1_234_567_890_123_456_789);
/// let user = Route::user(80_351_110_224_678_912);
/// let configured = Route::configured();
///
/// assert!(!format!("{webhook:?}").contains("secret"));
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Route(pub(crate) Destination);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Destination {
    Webhook { url: WebhookUrl },
    Channel { id: u64 },
    User { id: u64 },
    Configured,
}

impl Route {
    /// Post to this incoming webhook URL, as in `https://discord.com/api/webhooks/{id}/{token}`.
    pub fn webhook(url: impl Into<String>) -> Self {
        Self(Destination::Webhook {
            url: WebhookUrl::new(url),
        })
    }

    /// Post to this channel as the bot whose token is `DISCORD_BOT_TOKEN`.
    pub fn channel(id: u64) -> Self {
        Self(Destination::Channel { id })
    }

    /// Send a direct message to this user as the bot whose token is `DISCORD_BOT_TOKEN`.
    ///
    /// Each send opens the bot's direct message channel with the user, which Discord creates the
    /// first time and returns after that, then posts to it. Discord refuses users who share no
    /// server with the bot or don't accept direct messages from it.
    pub fn user(id: u64) -> Self {
        Self(Destination::User { id })
    }

    /// Post to the webhook in `DISCORD_WEBHOOK_URL`, such as an operations channel.
    pub fn configured() -> Self {
        Self(Destination::Configured)
    }
}
