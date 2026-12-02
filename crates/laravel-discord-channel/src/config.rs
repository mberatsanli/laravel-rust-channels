use std::convert::Infallible;
use std::fmt;
use std::str::FromStr;

use laravel::config::Section;
use serde::{Deserialize, Serialize};

/// The Discord channel's settings, read from the environment.
///
/// | Field | Variable | Default |
/// | --- | --- | --- |
/// | `bot_token` | `DISCORD_BOT_TOKEN` | None |
/// | `webhook_url` | `DISCORD_WEBHOOK_URL` | None |
/// | `api_proxy` | `DISCORD_API_PROXY` | None |
/// | `api_proxy_http` | `DISCORD_API_PROXY_HTTP` | `false` |
///
/// The `Debug` output never includes the token or the webhook's URL.
///
/// ```
/// use laravel::config::Env;
/// use laravel_discord_channel::DiscordConfig;
///
/// let config = DiscordConfig::from_env(&Env::from_iter([("DISCORD_BOT_TOKEN", "MTk4.secret")]));
///
/// assert!(config.bot_token.is_some());
/// assert!(!format!("{config:?}").contains("secret"));
/// ```
#[derive(Clone, Section)]
#[non_exhaustive]
pub struct DiscordConfig {
    /// The bot token that posts to [channel](crate::Route::channel) and
    /// [user](crate::Route::user) routes.
    #[env("DISCORD_BOT_TOKEN")]
    pub bot_token: Option<BotToken>,

    /// The webhook that [`Route::configured`](crate::Route::configured) posts to.
    #[env("DISCORD_WEBHOOK_URL")]
    pub webhook_url: Option<WebhookUrl>,

    /// A host, as in `discord-proxy:3000`, that receives Discord API requests in place of
    /// `discord.com`, such as twilight's HTTP proxy.
    #[env("DISCORD_API_PROXY")]
    pub api_proxy: Option<String>,

    /// Whether to reach the proxy over plain HTTP rather than HTTPS.
    #[env("DISCORD_API_PROXY_HTTP", default = false)]
    pub api_proxy_http: bool,
}

impl fmt::Debug for DiscordConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DiscordConfig")
            .field("bot_token", &self.bot_token)
            .field("webhook_url", &self.webhook_url)
            .field("api_proxy", &self.api_proxy)
            .field("api_proxy_http", &self.api_proxy_http)
            .finish()
    }
}

/// A bot token, whose `Debug` output is redacted.
///
/// ```
/// use laravel_discord_channel::BotToken;
///
/// assert_eq!(format!("{:?}", BotToken::new("MTk4.secret")), "BotToken([redacted])");
/// ```
#[derive(Clone)]
pub struct BotToken(String);

impl BotToken {
    /// Wrap a bot token from the Discord developer portal.
    pub fn new(token: impl Into<String>) -> Self {
        Self(token.into())
    }

    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl FromStr for BotToken {
    type Err = Infallible;

    fn from_str(token: &str) -> Result<Self, Self::Err> {
        Ok(Self::new(token))
    }
}

impl fmt::Debug for BotToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BotToken([redacted])")
    }
}

/// An incoming webhook's URL, whose `Debug` output is redacted because the URL holds the
/// webhook's token.
///
/// ```
/// use laravel_discord_channel::WebhookUrl;
///
/// let url = WebhookUrl::new("https://discord.com/api/webhooks/123/secret");
///
/// assert_eq!(format!("{url:?}"), "WebhookUrl([redacted])");
/// ```
#[derive(Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WebhookUrl(String);

impl WebhookUrl {
    /// Wrap a URL as in `https://discord.com/api/webhooks/{id}/{token}`.
    pub fn new(url: impl Into<String>) -> Self {
        Self(url.into())
    }

    /// The webhook's ID and token, from the URL's last two path segments.
    pub(crate) fn parts(&self) -> Option<(u64, &str)> {
        let path = self.0.split(['?', '#']).next()?;
        let mut segments = path.trim_end_matches('/').rsplit('/');
        let token = segments.next().filter(|token| !token.is_empty())?;
        let id = segments.next()?.parse().ok()?;

        (segments.next() == Some("webhooks")).then_some((id, token))
    }
}

impl FromStr for WebhookUrl {
    type Err = Infallible;

    fn from_str(url: &str) -> Result<Self, Self::Err> {
        Ok(Self::new(url))
    }
}

impl fmt::Debug for WebhookUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("WebhookUrl([redacted])")
    }
}

#[cfg(test)]
mod tests {
    use super::WebhookUrl;

    #[test]
    fn webhook_urls_split_into_their_id_and_token() {
        let parts = |url: &str| WebhookUrl::new(url).parts().map(|(id, token)| (id, token.to_owned()));

        assert_eq!(
            parts("https://discord.com/api/webhooks/123/abc-DEF"),
            Some((123, "abc-DEF".into()))
        );
        assert_eq!(
            parts("https://discord.com/api/v10/webhooks/123/abc/?wait=true"),
            Some((123, "abc".into()))
        );
        assert_eq!(parts("https://discord.com/api/channels/123/abc"), None);
        assert_eq!(parts("https://discord.com/api/webhooks/abc/def"), None);
    }
}
