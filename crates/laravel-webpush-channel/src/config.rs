use std::convert::Infallible;
use std::fmt;
use std::str::FromStr;

use laravel::config::Section;

/// The Web Push channel's settings, read from the environment.
///
/// | Field | Variable | Default |
/// | --- | --- | --- |
/// | `public_key` | `WEBPUSH_VAPID_PUBLIC_KEY` | None |
/// | `private_key` | `WEBPUSH_VAPID_PRIVATE_KEY` | None |
/// | `subject` | `WEBPUSH_SUBJECT` | None |
/// | `ttl` | `WEBPUSH_TTL` | `2419200` (28 days) |
///
/// The `Debug` output never includes the private key.
///
/// ```
/// use laravel::config::Env;
/// use laravel_webpush_channel::WebPushConfig;
///
/// let config = WebPushConfig::from_env(&Env::from_iter([("WEBPUSH_SUBJECT", "mailto:ops@example.com")]));
///
/// assert_eq!(config.subject.as_deref(), Some("mailto:ops@example.com"));
/// assert_eq!(config.ttl, 2_419_200);
/// ```
#[derive(Clone, Section)]
#[non_exhaustive]
pub struct WebPushConfig {
    /// The VAPID public key, URL-safe base64, that browsers pass to `pushManager.subscribe`.
    #[env("WEBPUSH_VAPID_PUBLIC_KEY")]
    pub public_key: Option<String>,

    /// The VAPID private key, as a URL-safe base64 P-256 scalar, that signs each request.
    #[env("WEBPUSH_VAPID_PRIVATE_KEY")]
    pub private_key: Option<VapidPrivateKey>,

    /// Who push services may contact about your messages, as in `mailto:ops@example.com`.
    #[env("WEBPUSH_SUBJECT")]
    pub subject: Option<String>,

    /// How many seconds a push service keeps a message for an offline browser, unless the
    /// message sets its own.
    #[env("WEBPUSH_TTL", default = 2_419_200)]
    pub ttl: u32,
}

impl fmt::Debug for WebPushConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WebPushConfig")
            .field("public_key", &self.public_key)
            .field("private_key", &self.private_key)
            .field("subject", &self.subject)
            .field("ttl", &self.ttl)
            .finish()
    }
}

/// A VAPID private key, whose `Debug` output is redacted.
///
/// ```
/// use laravel_webpush_channel::VapidPrivateKey;
///
/// let key = VapidPrivateKey::new("IQ9Ur0ykXoHS9gzfYX0aBjy9lvdrjx_PFUXmie9YRcY");
///
/// assert_eq!(format!("{key:?}"), "VapidPrivateKey([redacted])");
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct VapidPrivateKey(String);

impl VapidPrivateKey {
    /// Wrap a URL-safe base64 private key.
    pub fn new(key: impl Into<String>) -> Self {
        Self(key.into())
    }

    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl FromStr for VapidPrivateKey {
    type Err = Infallible;

    fn from_str(key: &str) -> Result<Self, Self::Err> {
        Ok(Self::new(key))
    }
}

impl fmt::Debug for VapidPrivateKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("VapidPrivateKey([redacted])")
    }
}
