use serde::{Deserialize, Serialize};

/// What receives an FCM message: one device's registration token, a topic, or a condition over
/// topics.
///
/// ```
/// use laravel_fcm_channel::Route;
///
/// let device = Route::token("fGw0qy4TGgk:APA91bG...");
/// let topic = Route::topic("invoices");
/// let condition = Route::condition("'invoices' in topics && 'eu' in topics");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Route {
    /// One app instance's registration token.
    Token(String),
    /// Every app instance subscribed to the topic.
    Topic(String),
    /// The app instances whose topics match the condition, as in `'a' in topics && 'b' in topics`.
    Condition(String),
}

impl Route {
    /// One app instance's registration token.
    pub fn token(token: impl Into<String>) -> Self {
        Self::Token(token.into())
    }

    /// Every app instance subscribed to the topic.
    pub fn topic(topic: impl Into<String>) -> Self {
        Self::Topic(topic.into())
    }

    /// The app instances whose topics match the condition.
    pub fn condition(condition: impl Into<String>) -> Self {
        Self::Condition(condition.into())
    }
}
