use laravel::config::Section;

/// The FCM channel's settings, read from the environment.
///
/// | Field | Variable | Default |
/// | --- | --- | --- |
/// | `project_id` | `FCM_PROJECT_ID` | The credentials' project |
/// | `credentials` | `FCM_CREDENTIALS` | Google's application default credentials |
/// | `api_url` | `FCM_API_URL` | `https://fcm.googleapis.com` |
///
/// ```
/// use laravel::config::Env;
/// use laravel_fcm_channel::FcmConfig;
///
/// let config = FcmConfig::from_env(&Env::from_iter([("FCM_CREDENTIALS", "storage/firebase.json")]));
///
/// assert_eq!(config.credentials.as_deref(), Some("storage/firebase.json"));
/// ```
#[derive(Debug, Clone, Section)]
#[non_exhaustive]
pub struct FcmConfig {
    /// The Firebase project to send through. Without it, the project comes from the credentials.
    #[env("FCM_PROJECT_ID")]
    pub project_id: Option<String>,

    /// The path to a service account's JSON key file. Without it, Google's application default
    /// credentials apply, such as `GOOGLE_APPLICATION_CREDENTIALS` or the metadata server on
    /// Google Cloud.
    #[env("FCM_CREDENTIALS")]
    pub credentials: Option<String>,

    /// The FCM API's base URL.
    #[env("FCM_API_URL", default = "https://fcm.googleapis.com")]
    pub api_url: String,
}
