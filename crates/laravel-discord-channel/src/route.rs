use serde::{Deserialize, Serialize};

use crate::WebhookUrl;

/// Where a notifiable receives Discord messages: an incoming webhook or a channel the bot posts to.
///
/// ```
/// use laravel_discord_channel::Route;
///
/// let webhook = Route::webhook("https://discord.com/api/webhooks/123/secret");
/// let channel = Route::channel(1_234_567_890_123_456_789);
/// let configured = Route::configured();
///
/// assert!(!format!("{webhook:?}").contains("secret"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Route(pub(crate) Destination);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Destination {
    Webhook { url: WebhookUrl },
    Channel { id: u64 },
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

    /// Post to the webhook in `DISCORD_WEBHOOK_URL`, such as an operations channel.
    pub fn configured() -> Self {
        Self(Destination::Configured)
    }
}
