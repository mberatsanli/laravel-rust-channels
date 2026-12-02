use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use p256::PublicKey;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::WebPushError;
use crate::encryption::Receiver;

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

    pub(crate) fn endpoint(&self) -> &str {
        &self.endpoint
    }

    /// The endpoint's origin, which a VAPID token names as its audience.
    pub(crate) fn origin(&self) -> Result<String, WebPushError> {
        let endpoint = Url::parse(&self.endpoint).map_err(WebPushError::encryption)?;
        // The framework's HTTP client can't post to another scheme, so an `ftp:` or `wss:`
        // endpoint would otherwise fail as `Unreachable`, as if a later attempt could succeed...
        if !matches!(endpoint.scheme(), "http" | "https") {
            return Err(WebPushError::encryption(MalformedSubscription::Endpoint));
        }

        Ok(endpoint.origin().unicode_serialization())
    }

    /// The keys to encrypt messages for this subscription with.
    pub(crate) fn receiver(&self) -> Result<Receiver, WebPushError> {
        // The decoders' errors quote bytes of the keys, so only which key is malformed is kept.
        let public_key = URL_SAFE_NO_PAD
            .decode(&self.keys.p256dh)
            .ok()
            .and_then(|key| PublicKey::from_sec1_bytes(&key).ok())
            .ok_or_else(|| WebPushError::encryption(MalformedSubscription::P256dh))?;
        let auth = URL_SAFE_NO_PAD
            .decode(&self.keys.auth)
            .ok()
            .and_then(|auth| auth.try_into().ok())
            .ok_or_else(|| WebPushError::encryption(MalformedSubscription::Auth))?;

        Ok(Receiver { public_key, auth })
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

#[derive(Debug, thiserror::Error)]
enum MalformedSubscription {
    #[error("the endpoint isn't an `http` or `https` URL")]
    Endpoint,
    #[error("`p256dh` isn't a URL-safe base64 P-256 public key")]
    P256dh,
    #[error("`auth` isn't 16 bytes of URL-safe base64")]
    Auth,
}
