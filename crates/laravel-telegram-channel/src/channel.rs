use laravel::notification;
use teloxide_core::payloads::SendMessageSetters as _;
use teloxide_core::prelude::Requester as _;
use teloxide_core::types::{LinkPreviewOptions, ParseMode as TeloxideParseMode};

use crate::message::ParseMode;
use crate::provider::Bots;
use crate::{Route, TelegramMessage};

/// The Telegram notification channel.
///
/// A notification adds it with a `#[via(Telegram)]` method that returns a [`TelegramMessage`],
/// and its notifiables implement `Receives<Telegram>` to return a [`Route`].
#[derive(Clone, Copy)]
pub struct Telegram;

#[notification::channel(name = "laravel-telegram-channel.send.v1")]
impl Telegram {
    async fn send(route: Route, message: TelegramMessage) -> laravel::Result<()> {
        let bot = laravel::resolve::<Bots>().await?.bot(route.bot_token())?;
        let mut request = bot.send_message(route.recipient(), message.text.clone());
        if message.silent {
            request = request.disable_notification(true);
        }
        if message.protected {
            request = request.protect_content(true);
        }
        if let Some(mode) = message.parse_mode {
            request = request.parse_mode(match mode {
                ParseMode::Html => TeloxideParseMode::Html,
                ParseMode::MarkdownV2 => TeloxideParseMode::MarkdownV2,
            });
        }
        if let Some(keyboard) = message.keyboard_markup().map_err(laravel::Error::msg)? {
            request = request.reply_markup(keyboard);
        }
        if !message.link_preview {
            request = request.link_preview_options(LinkPreviewOptions {
                is_disabled: true,
                url: None,
                prefer_small_media: false,
                prefer_large_media: false,
                show_above_text: false,
            });
        }

        // teloxide redacts the bot token from the URL in its errors, so they're safe to report.
        request
            .await
            .map_err(|error| laravel::Error::new(500, error).context("couldn't send the Telegram message"))?;

        Ok(())
    }

    fn check(message: &TelegramMessage) -> laravel::Result<()> {
        message.check()
    }
}
