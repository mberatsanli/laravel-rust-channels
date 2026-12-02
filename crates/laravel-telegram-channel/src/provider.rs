use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use teloxide_core::Bot;

use crate::{BotToken, TelegramConfig, TelegramError};

/// Registers the Telegram channel's configuration and its shared bot client.
///
/// ```no_run
/// use laravel::Application;
/// use laravel_telegram_channel::TelegramServiceProvider;
///
/// Application::configure().with_providers(|providers| {
///     providers.add(TelegramServiceProvider);
/// });
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct TelegramServiceProvider;

impl ServiceProvider for TelegramServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.singleton(async |app| Ok(Bots::new(app.config().section::<TelegramConfig>())?));
    }
}

/// One HTTP connection pool for every bot token the application sends with. teloxide keeps its
/// client inside a `Bot`, so `base` is a bot without a token that only lends its client...
pub(crate) struct Bots {
    base: Bot,
    default_token: Option<BotToken>,
}

impl Bots {
    fn new(config: &TelegramConfig) -> Result<Self, TelegramError> {
        let api_url = config
            .api_url
            .parse()
            .map_err(|error| TelegramError::InvalidApiUrl(Box::new(error)))?;

        Ok(Self {
            base: Bot::new("").set_api_url(api_url),
            default_token: config.bot_token.clone(),
        })
    }

    pub(crate) fn bot(&self, token: Option<&BotToken>) -> Result<Bot, TelegramError> {
        let token = token
            .or(self.default_token.as_ref())
            .ok_or(TelegramError::MissingToken)?;

        Ok(Bot::with_client(token.expose(), self.base.client().clone()).set_api_url(self.base.api_url()))
    }
}
