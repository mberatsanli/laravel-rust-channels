use laravel::config::Section;

/// The Discord channel's settings, read from the environment.
#[derive(Clone, Section)]
pub struct DiscordConfig {
    /// The bot token that posts to [channel routes](crate::Route::channel).
    #[env("DISCORD_BOT_TOKEN")]
    pub bot_token: Option<String>,

    /// The webhook that [`Route::configured`](crate::Route::configured) posts to.
    #[env("DISCORD_WEBHOOK_URL")]
    pub webhook_url: Option<String>,

    /// A host, as in `discord-proxy:3000`, that receives Discord API requests in place of
    /// `discord.com`, such as twilight's HTTP proxy.
    #[env("DISCORD_API_PROXY")]
    pub api_proxy: Option<String>,

    /// Whether to reach the proxy over plain HTTP rather than HTTPS.
    #[env("DISCORD_API_PROXY_HTTP", default = false)]
    pub api_proxy_http: bool,
}
