use laravel::notification;
use twilight_model::channel::message::embed::{
    Embed as TwilightEmbed, EmbedAuthor, EmbedField, EmbedFooter, EmbedImage, EmbedThumbnail,
};
use twilight_model::id::Id;

use crate::provider::DiscordClient;
use crate::route::{Destination, webhook_parts};
use crate::{DiscordMessage, Embed, Route};

/// The Discord notification channel.
///
/// A notification adds it with a `#[via(Discord)]` method that returns a [`DiscordMessage`],
/// and its notifiables implement `Receives<Discord>` to return a [`Route`].
#[derive(Clone, Copy)]
pub struct Discord;

#[notification::channel(name = "laravel-discord-channel.send.v1")]
impl Discord {
    async fn send(route: Route, message: DiscordMessage) -> laravel::Result<()> {
        let client = laravel::resolve::<DiscordClient>().await?;
        match route.0 {
            Destination::Channel { id } => create_message(&client, id, &message).await,
            Destination::Webhook { url } => execute_webhook(&client, &url, &message).await,
            Destination::Configured => {
                let url = client.webhook_url.as_deref().ok_or_else(|| {
                    laravel::Error::msg(
                        "the Discord route uses the configured webhook, but `DISCORD_WEBHOOK_URL` isn't set",
                    )
                })?;
                execute_webhook(&client, url, &message).await
            }
        }
    }

    fn check(message: &DiscordMessage) -> laravel::Result<()> {
        message.check()
    }
}

async fn create_message(client: &DiscordClient, channel_id: u64, message: &DiscordMessage) -> laravel::Result<()> {
    if !client.has_token {
        return Err(laravel::Error::msg(
            "the Discord route is a channel, but `DISCORD_BOT_TOKEN` isn't set",
        ));
    }
    let channel_id =
        Id::new_checked(channel_id).ok_or_else(|| laravel::Error::msg("a Discord channel ID can't be 0"))?;
    let embeds = message.twilight_embeds();

    let mut request = client.http.create_message(channel_id).embeds(&embeds).tts(message.tts);
    if let Some(content) = &message.content {
        request = request.content(content);
    }

    request.await.map_err(failed)?;

    Ok(())
}

async fn execute_webhook(client: &DiscordClient, url: &str, message: &DiscordMessage) -> laravel::Result<()> {
    let (id, token) = webhook_parts(url)
        .and_then(|(id, token)| Some((Id::new_checked(id)?, token)))
        .ok_or_else(|| laravel::Error::msg("the Discord webhook URL isn't a `.../webhooks/{id}/{token}` URL"))?;
    let embeds = message.twilight_embeds();
    let mut request = client.http.execute_webhook(id, token).embeds(&embeds).tts(message.tts);
    if let Some(content) = &message.content {
        request = request.content(content);
    }
    if let Some(username) = &message.username {
        request = request.username(username);
    }
    if let Some(avatar_url) = &message.avatar_url {
        request = request.avatar_url(avatar_url);
    }

    request.await.map_err(failed)?;

    Ok(())
}

/// twilight's errors name the status and Discord's reply, never the webhook's token.
fn failed(error: twilight_http::Error) -> laravel::Error {
    laravel::Error::new(500, error).context("couldn't send the Discord message")
}

impl DiscordMessage {
    fn twilight_embeds(&self) -> Vec<TwilightEmbed> {
        self.embeds.iter().map(Embed::to_twilight).collect()
    }
}

impl Embed {
    fn to_twilight(&self) -> TwilightEmbed {
        TwilightEmbed {
            author: self.author.clone().map(|name| EmbedAuthor {
                icon_url: None,
                name,
                proxy_icon_url: None,
                url: None,
            }),
            color: self.color,
            description: self.description.clone(),
            fields: self
                .fields
                .iter()
                .map(|field| EmbedField {
                    inline: field.inline,
                    name: field.name.clone(),
                    value: field.value.clone(),
                })
                .collect(),
            flags: None,
            footer: self.footer.clone().map(|text| EmbedFooter {
                icon_url: None,
                proxy_icon_url: None,
                text,
            }),
            image: self.image_url.clone().map(|url| EmbedImage {
                height: None,
                proxy_url: None,
                url,
                width: None,
                content_type: None,
                placeholder: None,
                placeholder_version: None,
                flags: None,
            }),
            kind: "rich".to_owned(),
            provider: None,
            thumbnail: self.thumbnail_url.clone().map(|url| EmbedThumbnail {
                height: None,
                proxy_url: None,
                url,
                width: None,
            }),
            timestamp: None,
            title: self.title.clone(),
            url: self.url.clone(),
            video: None,
        }
    }
}
