use serde::{Deserialize, Serialize};

/// A Telegram message: text, an optional parse mode, and inline keyboard buttons.
///
/// ```
/// use laravel_telegram_channel::{Button, TelegramMessage};
///
/// let message = TelegramMessage::new("*Deploy finished*")
///     .markdown_v2()
///     .buttons([Button::url("Open", "https://example.com/deploys/42")])
///     .buttons([Button::callback("Roll back", "rollback:42")])
///     .silent();
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
#[must_use = "a message does nothing until a notification method returns it"]
pub struct TelegramMessage {
    /// The text, at most 4,096 characters.
    pub text: String,
    /// How Telegram formats the text, or plain text when `None`.
    pub parse_mode: Option<ParseMode>,
    /// The inline keyboard's rows of buttons.
    pub keyboard: Vec<Vec<Button>>,
    /// Deliver without a notification sound.
    pub silent: bool,
    /// Keep the message from being forwarded or saved.
    pub protected: bool,
    /// Show a preview of the first link in the text.
    pub link_preview: bool,
}

/// How Telegram formats a message's text.
///
/// ```
/// use laravel_telegram_channel::{ParseMode, TelegramMessage};
///
/// assert_eq!(TelegramMessage::new("<b>Hi</b>").html().parse_mode, Some(ParseMode::Html));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum ParseMode {
    /// Telegram's HTML subset, as in `<b>bold</b>`.
    Html,
    /// Telegram's `MarkdownV2`, as in `*bold*`.
    MarkdownV2,
}

/// An inline keyboard button under a message.
///
/// ```
/// use laravel_telegram_channel::Button;
///
/// let open = Button::url("Open", "https://example.com/deploys/42");
/// let roll_back = Button::callback("Roll back", "rollback:42");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
#[must_use = "a message does nothing until a notification method returns it"]
pub struct Button {
    /// The button's label.
    pub text: String,
    /// What pressing the button does.
    pub action: ButtonAction,
}

/// What pressing a [`Button`] does.
///
/// ```
/// use laravel_telegram_channel::{Button, ButtonAction};
///
/// let button = Button::callback("Ack", "ack:7");
///
/// assert_eq!(button.action, ButtonAction::Callback("ack:7".into()));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
#[non_exhaustive]
pub enum ButtonAction {
    /// Opens the URL.
    Url(String),
    /// Sends the data, at most 64 bytes, back to the bot as a callback query.
    Callback(String),
}

impl TelegramMessage {
    /// A plain-text message.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            parse_mode: None,
            keyboard: Vec::new(),
            silent: false,
            protected: false,
            link_preview: true,
        }
    }

    /// Format the text as Telegram's HTML subset.
    pub fn html(mut self) -> Self {
        self.parse_mode = Some(ParseMode::Html);
        self
    }

    /// Format the text as Telegram's `MarkdownV2`.
    pub fn markdown_v2(mut self) -> Self {
        self.parse_mode = Some(ParseMode::MarkdownV2);
        self
    }

    /// Add a row of inline keyboard buttons.
    pub fn buttons(mut self, row: impl IntoIterator<Item = Button>) -> Self {
        self.keyboard.push(row.into_iter().collect());
        self
    }

    /// Deliver without a notification sound.
    pub fn silent(mut self) -> Self {
        self.silent = true;
        self
    }

    /// Keep the message from being forwarded or saved.
    pub fn protected(mut self) -> Self {
        self.protected = true;
        self
    }

    /// Don't show a preview of the first link in the text.
    pub fn without_link_preview(mut self) -> Self {
        self.link_preview = false;
        self
    }
}

impl From<String> for TelegramMessage {
    /// A plain-text message.
    fn from(text: String) -> Self {
        Self::new(text)
    }
}

impl From<&str> for TelegramMessage {
    /// A plain-text message.
    fn from(text: &str) -> Self {
        Self::new(text)
    }
}

impl Button {
    /// A button that opens the URL.
    pub fn url(text: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            action: ButtonAction::Url(url.into()),
        }
    }

    /// A button that sends `data` back to the bot as a callback query.
    pub fn callback(text: impl Into<String>, data: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            action: ButtonAction::Callback(data.into()),
        }
    }
}
