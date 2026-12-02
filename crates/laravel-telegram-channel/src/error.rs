use core::error::Error as StdError;

/// Why the Telegram channel couldn't send a message.
///
/// Sending a notification returns these inside a `laravel::Error`:
///
/// ```
/// use laravel_telegram_channel::TelegramError;
///
/// fn is_missing_token(error: &laravel::Error) -> bool {
///     error
///         .chain()
///         .any(|source| matches!(source.downcast_ref(), Some(TelegramError::MissingToken)))
/// }
/// ```
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum TelegramError {
    /// Neither the route nor `TELEGRAM_BOT_TOKEN` has a bot token.
    #[error("the Telegram route has no bot token; set `TELEGRAM_BOT_TOKEN` or give the route a token")]
    MissingToken,

    /// `TELEGRAM_API_URL` isn't a URL.
    #[error("`TELEGRAM_API_URL` isn't a valid URL")]
    InvalidApiUrl(#[source] Box<dyn StdError + Send + Sync>),

    /// The message breaks a limit Telegram would refuse it for.
    #[error("the Telegram message can't be sent: {}", .problems.join("; "))]
    InvalidMessage {
        /// What's wrong with the message.
        problems: Vec<String>,
    },

    /// Telegram refused the message or couldn't be reached. teloxide redacts the bot token from
    /// the URL in these errors.
    #[error("couldn't send the Telegram message")]
    Request(#[source] Box<dyn StdError + Send + Sync>),
}
