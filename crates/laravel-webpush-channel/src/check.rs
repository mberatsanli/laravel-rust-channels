//! The limits push services and browsers document, checked before a message is sent so a message
//! they would refuse fails in the code that sends it, and in tests.

use crate::{WebPushError, WebPushMessage};

/// The largest plaintext `web-push` encrypts, which every major push service accepts.
const PAYLOAD_LIMIT: usize = 3052;
const TOPIC_LIMIT: usize = 32;

impl WebPushMessage {
    pub(crate) fn check(&self) -> Result<(), WebPushError> {
        let mut problems = Vec::new();
        if self.title.trim().is_empty() {
            problems.push("the title is empty".to_owned());
        }
        if self.renotify && self.tag.is_none() {
            problems.push("it renotifies without a tag; browsers refuse `renotify` without one".to_owned());
        }
        for (index, action) in self.actions.iter().enumerate() {
            if action.action.is_empty() || action.title.is_empty() {
                problems.push(format!("action {} needs an action and a title", index + 1));
            }
        }
        if let Some(topic) = &self.topic
            && (topic.len() > TOPIC_LIMIT || !topic.bytes().all(is_url_safe_base64))
        {
            problems.push(format!(
                "the topic `{topic}` isn't at most {TOPIC_LIMIT} URL-safe base64 characters"
            ));
        }
        let size = self.payload_bytes().map_or(0, |payload| payload.len());
        if size > PAYLOAD_LIMIT {
            problems.push(format!(
                "the payload has {size} bytes; push services allow {PAYLOAD_LIMIT}"
            ));
        }

        if problems.is_empty() {
            Ok(())
        } else {
            Err(WebPushError::InvalidMessage { problems })
        }
    }
}

fn is_url_safe_base64(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_'
}
