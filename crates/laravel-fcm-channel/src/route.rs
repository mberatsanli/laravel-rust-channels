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
pub enum Route {
    Token(String),
    Topic(String),
    Condition(String),
}

impl Route {
    pub fn token(token: impl Into<String>) -> Self {
        Self::Token(token.into())
    }

    pub fn topic(topic: impl Into<String>) -> Self {
        Self::Topic(topic.into())
    }

    pub fn condition(condition: impl Into<String>) -> Self {
        Self::Condition(condition.into())
    }
}
