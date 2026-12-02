use std::time::Duration;

use laravel::notification;
use twilight_http::Client;
use twilight_http::api_error::ApiError;
use twilight_http::error::ErrorType;
use twilight_model::channel::message::embed::{
    Embed as TwilightEmbed, EmbedAuthor, EmbedField, EmbedFooter, EmbedImage, EmbedThumbnail,
};
use twilight_model::id::Id;
use twilight_model::id::marker::{ChannelMarker, UserMarker};

use crate::provider::DiscordClient;
use crate::route::Destination;
use crate::{DiscordError, DiscordMessage, Embed, Route, WebhookUrl};

/// twilight's request timeout ends when the reply's headers arrive, before its body is read.
const REPLY_BODY_DEADLINE: Duration = Duration::from_secs(10);

/// The Discord notification channel.
///
/// A notification adds it with a `#[via(Discord)]` method that returns a [`DiscordMessage`],
/// and its notifiables implement `Receives<Discord>` to return a [`Route`]:
///
/// ```
/// use laravel::notification::Receives;
/// use laravel_discord_channel::{Discord, Route};
///
/// pub struct Team {
///     pub discord_channel_id: Option<u64>,
/// }
///
/// impl Receives<Discord> for Team {
///     fn route(&self) -> Option<Route> {
///         self.discord_channel_id.map(Route::channel)
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Discord;

#[notification::channel(name = "laravel-discord-channel.send.v1")]
impl Discord {
    async fn send(route: Route, mut message: DiscordMessage) -> laravel::Result<()> {
        let client = laravel::resolve::<DiscordClient>().await?;
        let embeds: Vec<TwilightEmbed> = std::mem::take(&mut message.embeds)
            .into_iter()
            .map(Embed::into_twilight)
            .collect();

        match route.0 {
            Destination::Channel { id } => {
                let bot = client.bot()?;
                let channel = Id::new_checked(id).ok_or(DiscordError::InvalidChannelId)?;
                create_message(bot, channel, &message, &embeds).await
            }
            Destination::User { id } => {
                let bot = client.bot()?;
                let user = Id::new_checked(id).ok_or(DiscordError::InvalidUserId)?;
                let channel = open_direct_message(bot, user).await?;
                create_message(bot, channel, &message, &embeds).await
            }
            Destination::Webhook { url } => execute_webhook(&client, &url, &message, &embeds).await,
            Destination::Configured => {
                let url = client.webhook_url.as_ref().ok_or(DiscordError::MissingWebhookUrl)?;
                execute_webhook(&client, url, &message, &embeds).await
            }
        }
    }

    fn check(message: &DiscordMessage) -> laravel::Result<()> {
        Ok(message.check()?)
    }
}

async fn create_message(
    bot: &Client,
    channel: Id<ChannelMarker>,
    message: &DiscordMessage,
    embeds: &[TwilightEmbed],
) -> laravel::Result<()> {
    let mut request = bot.create_message(channel).embeds(embeds).tts(message.tts);
    if let Some(content) = &message.content {
        request = request.content(content);
    }

    request.await.map_err(failed)?;

    Ok(())
}

async fn open_direct_message(bot: &Client, user: Id<UserMarker>) -> Result<Id<ChannelMarker>, DiscordError> {
    let reply = bot.create_private_channel(user).await.map_err(failed)?;
    let channel = laravel::task::timeout(REPLY_BODY_DEADLINE, reply.model())
        .await
        .map_err(|timed_out| DiscordError::Request(timed_out.into()))?
        .map_err(|unreadable| DiscordError::Request(Box::new(unreadable)))?;

    Ok(channel.id)
}

async fn execute_webhook(
    client: &DiscordClient,
    url: &WebhookUrl,
    message: &DiscordMessage,
    embeds: &[TwilightEmbed],
) -> laravel::Result<()> {
    let (id, token) = url
        .parts()
        .and_then(|(id, token)| Some((Id::new_checked(id)?, token)))
        .ok_or(DiscordError::InvalidWebhookUrl)?;
    let mut request = client.http.execute_webhook(id, token).embeds(embeds).tts(message.tts);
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

fn failed(error: twilight_http::Error) -> DiscordError {
    let (status, code) = match error.kind() {
        ErrorType::Response { status, error, .. } if is_refusal(status.get()) => (
            status.get(),
            match error {
                ApiError::General(general) => Some(general.code),
                _ => None,
            },
        ),
        ErrorType::Unauthorized => (401, None),
        _ => return DiscordError::Request(Box::new(error)),
    };

    DiscordError::Rejected {
        status,
        code,
        source: Box::new(error),
    }
}

/// A `4xx` that sending again can't change: not a timeout, a conflict, or a rate limit.
fn is_refusal(status: u16) -> bool {
    (400..500).contains(&status) && !matches!(status, 408 | 409 | 429)
}

impl Embed {
    fn into_twilight(self) -> TwilightEmbed {
        TwilightEmbed {
            author: self.author.map(|name| EmbedAuthor {
                icon_url: None,
                name,
                proxy_icon_url: None,
                url: None,
            }),
            color: self.color,
            description: self.description,
            fields: self
                .fields
                .into_iter()
                .map(|field| EmbedField {
                    inline: field.inline,
                    name: field.name,
                    value: field.value,
                })
                .collect(),
            flags: None,
            footer: self.footer.map(|text| EmbedFooter {
                icon_url: None,
                proxy_icon_url: None,
                text,
            }),
            image: self.image_url.map(|url| EmbedImage {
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
            thumbnail: self.thumbnail_url.map(|url| EmbedThumbnail {
                height: None,
                proxy_url: None,
                url,
                width: None,
            }),
            timestamp: None,
            title: self.title,
            url: self.url,
            video: None,
        }
    }
}
