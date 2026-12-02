use laravel::notification;
use teloxide_core::payloads::SendMessageSetters as _;
use teloxide_core::prelude::Requester as _;
use teloxide_core::types::{LinkPreviewOptions, ParseMode as TeloxideParseMode};
use teloxide_core::{ApiError, RequestError};

use crate::message::ParseMode;
use crate::provider::Bots;
use crate::{Route, TelegramError, TelegramMessage};

/// The Telegram notification channel.
///
/// A notification adds it with a `#[via(Telegram)]` method that returns a [`TelegramMessage`],
/// and its notifiables implement `Receives<Telegram>` to return a [`Route`]:
///
/// ```
/// use laravel::notification::Receives;
/// use laravel_telegram_channel::{Route, Telegram};
///
/// pub struct User {
///     pub telegram_chat_id: Option<i64>,
/// }
///
/// impl Receives<Telegram> for User {
///     fn route(&self) -> Option<Route> {
///         self.telegram_chat_id.map(Route::chat)
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Telegram;

#[notification::channel(name = "laravel-telegram-channel.send.v1")]
impl Telegram {
    async fn send(route: Route, message: TelegramMessage) -> laravel::Result<()> {
        let bot = laravel::resolve::<Bots>().await?.bot(route.bot_token())?;
        let keyboard = message
            .keyboard_markup()
            .map_err(|problem| TelegramError::InvalidMessage {
                problems: vec![problem],
            })?;
        let mut request = bot.send_message(route.into_recipient(), message.text);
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
        if let Some(keyboard) = keyboard {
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

        request.await.map_err(failed)?;

        Ok(())
    }

    fn check(message: &TelegramMessage) -> laravel::Result<()> {
        Ok(message.check()?)
    }
}

fn failed(error: RequestError) -> TelegramError {
    match error {
        // teloxide drops Telegram's status code, so a reason it doesn't recognize might be a
        // passing server error...
        RequestError::Api(ApiError::Unknown(_)) => TelegramError::Request(Box::new(error)),
        RequestError::Api(refusal) => TelegramError::Rejected {
            reason: refusal.to_string(),
        },
        RequestError::MigrateToChatId(chat_id) => TelegramError::ChatMigrated { chat_id: chat_id.0 },
        _ => TelegramError::Request(Box::new(error)),
    }
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;

    #[test]
    fn a_reason_teloxide_does_not_recognize_may_be_a_passing_server_error() {
        let error = RequestError::Api(ApiError::Unknown("Internal Server Error".to_owned()));

        assert_matches!(failed(error), TelegramError::Request(_));
    }
}
