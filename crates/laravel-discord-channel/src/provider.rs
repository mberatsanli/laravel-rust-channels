use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use twilight_http::Client;

use crate::DiscordConfig;

/// Registers the Discord channel's configuration and its shared API client.
pub struct DiscordServiceProvider;

impl ServiceProvider for DiscordServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.singleton(async |app| Ok(DiscordClient::new(app.config().section::<DiscordConfig>())));
    }
}

/// One client, so Discord's rate limits are tracked across every message the application sends.
pub(crate) struct DiscordClient {
    pub(crate) http: Client,
    pub(crate) has_token: bool,
    pub(crate) webhook_url: Option<String>,
}

impl DiscordClient {
    fn new(config: &DiscordConfig) -> Self {
        let mut builder = Client::builder();
        if let Some(token) = &config.bot_token {
            builder = builder.token(token.clone());
        }
        if let Some(proxy) = &config.api_proxy {
            builder = builder.proxy(proxy.clone(), config.api_proxy_http);
        }

        Self {
            http: builder.build(),
            has_token: config.bot_token.is_some(),
            webhook_url: config.webhook_url.clone(),
        }
    }
}
