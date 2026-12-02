use std::fmt;

use serde::{Deserialize, Serialize};

/// Where a notifiable receives Discord messages: an incoming webhook or a channel the bot posts to.
///
/// ```
/// use laravel_discord_channel::Route;
///
/// let webhook = Route::webhook("https://discord.com/api/webhooks/123/secret");
/// let channel = Route::channel(1_234_567_890_123_456_789);
/// let configured = Route::configured();
/// ```
///
/// Debug output never includes a webhook's URL, because its token is part of it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Route(pub(crate) Destination);

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Destination {
    Webhook { url: String },
    Channel { id: u64 },
    Configured,
}

impl Route {
    /// Post to this incoming webhook URL, as in `https://discord.com/api/webhooks/{id}/{token}`.
    pub fn webhook(url: impl Into<String>) -> Self {
        Self(Destination::Webhook { url: url.into() })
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

impl fmt::Debug for Route {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Destination::Webhook { .. } => f.debug_struct("Route").field("webhook", &"[redacted]").finish(),
            Destination::Channel { id } => f.debug_struct("Route").field("channel", id).finish(),
            Destination::Configured => f.write_str("Route(configured)"),
        }
    }
}

/// A webhook's ID and token, from its URL's last two path segments.
pub(crate) fn webhook_parts(url: &str) -> Option<(u64, &str)> {
    let path = url.split(['?', '#']).next()?;
    let mut segments = path.trim_end_matches('/').rsplit('/');
    let token = segments.next().filter(|token| !token.is_empty())?;
    let id = segments.next()?.parse().ok()?;
    (segments.next() == Some("webhooks")).then_some((id, token))
}

#[cfg(test)]
mod tests {
    use super::webhook_parts;

    #[test]
    fn webhook_urls_split_into_their_id_and_token() {
        assert_eq!(
            webhook_parts("https://discord.com/api/webhooks/123/abc-DEF"),
            Some((123, "abc-DEF"))
        );
        assert_eq!(
            webhook_parts("https://discord.com/api/v10/webhooks/123/abc/?wait=true"),
            Some((123, "abc"))
        );
        assert_eq!(webhook_parts("https://discord.com/api/channels/123/abc"), None);
        assert_eq!(webhook_parts("https://discord.com/api/webhooks/abc/def"), None);
    }
}
