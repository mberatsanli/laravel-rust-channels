use core::error::Error as StdError;

/// Why the Telegram channel couldn't send a message.
///
/// Sending a notification returns these inside a `laravel::Error`, such as to tell a user who
/// blocked the bot from an outage:
///
/// ```
/// use laravel_telegram_channel::TelegramError;
///
/// fn blocked_the_bot(error: &laravel::Error) -> bool {
///     error.chain().any(|source| {
///         matches!(
///             source.downcast_ref(),
///             Some(TelegramError::Rejected { reason }) if reason.contains("bot was blocked by the user")
///         )
///     })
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

    /// Telegram refused the message for a reason its client recognizes, such as a chat that
    /// doesn't exist or a user who blocked the bot. Sending it again fails the same way.
    #[error("Telegram refused the message: {reason}")]
    Rejected {
        /// Telegram's description, such as `Bad Request: chat not found`.
        reason: String,
    },

    /// The group became a supergroup with a new chat ID, and messages to the old ID fail.
    #[error("the Telegram group is now the supergroup {chat_id}; send to that chat ID")]
    ChatMigrated {
        /// The supergroup's chat ID.
        chat_id: i64,
    },

    /// The request failed in a way that sending again may fix: Telegram couldn't be reached or
    /// didn't answer in time, asked the bot to wait, or gave a reason its client doesn't
    /// recognize. teloxide redacts the bot token from the URL in these errors.
    #[error("couldn't send the Telegram message")]
    Request(#[source] Box<dyn StdError + Send + Sync>),
}
