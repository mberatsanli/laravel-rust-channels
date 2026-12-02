use std::fmt;

use serde::{Deserialize, Serialize};

/// A browser's push subscription: where to send messages and the keys to encrypt them with.
///
/// It has the shape of the browser's `PushSubscription.toJSON()`, so you may store that JSON and
/// deserialize it:
///
/// ```
/// use laravel_webpush_channel::Subscription;
///
/// let subscription: Subscription = serde_json::from_str(r#"{
///     "endpoint": "https://fcm.googleapis.com/fcm/send/abc",
///     "keys": { "p256dh": "BNcRdre...", "auth": "tBHI..." }
/// }"#)?;
///
/// let same = Subscription::new("https://fcm.googleapis.com/fcm/send/abc", "BNcRdre...", "tBHI...");
/// assert_eq!(subscription, same);
/// # Ok::<(), serde_json::Error>(())
/// ```
///
/// The `Debug` output names only the push service's host, because the endpoint and keys let
/// anyone send to the browser.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subscription {
    endpoint: String,
    keys: Keys,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Keys {
    p256dh: String,
    auth: String,
}

impl Subscription {
    /// A subscription from its endpoint and its URL-safe base64 `p256dh` and `auth` keys.
    pub fn new(endpoint: impl Into<String>, p256dh: impl Into<String>, auth: impl Into<String>) -> Self {
        Self {
            endpoint: endpoint.into(),
            keys: Keys {
                p256dh: p256dh.into(),
                auth: auth.into(),
            },
        }
    }

    pub(crate) fn to_web_push(&self) -> web_push::SubscriptionInfo {
        web_push::SubscriptionInfo::new(&self.endpoint, &self.keys.p256dh, &self.keys.auth)
    }

    fn host(&self) -> &str {
        let rest = self
            .endpoint
            .split_once("://")
            .map_or(self.endpoint.as_str(), |(_, rest)| rest);
        rest.split(['/', '?', '#']).next().unwrap_or_default()
    }
}

impl fmt::Debug for Subscription {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Subscription")
            .field("host", &self.host())
            .finish_non_exhaustive()
    }
}
