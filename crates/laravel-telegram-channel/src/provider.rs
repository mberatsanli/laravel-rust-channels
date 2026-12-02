use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use teloxide_core::Bot;

use crate::TelegramConfig;

/// Registers the Telegram channel's configuration and its shared bot client.
pub struct TelegramServiceProvider;

impl ServiceProvider for TelegramServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.singleton(async |app| {
            let config = app.config().section::<TelegramConfig>();
            Bots::new(config)
        });
    }
}

/// One HTTP connection pool for every bot token the application sends with.
pub(crate) struct Bots {
    base: Bot,
    default_token: Option<String>,
}

impl Bots {
    fn new(config: &TelegramConfig) -> laravel::Result<Self> {
        let api_url = config
            .api_url
            .parse()
            .map_err(|error| laravel::Error::msg(format!("`TELEGRAM_API_URL` isn't a valid URL: {error}")))?;

        Ok(Self {
            base: Bot::new("").set_api_url(api_url),
            default_token: config.bot_token.clone(),
        })
    }

    pub(crate) fn bot(&self, token: Option<&str>) -> laravel::Result<Bot> {
        let token = token.or(self.default_token.as_deref()).ok_or_else(|| {
            laravel::Error::msg(
                "the Telegram route has no bot token; set `TELEGRAM_BOT_TOKEN` or give the route a token",
            )
        })?;

        Ok(Bot::with_client(token, self.base.client().clone()).set_api_url(self.base.api_url()))
    }
}
