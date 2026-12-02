use std::convert::Infallible;
use std::fmt;
use std::str::FromStr;

use laravel::config::Section;

/// The Telegram channel's settings, read from the environment.
///
/// | Field | Variable | Default |
/// | --- | --- | --- |
/// | `bot_token` | `TELEGRAM_BOT_TOKEN` | None |
/// | `api_url` | `TELEGRAM_API_URL` | `https://api.telegram.org` |
///
/// A [route](crate::Route) with its own token uses that token instead of `bot_token`. The
/// `Debug` output never includes a token.
///
/// ```
/// use laravel::config::Env;
/// use laravel_telegram_channel::TelegramConfig;
///
/// let config = TelegramConfig::from_env(&Env::from_iter([("TELEGRAM_BOT_TOKEN", "123:abc")]));
///
/// assert!(config.bot_token.is_some());
/// assert_eq!(config.api_url, "https://api.telegram.org");
/// ```
#[derive(Clone, Section)]
#[non_exhaustive]
pub struct TelegramConfig {
    /// The bot token from BotFather.
    #[env("TELEGRAM_BOT_TOKEN")]
    pub bot_token: Option<BotToken>,

    /// The Bot API's base URL, such as a self-hosted Bot API server.
    #[env("TELEGRAM_API_URL", default = "https://api.telegram.org")]
    pub api_url: String,
}

impl fmt::Debug for TelegramConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TelegramConfig")
            .field("bot_token", &self.bot_token)
            .field("api_url", &self.api_url)
            .finish()
    }
}

/// A bot token, whose `Debug` output is redacted.
///
/// ```
/// use laravel_telegram_channel::BotToken;
///
/// let token = BotToken::new("123456:ABC-DEF");
///
/// assert_eq!(format!("{token:?}"), "BotToken([redacted])");
/// ```
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct BotToken(String);

impl BotToken {
    /// Wrap a bot token from BotFather.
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
