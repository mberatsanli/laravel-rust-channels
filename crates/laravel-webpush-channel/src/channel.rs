use laravel::http::client;
use laravel::notification;
use web_push::{ContentEncoding, WebPushMessageBuilder, request_builder};

use crate::provider::signer;
use crate::{Subscription, WebPushConfig, WebPushError, WebPushMessage};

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

/// Headers the HTTP client sets itself from the body.
const BODY_HEADERS: [&str; 2] = ["content-length", "content-type"];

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
    headers: Vec<(String, String)>,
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
        let subscription = subscription.to_web_push();
        let mut signature = signer(private_key)?.add_sub_info(&subscription);
        signature.add_claim("sub", subject);
        let payload = message.payload_bytes().map_err(encryption)?;

        let mut builder = WebPushMessageBuilder::new(&subscription);
        builder.set_vapid_signature(signature.build().map_err(encryption)?);
        builder.set_payload(ContentEncoding::Aes128Gcm, &payload);
        builder.set_ttl(message.ttl.unwrap_or(config.ttl));
        if let Some(urgency) = message.urgency {
            builder.set_urgency(urgency.to_web_push());
        }
        if let Some(topic) = &message.topic {
            builder.set_topic(topic.clone());
        }
        let (parts, body) =
            request_builder::build_request::<Vec<u8>>(builder.build().map_err(encryption)?).into_parts();

        Ok(Self {
            endpoint: parts.uri.to_string(),
            headers: parts
                .headers
                .iter()
                .filter(|(name, _)| !BODY_HEADERS.contains(&name.as_str()))
                .filter_map(|(name, value)| Some((name.as_str().to_owned(), value.to_str().ok()?.to_owned())))
                .collect(),
            body,
        })
    }
}

fn encryption(error: impl core::error::Error + Send + Sync + 'static) -> WebPushError {
    WebPushError::Encryption(Box::new(error))
}
