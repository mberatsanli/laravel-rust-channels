use core::error::Error as StdError;

/// Why the Discord channel couldn't send a message.
///
/// Sending a notification returns these inside a `laravel::Error`, such as to tell a deleted
/// webhook from an outage:
///
/// ```
/// use laravel_discord_channel::DiscordError;
///
/// fn is_invalid(error: &laravel::Error) -> bool {
///     error
///         .chain()
///         .any(|source| matches!(source.downcast_ref(), Some(DiscordError::InvalidMessage { .. })))
/// }
/// ```
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum DiscordError {
    /// A channel route needs `DISCORD_BOT_TOKEN`.
    #[error("the Discord route is a channel, but `DISCORD_BOT_TOKEN` isn't set")]
    MissingBotToken,

    /// [`Route::configured`](crate::Route::configured) needs `DISCORD_WEBHOOK_URL`.
    #[error("the Discord route uses the configured webhook, but `DISCORD_WEBHOOK_URL` isn't set")]
    MissingWebhookUrl,

    /// The webhook URL doesn't end in `/webhooks/{id}/{token}`.
    #[error("the Discord webhook URL isn't a `.../webhooks/{{id}}/{{token}}` URL")]
    InvalidWebhookUrl,

    /// A channel ID of `0`, which Discord never assigns.
    #[error("a Discord channel ID can't be 0")]
    InvalidChannelId,

    /// The message breaks a limit Discord would refuse it for.
    #[error("the Discord message can't be sent: {}", .problems.join("; "))]
    InvalidMessage {
        /// What's wrong with the message.
        problems: Vec<String>,
    },

    /// Discord refused the message or couldn't be reached. twilight's errors name the status
    /// and Discord's reply, never a webhook's token.
    #[error("couldn't send the Discord message")]
    Request(#[source] Box<dyn StdError + Send + Sync>),
}
