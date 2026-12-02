use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// A browser notification and how push services deliver it.
///
/// The browser receives the [payload](Self::payload) as JSON: the Notification API's options
/// (`title`, `body`, `icon`, `badge`, `image`, `tag`, `requireInteraction`, `silent`,
/// `renotify`, `actions`) and a `data` object for the service worker.
///
/// ```
/// use laravel_webpush_channel::{Action, Urgency, WebPushMessage};
/// use serde_json::json;
///
/// let message = WebPushMessage::new("Deploy finished")
///     .body("forge-1 is live.")
///     .icon("/icons/deploy.png")
///     .tag("deploy-42")
///     .url("/deploys/42")
///     .action(Action::new("logs", "View logs"))
///     .urgency(Urgency::High)
///     .ttl(3600);
///
/// assert_eq!(message.payload()["data"], json!({ "url": "/deploys/42" }));
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct WebPushMessage {
    /// The notification's title.
    pub title: String,
    /// The text under the title.
    pub body: Option<String>,
    /// The URL of the notification's icon.
    pub icon: Option<String>,
    /// The URL of the small monochrome badge, such as on Android's status bar.
    pub badge: Option<String>,
    /// The URL of a large image.
    pub image: Option<String>,
    /// A tag that makes the notification replace an earlier one with the same tag.
    pub tag: Option<String>,
    /// Keep the notification on screen until the user dismisses it.
    pub require_interaction: bool,
    /// Show the notification without a sound or vibration.
    pub silent: bool,
    /// Alert the user again when the notification replaces one with the same tag.
    pub renotify: bool,
    /// The buttons on the notification.
    pub actions: Vec<Action>,
    /// Data for the service worker, such as the URL to open on click.
    pub data: Map<String, Value>,
    /// How many seconds a push service keeps the message for an offline browser, instead of
    /// `WEBPUSH_TTL`.
    pub ttl: Option<u32>,
    /// How urgent the message is, which lets a browser on battery save power.
    pub urgency: Option<Urgency>,
    /// A topic that makes the message replace an undelivered one with the same topic.
    pub topic: Option<String>,
}

/// A button on a notification. The service worker's `notificationclick` event receives its
/// `action`.
///
/// ```
/// use laravel_webpush_channel::Action;
///
/// let action = Action::new("archive", "Archive").icon("/icons/archive.png");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Action {
    /// The identifier the service worker receives.
    pub action: String,
    /// The button's label.
    pub title: String,
    /// The URL of the button's icon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

/// How urgent a message is, as the Web Push `Urgency` header says.
///
/// ```
/// use laravel_webpush_channel::{Urgency, WebPushMessage};
///
/// let message = WebPushMessage::new("Backup finished").urgency(Urgency::Low);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Urgency {
    /// Deliver only on power and Wi-Fi, such as advertisements.
    VeryLow,
    /// Deliver on power or Wi-Fi, such as topic updates.
    Low,
    /// Deliver unless the battery is low, such as chat messages.
    Normal,
    /// Deliver at once, even on low battery, such as incoming calls.
    High,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Payload<'a> {
    title: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    body: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    icon: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    badge: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    image: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tag: Option<&'a str>,
    #[serde(skip_serializing_if = "is_false")]
    require_interaction: bool,
    #[serde(skip_serializing_if = "is_false")]
    silent: bool,
    #[serde(skip_serializing_if = "is_false")]
    renotify: bool,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    actions: &'a [Action],
    #[serde(skip_serializing_if = "Map::is_empty")]
    data: &'a Map<String, Value>,
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde passes the field by reference")]
fn is_false(value: &bool) -> bool {
    !value
}

impl WebPushMessage {
    /// A notification with this title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            body: None,
            icon: None,
            badge: None,
            image: None,
            tag: None,
            require_interaction: false,
            silent: false,
            renotify: false,
            actions: Vec::new(),
            data: Map::new(),
            ttl: None,
            urgency: None,
            topic: None,
        }
    }

    /// The text under the title.
    #[must_use]
    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = Some(body.into());
        self
    }

    /// The URL of the notification's icon.
    #[must_use]
    pub fn icon(mut self, url: impl Into<String>) -> Self {
        self.icon = Some(url.into());
        self
    }

    /// The URL of the small monochrome badge.
    #[must_use]
    pub fn badge(mut self, url: impl Into<String>) -> Self {
        self.badge = Some(url.into());
        self
    }

    /// The URL of a large image.
    #[must_use]
    pub fn image(mut self, url: impl Into<String>) -> Self {
        self.image = Some(url.into());
        self
    }

    /// Replace an earlier notification with the same tag.
    #[must_use]
    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.tag = Some(tag.into());
        self
    }

    /// Keep the notification on screen until the user dismisses it.
    #[must_use]
    pub fn require_interaction(mut self) -> Self {
        self.require_interaction = true;
        self
    }

    /// Show the notification without a sound or vibration.
    #[must_use]
    pub fn silent(mut self) -> Self {
        self.silent = true;
        self
    }

    /// Alert the user again when the notification replaces one with the same [tag](Self::tag).
    #[must_use]
    pub fn renotify(mut self) -> Self {
        self.renotify = true;
        self
    }

    /// Add a button.
    #[must_use]
    pub fn action(mut self, action: Action) -> Self {
        self.actions.push(action);
        self
    }

    /// The page to open on click, as `data.url` for the service worker.
    #[must_use]
    pub fn url(self, url: impl Into<String>) -> Self {
        self.data("url", url.into())
    }

    /// Add a value to the `data` object the service worker receives.
    #[must_use]
    pub fn data(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.data.insert(key.into(), value.into());
        self
    }

    /// Keep the message this many seconds for an offline browser.
    #[must_use]
    pub fn ttl(mut self, seconds: u32) -> Self {
        self.ttl = Some(seconds);
        self
    }

    /// How urgent the message is.
    #[must_use]
    pub fn urgency(mut self, urgency: Urgency) -> Self {
        self.urgency = Some(urgency);
        self
    }

    /// Replace an undelivered message with the same topic: at most 32 URL-safe base64
    /// characters.
    #[must_use]
    pub fn topic(mut self, topic: impl Into<String>) -> Self {
        self.topic = Some(topic.into());
        self
    }

    /// The JSON the browser's service worker receives.
    pub fn payload(&self) -> Value {
        serde_json::to_value(self.payload_fields()).unwrap_or_default()
    }

    pub(crate) fn payload_bytes(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(&self.payload_fields())
    }

    fn payload_fields(&self) -> Payload<'_> {
        Payload {
            title: &self.title,
            body: self.body.as_deref(),
            icon: self.icon.as_deref(),
            badge: self.badge.as_deref(),
            image: self.image.as_deref(),
            tag: self.tag.as_deref(),
            require_interaction: self.require_interaction,
            silent: self.silent,
            renotify: self.renotify,
            actions: &self.actions,
            data: &self.data,
        }
    }
}

impl From<String> for WebPushMessage {
    fn from(title: String) -> Self {
        Self::new(title)
    }
}

impl From<&str> for WebPushMessage {
    fn from(title: &str) -> Self {
        Self::new(title)
    }
}

impl Action {
    /// A button that reports `action` to the service worker.
    pub fn new(action: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            action: action.into(),
            title: title.into(),
            icon: None,
        }
    }

    /// The URL of the button's icon.
    #[must_use]
    pub fn icon(mut self, url: impl Into<String>) -> Self {
        self.icon = Some(url.into());
        self
    }
}

impl Urgency {
    pub(crate) fn to_web_push(self) -> web_push::Urgency {
        match self {
            Self::VeryLow => web_push::Urgency::VeryLow,
            Self::Low => web_push::Urgency::Low,
            Self::Normal => web_push::Urgency::Normal,
            Self::High => web_push::Urgency::High,
        }
    }
}
