use core::error::Error as StdError;

/// Why the Discord channel couldn't send a message.
///
/// Sending a notification returns these inside a `laravel::Error`, such as to tell a deleted
/// webhook from an outage:
///
/// ```
/// use laravel_discord_channel::DiscordError;
///
/// const UNKNOWN_WEBHOOK: u64 = 10015;
///
/// fn webhook_is_gone(error: &laravel::Error) -> bool {
///     error.chain().any(|source| {
///         matches!(
///             source.downcast_ref(),
///             Some(DiscordError::Rejected { code: Some(UNKNOWN_WEBHOOK), .. })
///         )
///     })
/// }
/// ```
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum DiscordError {
    /// A [channel](crate::Route::channel) or [user](crate::Route::user) route needs
    /// `DISCORD_BOT_TOKEN`.
    #[error("the Discord route posts as the bot, but `DISCORD_BOT_TOKEN` isn't set")]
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

    /// A user ID of `0`, which Discord never assigns.
    #[error("a Discord user ID can't be 0")]
    InvalidUserId,

    /// The message breaks a limit Discord would refuse it for.
    #[error("the Discord message can't be sent: {}", .problems.join("; "))]
    InvalidMessage {
        /// What's wrong with the message.
        problems: Vec<String>,
    },

    /// Discord refused the message with a `4xx` status other than `408`, `409`, and `429`, such
    /// as for a deleted webhook, a channel the bot can't see, or a user who doesn't accept direct
    /// messages from the bot. Sending it again fails the same way.
    #[error("Discord refused the message")]
    Rejected {
        /// The response's status. A bot request after a `401` fails with `401` without reaching
        /// Discord, because the client stops using a token Discord refused.
        status: u16,
        /// Discord's JSON error code, such as `10015` for an unknown webhook, when its reply has
        /// one.
        code: Option<u64>,
        /// The Discord client's error, which quotes Discord's reply but never a webhook's token.
        #[source]
        source: Box<dyn StdError + Send + Sync>,
    },

    /// The request failed in a way that sending again may fix: Discord couldn't be reached in
    /// 10 seconds, answered with a server error, or sent a direct message channel that couldn't
    /// be read. twilight's errors name the status and Discord's reply, never a webhook's token.
    #[error("couldn't send the Discord message")]
    Request(#[source] Box<dyn StdError + Send + Sync>),
}
