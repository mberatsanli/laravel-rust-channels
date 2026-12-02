use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::config::{Config, Env};
use laravel::container::Container;
use laravel::foundation::ServiceProvider;
use web_push::{PartialVapidSignatureBuilder, VapidSignatureBuilder};

use crate::{VapidPrivateKey, WebPushConfig, WebPushError};

/// Registers the Web Push channel's configuration, and checks the VAPID keys at boot.
///
/// ```no_run
/// use laravel::Application;
/// use laravel_webpush_channel::WebPushServiceProvider;
///
/// Application::configure().with_providers(|providers| {
///     providers.add(WebPushServiceProvider);
/// });
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct WebPushServiceProvider;

impl ServiceProvider for WebPushServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn boot(&self, app: &Container) -> impl Future<Output = laravel::Result<()>> + Send {
        std::future::ready(check_keys(app.config().section::<WebPushConfig>()).map_err(Into::into))
    }
}

/// Fail the boot when the VAPID keys can't sign, rather than on every message...
fn check_keys(config: &WebPushConfig) -> Result<(), WebPushError> {
    let Some(private_key) = &config.private_key else {
        return Ok(());
    };
    let signer = signer(private_key)?;

    if let Some(public_key) = &config.public_key
        && URL_SAFE_NO_PAD.encode(signer.get_public_key()) != public_key.trim_end_matches('=')
    {
        return Err(WebPushError::KeyMismatch);
    }

    Ok(())
}

/// The length of a P-256 private key.
const KEY_LENGTH: usize = 32;

pub(crate) fn signer(private_key: &VapidPrivateKey) -> Result<PartialVapidSignatureBuilder, WebPushError> {
    let encoded = private_key.expose();
    // `base64`'s error names the offending byte of the key, so only the kind of problem is kept.
    let decoded = URL_SAFE_NO_PAD
        .decode(encoded)
        .map_err(|_secret| WebPushError::InvalidPrivateKey(Box::new(KeyFormat::NotBase64)))?;
    // web-push turns the decoded key into a fixed-size array with an assertion, so any other
    // length would panic instead of returning its error.
    if decoded.len() != KEY_LENGTH {
        return Err(WebPushError::InvalidPrivateKey(Box::new(KeyFormat::WrongLength(
            decoded.len(),
        ))));
    }

    VapidSignatureBuilder::from_base64_no_sub(encoded).map_err(|error| WebPushError::InvalidPrivateKey(Box::new(error)))
}

#[derive(Debug, thiserror::Error)]
enum KeyFormat {
    #[error("it isn't URL-safe base64 without padding")]
    NotBase64,
    #[error("it decodes to {0} bytes instead of {KEY_LENGTH}")]
    WrongLength(usize),
}
