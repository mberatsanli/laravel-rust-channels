//! Telegram's documented Bot API limits, checked before a message is sent so a message Telegram
//! would refuse fails in the code that sends it, and in tests.

use teloxide_core::types::{InlineKeyboardButton, InlineKeyboardMarkup};

use crate::message::{Button, ButtonAction, TelegramMessage};

const TEXT_LIMIT: usize = 4096;
const CALLBACK_DATA_LIMIT: usize = 64;

impl TelegramMessage {
    pub(crate) fn check(&self) -> laravel::Result<()> {
        let mut problems = Vec::new();
        let length = self.text.chars().count();
        if self.text.trim().is_empty() {
            problems.push("the text is empty".to_owned());
        } else if length > TEXT_LIMIT {
            problems.push(format!(
                "the text has {length} characters; Telegram allows {TEXT_LIMIT}"
            ));
        }
        if let Err(problem) = self.keyboard_markup() {
            problems.push(problem);
        }

        match problems.as_slice() {
            [] => Ok(()),
            problems => Err(laravel::Error::msg(format!(
                "the Telegram message can't be sent: {}",
                problems.join("; ")
            ))),
        }
    }

    /// The inline keyboard as the Bot API takes it, or what's wrong with the first bad button.
    pub(crate) fn keyboard_markup(&self) -> Result<Option<InlineKeyboardMarkup>, String> {
        let rows = self.keyboard.iter().filter(|row| !row.is_empty());
        let mut keyboard = Vec::new();
        for (row_index, row) in rows.enumerate() {
            let buttons = row
                .iter()
                .enumerate()
                .map(|(index, button)| {
                    button
                        .to_teloxide()
                        .map_err(|problem| format!("button {} in row {}: {problem}", index + 1, row_index + 1))
                })
                .collect::<Result<Vec<_>, _>>()?;
            keyboard.push(buttons);
        }

        Ok((!keyboard.is_empty()).then(|| InlineKeyboardMarkup::new(keyboard)))
    }
}

impl Button {
    fn to_teloxide(&self) -> Result<InlineKeyboardButton, String> {
        if self.text.trim().is_empty() {
            return Err("the label is empty".to_owned());
        }

        match &self.action {
            ButtonAction::Url(url) => url
                .parse()
                .map(|url| InlineKeyboardButton::url(&self.text, url))
                .map_err(|error| format!("`{url}` isn't a valid URL: {error}")),
            ButtonAction::Callback(data) if data.is_empty() || data.len() > CALLBACK_DATA_LIMIT => Err(format!(
                "the callback data has {} bytes; Telegram allows 1 to {CALLBACK_DATA_LIMIT}",
                data.len()
            )),
            ButtonAction::Callback(data) => Ok(InlineKeyboardButton::callback(&self.text, data)),
        }
    }
}
