use laravel::config::Section;

/// The Telegram channel's settings, read from the environment.
#[derive(Clone, Section)]
pub struct TelegramConfig {
    /// The bot token from BotFather, used unless a route carries its own.
    #[env("TELEGRAM_BOT_TOKEN")]
    pub bot_token: Option<String>,

    /// The Bot API's base URL, such as a self-hosted Bot API server.
    #[env("TELEGRAM_API_URL", default = "https://api.telegram.org")]
    pub api_url: String,
}
