use laravel::http::client;
use laravel::notification;

use crate::{Subscription, WebPushConfig, WebPushError, WebPushMessage, encryption, vapid};

/// The Web Push notification channel.
///
/// A notification adds it with a `#[via(WebPush)]` method that returns a [`WebPushMessage`],
/// and its notifiables implement `Receives<WebPush>` to return a [`Subscription`]. A message to a
/// subscription the push service has dropped fails with [`WebPushError::SubscriptionGone`].
///
/// ```
/// use laravel::notification::Receives;
/// use laravel_webpush_channel::{Subscription, WebPush};
///
/// pub struct User {
///     pub push_subscription: Option<Subscription>,
/// }
///
/// impl Receives<WebPush> for User {
///     fn route(&self) -> Option<Subscription> {
///         self.push_subscription.clone()
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy)]
pub struct WebPush;

#[notification::channel(name = "laravel-webpush-channel.send.v1")]
impl WebPush {
    async fn send(subscription: Subscription, message: WebPushMessage) -> laravel::Result<()> {
        let request = PushRequest::new(laravel::config().section::<WebPushConfig>(), &subscription, &message)?;

        // The endpoint is a capability URL, so the error keeps only what the HTTP client's error
        // says about time, never the error itself, which names the URL...
        let response = client::post(request.endpoint)
            .headers(request.headers)
            .body(request.body, "application/octet-stream")
            .send()
            .await
            .map_err(|error| WebPushError::Unreachable {
                timed_out: error.is_timeout(),
            })?;
        if response.successful() {
            return Ok(());
        }

        let status = response.status().as_u16();
        Err(match status {
            404 | 410 => WebPushError::SubscriptionGone { status },
            _ => WebPushError::Rejected {
                status,
                body: response.text().chars().take(200).collect(),
            },
        }
        .into())
    }

    fn check(message: &WebPushMessage) -> laravel::Result<()> {
        Ok(message.check()?)
    }
}

/// The signed, encrypted request for the subscription's push service.
struct PushRequest {
    endpoint: String,
    headers: Vec<(&'static str, String)>,
    body: Vec<u8>,
}

impl PushRequest {
    fn new(
        config: &WebPushConfig,
        subscription: &Subscription,
        message: &WebPushMessage,
    ) -> Result<Self, WebPushError> {
        let private_key = config.private_key.as_ref().ok_or(WebPushError::MissingPrivateKey)?;
        let subject = config.subject.as_deref().ok_or(WebPushError::MissingSubject)?;
        let signing_key = vapid::signing_key(private_key)?;
        let authorization = vapid::authorization(
            &signing_key,
            &subscription.origin()?,
            subject,
            laravel::now().timestamp(),
        )?;
        let payload = message.payload_bytes().map_err(WebPushError::encryption)?;

        let mut headers = vec![
            ("authorization", authorization),
            ("content-encoding", "aes128gcm".to_owned()),
            ("ttl", message.ttl.unwrap_or(config.ttl).to_string()),
        ];
        if let Some(urgency) = message.urgency {
            headers.push(("urgency", urgency.as_str().to_owned()));
        }
        if let Some(topic) = &message.topic {
            headers.push(("topic", topic.clone()));
        }

        Ok(Self {
            endpoint: subscription.endpoint().to_owned(),
            headers,
            body: encryption::encrypt(&payload, &subscription.receiver()?)?,
        })
    }
}
