use core::error::Error as StdError;

/// Why the FCM channel couldn't send a message.
///
/// Sending a notification returns these inside a `laravel::Error`. When FCM itself refuses a
/// message, such as for a stale registration token, the error holds the HTTP client's error
/// instead, so a queued delivery stops retrying a `4xx` refusal.
///
/// ```
/// use laravel_fcm_channel::FcmError;
///
/// fn is_misconfigured(error: &laravel::Error) -> bool {
///     error.chain().any(|source| {
///         matches!(source.downcast_ref(), Some(FcmError::Credentials(_) | FcmError::MissingProject(_)))
///     })
/// }
/// ```
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum FcmError {
    /// The service account in `FCM_CREDENTIALS`, or Google's application default credentials,
    /// couldn't be loaded.
    #[error("couldn't load the FCM credentials")]
    Credentials(#[source] Box<dyn StdError + Send + Sync>),

    /// Neither `FCM_PROJECT_ID` nor the credentials name a Firebase project.
    #[error("`FCM_PROJECT_ID` isn't set and the credentials don't name a project")]
    MissingProject(#[source] Box<dyn StdError + Send + Sync>),

    /// Google didn't grant an access token for the service account.
    #[error("couldn't get an FCM access token")]
    Token(#[source] Box<dyn StdError + Send + Sync>),

    /// Google didn't answer the token request within 30 seconds.
    #[error("Google didn't answer the FCM access token request in time")]
    TokenTimedOut,

    /// The message breaks a limit FCM would refuse it for.
    #[error("the FCM message can't be sent: {}", .problems.join("; "))]
    InvalidMessage {
        /// What's wrong with the message.
        problems: Vec<String>,
    },
}
