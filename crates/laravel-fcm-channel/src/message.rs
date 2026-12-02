//! The message, shaped as FCM's HTTP v1 `Message` resource so it serializes straight into the
//! request.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// An FCM message: a notification to display, data for the app, and options per platform.
///
/// ```
/// use laravel_fcm_channel::{AndroidConfig, ApnsConfig, FcmMessage, WebpushConfig};
/// use serde_json::json;
///
/// let message = FcmMessage::notification("Deploy finished", "forge-1 is live.")
///     .image("https://example.com/deploy.png")
///     .data("deploy_id", "42")
///     .android(AndroidConfig::new().high_priority().ttl(3600).collapse_key("deploys"))
///     .apns(ApnsConfig::new().header("apns-priority", "10").payload(json!({ "aps": { "sound": "default" } })))
///     .webpush(WebpushConfig::new().link("https://example.com/deploys/42"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FcmMessage {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notification: Option<Notification>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub data: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub android: Option<AndroidConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apns: Option<ApnsConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webpush: Option<WebpushConfig>,
}

/// The notification every platform displays.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notification {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
}

/// Android options.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AndroidConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collapse_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<AndroidPriority>,
    /// How long FCM keeps the message for an offline device, as in `3600s`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ttl: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notification: Option<AndroidNotification>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum AndroidPriority {
    Normal,
    High,
}

/// How Android displays the notification.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AndroidNotification {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// The icon's color, as in `#2ECC71`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub click_action: Option<String>,
}

/// Apple Push Notification service options: APNs headers and the raw APNs payload.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ApnsConfig {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload: Option<Value>,
}

/// Web push options for browsers that receive FCM messages.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WebpushConfig {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notification: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fcm_options: Option<WebpushOptions>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebpushOptions {
    pub link: String,
}

impl FcmMessage {
    /// A data-only message, which the app handles itself without displaying anything.
    pub fn new() -> Self {
        Self::default()
    }

    /// A message with a notification to display.
    pub fn notification(title: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            notification: Some(Notification {
                title: Some(title.into()),
                body: Some(body.into()),
                image: None,
            }),
            ..Self::default()
        }
    }

    /// The image the notification displays.
    #[must_use]
    pub fn image(mut self, url: impl Into<String>) -> Self {
        self.notification.get_or_insert_default().image = Some(url.into());
        self
    }

    /// Add a key and value to the data the app receives.
    #[must_use]
    pub fn data(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.data.insert(key.into(), value.into());
        self
    }

    #[must_use]
    pub fn android(mut self, android: AndroidConfig) -> Self {
        self.android = Some(android);
        self
    }

    #[must_use]
    pub fn apns(mut self, apns: ApnsConfig) -> Self {
        self.apns = Some(apns);
        self
    }

    #[must_use]
    pub fn webpush(mut self, webpush: WebpushConfig) -> Self {
        self.webpush = Some(webpush);
        self
    }
}

impl AndroidConfig {
    pub fn new() -> Self {
        Self::default()
    }

    /// Deliver at once, waking a sleeping device.
    #[must_use]
    pub fn high_priority(mut self) -> Self {
        self.priority = Some(AndroidPriority::High);
        self
    }

    /// Keep the message this many seconds for an offline device.
    #[must_use]
    pub fn ttl(mut self, seconds: u64) -> Self {
        self.ttl = Some(format!("{seconds}s"));
        self
    }

    /// Replace an undelivered message with the same key instead of delivering both.
    #[must_use]
    pub fn collapse_key(mut self, key: impl Into<String>) -> Self {
        self.collapse_key = Some(key.into());
        self
    }

    /// The Android notification channel the notification posts to.
    #[must_use]
    pub fn channel_id(mut self, channel_id: impl Into<String>) -> Self {
        self.notification_mut().channel_id = Some(channel_id.into());
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.notification_mut().icon = Some(icon.into());
        self
    }

    /// The icon's color, as in `#2ECC71`.
    #[must_use]
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.notification_mut().color = Some(color.into());
        self
    }

    #[must_use]
    pub fn sound(mut self, sound: impl Into<String>) -> Self {
        self.notification_mut().sound = Some(sound.into());
        self
    }

    /// Replace the displayed notification with the same tag instead of showing both.
    #[must_use]
    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.notification_mut().tag = Some(tag.into());
        self
    }

    /// The intent filter action that opens when the user taps the notification.
    #[must_use]
    pub fn click_action(mut self, action: impl Into<String>) -> Self {
        self.notification_mut().click_action = Some(action.into());
        self
    }

    fn notification_mut(&mut self) -> &mut AndroidNotification {
        self.notification.get_or_insert_default()
    }
}

impl ApnsConfig {
    pub fn new() -> Self {
        Self::default()
    }

    /// An APNs request header, as in `apns-priority`.
    #[must_use]
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.insert(name.into(), value.into());
        self
    }

    /// The APNs payload, as in `{"aps": {"badge": 1}}`.
    #[must_use]
    pub fn payload(mut self, payload: Value) -> Self {
        self.payload = Some(payload);
        self
    }
}

impl WebpushConfig {
    pub fn new() -> Self {
        Self::default()
    }

    /// A Web Push protocol header, as in `TTL` or `Urgency`.
    #[must_use]
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.insert(name.into(), value.into());
        self
    }

    /// The browser notification's options, as the Notification API takes them.
    #[must_use]
    pub fn notification(mut self, notification: Value) -> Self {
        self.notification = Some(notification);
        self
    }

    /// The HTTPS page that opens when the user clicks the notification.
    #[must_use]
    pub fn link(mut self, url: impl Into<String>) -> Self {
        self.fcm_options = Some(WebpushOptions { link: url.into() });
        self
    }
}
