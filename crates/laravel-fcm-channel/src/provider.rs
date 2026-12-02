use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

use crate::FcmConfig;
use crate::auth::FcmAuth;

/// Registers the FCM channel's configuration and its service account.
pub struct FcmServiceProvider;

impl ServiceProvider for FcmServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.singleton(async |app| FcmAuth::new(app.config().section::<FcmConfig>()).await);
    }
}
