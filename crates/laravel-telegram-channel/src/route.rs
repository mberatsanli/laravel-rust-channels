use std::fmt;

use serde::{Deserialize, Serialize};
use teloxide_core::types::{ChatId, Recipient};

use crate::BotToken;

/// The chat a notifiable receives Telegram messages in.
///
/// ```
/// use laravel_telegram_channel::Route;
///
/// let user = Route::chat(123_456_789);
/// let channel = Route::username("@acme_status");
/// let other_bot = Route::chat(-1_001_234_567_890).token("123:their-bot-token");
/// ```
///
/// Debug output never includes the token.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Route {
    chat: Chat,
    token: Option<BotToken>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
enum Chat {
    Id(i64),
    Username(String),
}

impl Route {
    /// A chat by its numeric ID: a user, a group, or a channel such as `-1001234567890`.
    pub fn chat(id: i64) -> Self {
        Self {
            chat: Chat::Id(id),
            token: None,
        }
    }

    /// A public channel or supergroup by its username, as in `@acme_status`.
    pub fn username(username: impl Into<String>) -> Self {
        Self {
            chat: Chat::Username(username.into()),
            token: None,
        }
    }

    /// Send with this bot token instead of `TELEGRAM_BOT_TOKEN`.
    #[must_use]
    pub fn token(mut self, token: impl Into<String>) -> Self {
        self.token = Some(BotToken::new(token));
        self
    }

    pub(crate) fn recipient(&self) -> Recipient {
        match &self.chat {
            Chat::Id(id) => Recipient::Id(ChatId(*id)),
            Chat::Username(username) => Recipient::ChannelUsername(username.clone()),
        }
    }

    pub(crate) fn bot_token(&self) -> Option<&BotToken> {
        self.token.as_ref()
    }
}

impl From<i64> for Route {
    /// A chat by its numeric ID.
    fn from(id: i64) -> Self {
        Self::chat(id)
    }
}

impl fmt::Debug for Route {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut route = f.debug_struct("Route");
        match &self.chat {
            Chat::Id(id) => route.field("chat", id),
            Chat::Username(username) => route.field("chat", username),
        };
        route
            .field("token", &self.token.as_ref().map(|_| "[redacted]"))
            .finish()
    }
}
