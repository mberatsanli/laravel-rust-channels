use laravel::ErrorContext as _;
use laravel::http::client;
use laravel::notification;
use serde::Serialize;

use crate::auth::FcmAuth;
use crate::{FcmConfig, FcmMessage, Route};

/// The Firebase Cloud Messaging notification channel.
///
/// A notification adds it with a `#[via(Fcm)]` method that returns an [`FcmMessage`], and its
/// notifiables implement `Receives<Fcm>` to return a [`Route`]:
///
/// ```
/// use laravel::notification::Receives;
/// use laravel_fcm_channel::{Fcm, Route};
///
/// pub struct Device {
///     pub fcm_token: Option<String>,
/// }
///
/// impl Receives<Fcm> for Device {
///     fn route(&self) -> Option<Route> {
///         self.fcm_token.clone().map(Route::token)
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Fcm;

#[derive(Serialize)]
struct SendRequest<'a> {
    message: Envelope<'a>,
}

#[derive(Serialize)]
struct Envelope<'a> {
    #[serde(flatten)]
    route: &'a Route,
    #[serde(flatten)]
    message: &'a FcmMessage,
}

#[notification::channel(name = "laravel-fcm-channel.send.v1")]
impl Fcm {
    async fn send(route: Route, message: FcmMessage) -> laravel::Result<()> {
        let auth = laravel::resolve::<FcmAuth>().await?;
        let token = auth.access_token().await?;
        let api_url = laravel::config()
            .section::<FcmConfig>()
            .api_url
            .trim_end_matches('/')
            .to_owned();

        client::post(format!("{api_url}/v1/projects/{{project}}/messages:send"))
            .url_parameters([("project", auth.project_id())])
            .token(token)
            .json(SendRequest {
                message: Envelope {
                    route: &route,
                    message: &message,
                },
            })
            .ensure_successful()
            .await
            .context("FCM didn't accept the message")?;

        Ok(())
    }

    fn check(message: &FcmMessage) -> laravel::Result<()> {
        Ok(message.check()?)
    }
}
