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
#[non_exhaustive]
#[must_use = "a message does nothing until a notification method returns it"]
pub struct FcmMessage {
    /// The notification every platform displays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notification: Option<Notification>,
    /// Keys and values the app receives.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub data: BTreeMap<String, String>,
    /// Android options.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub android: Option<AndroidConfig>,
    /// Apple Push Notification service options.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apns: Option<ApnsConfig>,
    /// Web push options.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webpush: Option<WebpushConfig>,
}

/// The notification every platform displays.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Notification {
    /// The notification's title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The text under the title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    /// The URL of an image to display.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
}

/// Android options.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
#[must_use = "a message does nothing until a notification method returns it"]
pub struct AndroidConfig {
    /// Replace an undelivered message with the same key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collapse_key: Option<String>,
    /// How soon to deliver the message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<AndroidPriority>,
    /// How long FCM keeps the message for an offline device, as in `3600s`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ttl: Option<String>,
    /// How Android displays the notification.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notification: Option<AndroidNotification>,
}

/// How soon Android delivers a message.
///
/// ```
/// use laravel_fcm_channel::{AndroidConfig, AndroidPriority};
///
/// assert_eq!(AndroidConfig::new().high_priority().priority, Some(AndroidPriority::High));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
#[non_exhaustive]
pub enum AndroidPriority {
    /// Deliver when the device is awake, saving battery.
    Normal,
    /// Deliver at once, waking a sleeping device.
    High,
}

/// How Android displays the notification.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct AndroidNotification {
    /// The Android notification channel the notification posts to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
    /// The notification's icon, a drawable resource.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// The icon's color, as in `#2ECC71`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// The sound to play, a raw resource or `default`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<String>,
    /// Replace the displayed notification with the same tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// The intent filter action that opens when the user taps the notification.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub click_action: Option<String>,
}

/// Apple Push Notification service options: APNs headers and the raw APNs payload.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
#[must_use = "a message does nothing until a notification method returns it"]
pub struct ApnsConfig {
    /// APNs request headers, as in `apns-priority`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, String>,
    /// The APNs payload, as in `{"aps": {"badge": 1}}`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload: Option<Value>,
}

/// Web push options for browsers that receive FCM messages.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
#[must_use = "a message does nothing until a notification method returns it"]
pub struct WebpushConfig {
    /// Web Push protocol headers, as in `TTL` or `Urgency`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, String>,
    /// The browser notification's options, as the Notification API takes them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notification: Option<Value>,
    /// Where a click on the notification leads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fcm_options: Option<WebpushOptions>,
}

/// Web push options that FCM itself reads.
///
/// ```
/// use laravel_fcm_channel::WebpushConfig;
///
/// let webpush = WebpushConfig::new().link("https://example.com/invoices/42");
///
/// assert_eq!(webpush.fcm_options.map(|options| options.link).as_deref(), Some("https://example.com/invoices/42"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct WebpushOptions {
    /// The HTTPS page that opens when the user clicks the notification.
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
    pub fn image(mut self, url: impl Into<String>) -> Self {
        self.notification.get_or_insert_default().image = Some(url.into());
        self
    }

    /// Add a key and value to the data the app receives.
    pub fn data(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.data.insert(key.into(), value.into());
        self
    }

    /// Android options.
    pub fn android(mut self, android: AndroidConfig) -> Self {
        self.android = Some(android);
        self
    }

    /// Apple Push Notification service options.
    pub fn apns(mut self, apns: ApnsConfig) -> Self {
        self.apns = Some(apns);
        self
    }

    /// Web push options.
    pub fn webpush(mut self, webpush: WebpushConfig) -> Self {
        self.webpush = Some(webpush);
        self
    }
}

impl AndroidConfig {
    /// No Android options yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Deliver at once, waking a sleeping device.
    pub fn high_priority(mut self) -> Self {
        self.priority = Some(AndroidPriority::High);
        self
    }

    /// Keep the message this many seconds for an offline device.
    pub fn ttl(mut self, seconds: u64) -> Self {
        self.ttl = Some(format!("{seconds}s"));
        self
    }

    /// Replace an undelivered message with the same key instead of delivering both.
    pub fn collapse_key(mut self, key: impl Into<String>) -> Self {
        self.collapse_key = Some(key.into());
        self
    }

    /// The Android notification channel the notification posts to.
    pub fn channel_id(mut self, channel_id: impl Into<String>) -> Self {
        self.notification_mut().channel_id = Some(channel_id.into());
        self
    }

    /// The notification's icon, a drawable resource.
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.notification_mut().icon = Some(icon.into());
        self
    }

    /// The icon's color, as in `#2ECC71`.
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.notification_mut().color = Some(color.into());
        self
    }

    /// The sound to play, a raw resource or `default`.
    pub fn sound(mut self, sound: impl Into<String>) -> Self {
        self.notification_mut().sound = Some(sound.into());
        self
    }

    /// Replace the displayed notification with the same tag instead of showing both.
    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.notification_mut().tag = Some(tag.into());
        self
    }

    /// The intent filter action that opens when the user taps the notification.
    pub fn click_action(mut self, action: impl Into<String>) -> Self {
        self.notification_mut().click_action = Some(action.into());
        self
    }

    fn notification_mut(&mut self) -> &mut AndroidNotification {
        self.notification.get_or_insert_default()
    }
}

impl ApnsConfig {
    /// No APNs options yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// An APNs request header, as in `apns-priority`.
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.insert(name.into(), value.into());
        self
    }

    /// The APNs payload, as in `{"aps": {"badge": 1}}`.
    pub fn payload(mut self, payload: Value) -> Self {
        self.payload = Some(payload);
        self
    }
}

impl WebpushConfig {
    /// No web push options yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// A Web Push protocol header, as in `TTL` or `Urgency`.
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.insert(name.into(), value.into());
        self
    }

    /// The browser notification's options, as the Notification API takes them.
    pub fn notification(mut self, notification: Value) -> Self {
        self.notification = Some(notification);
        self
    }

    /// The HTTPS page that opens when the user clicks the notification.
    pub fn link(mut self, url: impl Into<String>) -> Self {
        self.fcm_options = Some(WebpushOptions { link: url.into() });
        self
    }
}
