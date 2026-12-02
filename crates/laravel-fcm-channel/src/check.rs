//! FCM's documented message limits, checked before a message is sent so a message FCM would
//! refuse fails in the code that sends it, and in tests.

use crate::FcmMessage;

const PAYLOAD_LIMIT: usize = 4096;
const RESERVED_KEYS: [&str; 3] = ["from", "notification", "message_type"];

impl FcmMessage {
    pub(crate) fn check(&self) -> laravel::Result<()> {
        let mut problems = Vec::new();
        if self.notification.is_none()
            && self.data.is_empty()
            && self.android.is_none()
            && self.apns.is_none()
            && self.webpush.is_none()
        {
            problems.push("it has no notification, data, or platform options".to_owned());
        }
        for key in self.data.keys() {
            if RESERVED_KEYS.contains(&key.as_str()) || key.starts_with("google") || key.starts_with("gcm") {
                problems.push(format!("the data key `{key}` is reserved"));
            }
        }
        if let Some(color) = self
            .android
            .as_ref()
            .and_then(|android| android.notification.as_ref()?.color.as_ref())
            && !is_hex_color(color)
        {
            problems.push(format!("the Android color `{color}` isn't in `#rrggbb` form"));
        }
        if let Some(link) = self.webpush.as_ref().and_then(|webpush| webpush.fcm_options.as_ref())
            && !link.link.starts_with("https://")
        {
            problems.push(format!("the web push link `{}` isn't an HTTPS URL", link.link));
        }
        let size = serde_json::to_vec(self).map_or(0, |payload| payload.len());
        if size > PAYLOAD_LIMIT {
            problems.push(format!("the payload has {size} bytes; FCM allows {PAYLOAD_LIMIT}"));
        }

        match problems.as_slice() {
            [] => Ok(()),
            problems => Err(laravel::Error::msg(format!(
                "the FCM message can't be sent: {}",
                problems.join("; ")
            ))),
        }
    }
}

fn is_hex_color(color: &str) -> bool {
    color
        .strip_prefix('#')
        .is_some_and(|hex| hex.len() == 6 && hex.chars().all(|digit| digit.is_ascii_hexdigit()))
}
