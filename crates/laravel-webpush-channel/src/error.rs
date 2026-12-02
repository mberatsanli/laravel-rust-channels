use core::error::Error as StdError;

/// Why the Web Push channel couldn't send a message.
///
/// Sending a notification returns these inside a `laravel::Error`. Find one in the error's
/// chain, such as to delete a subscription the browser dropped:
///
/// ```
/// use laravel_webpush_channel::WebPushError;
///
/// fn is_gone(error: &laravel::Error) -> bool {
///     error
///         .chain()
///         .any(|source| matches!(source.downcast_ref(), Some(WebPushError::SubscriptionGone { .. })))
/// }
/// ```
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum WebPushError {
    /// `WEBPUSH_VAPID_PRIVATE_KEY` isn't set.
    #[error("`WEBPUSH_VAPID_PRIVATE_KEY` isn't set")]
    MissingPrivateKey,

    /// `WEBPUSH_SUBJECT` isn't set.
    #[error("`WEBPUSH_SUBJECT` isn't set; set it to a `mailto:` or `https:` URL push services can contact")]
    MissingSubject,

    /// The VAPID private key isn't a URL-safe base64 P-256 key.
    #[error("`WEBPUSH_VAPID_PRIVATE_KEY` isn't a URL-safe base64 P-256 private key")]
    InvalidPrivateKey(#[source] Box<dyn StdError + Send + Sync>),

    /// The public key in the configuration doesn't belong to the private key.
    #[error(
        "`WEBPUSH_VAPID_PUBLIC_KEY` doesn't match `WEBPUSH_VAPID_PRIVATE_KEY`; browsers subscribed with it would reject every message"
    )]
    KeyMismatch,

    /// The message breaks a limit the push service would refuse it for.
    #[error("the web push message can't be sent: {}", .problems.join("; "))]
    InvalidMessage {
        /// What's wrong with the message.
        problems: Vec<String>,
    },

    /// The message couldn't be encrypted or signed for the subscription, such as when its keys
    /// or its endpoint are malformed.
    #[error("couldn't encrypt the web push message for the subscription")]
    Encryption(#[source] Box<dyn StdError + Send + Sync>),

    /// The push service no longer knows the subscription, so delete it.
    #[error("the push subscription is gone (HTTP {status}); delete it")]
    SubscriptionGone {
        /// `404` or `410`.
        status: u16,
    },

    /// The push service refused the message.
    #[error("the push service refused the message with HTTP {status}: {body}")]
    Rejected {
        /// The response's status.
        status: u16,
        /// The start of the response's body.
        body: String,
    },

    /// No response arrived from the push service. The HTTP client's error isn't kept, because it
    /// names the subscription's endpoint.
    #[error("couldn't reach the push service{}", if *.timed_out { " in time" } else { "" })]
    Unreachable {
        /// Whether the request ran out of time rather than failing to connect.
        timed_out: bool,
    },
}

impl WebPushError {
    pub(crate) fn encryption(error: impl StdError + Send + Sync + 'static) -> Self {
        Self::Encryption(Box::new(error))
    }
}
