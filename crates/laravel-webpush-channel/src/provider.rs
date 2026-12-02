use laravel::config::{Config, Env};
use laravel::container::Container;
use laravel::foundation::ServiceProvider;

use crate::{WebPushConfig, WebPushError, vapid};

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
    let signing_key = vapid::signing_key(private_key)?;

    if let Some(public_key) = &config.public_key
        && vapid::public_key(&signing_key) != public_key.trim_end_matches('=')
    {
        return Err(WebPushError::KeyMismatch);
    }

    Ok(())
}
