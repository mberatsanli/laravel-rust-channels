use std::sync::Arc;

use gcp_auth::{CustomServiceAccount, TokenProvider};

use crate::FcmConfig;

const SCOPE: &str = "https://www.googleapis.com/auth/firebase.messaging";

/// The service account that signs FCM requests. gcp_auth caches its access tokens until they
/// expire, so one instance serves the whole application.
pub(crate) struct FcmAuth {
    provider: Arc<dyn TokenProvider>,
    project_id: String,
}

impl FcmAuth {
    pub(crate) async fn new(config: &FcmConfig) -> laravel::Result<Self> {
        let provider: Arc<dyn TokenProvider> = match &config.credentials {
            Some(path) => Arc::new(CustomServiceAccount::from_file(path).map_err(|error| {
                laravel::Error::new(500, error).context(format!("couldn't read the FCM credentials in `{path}`"))
            })?),
            None => gcp_auth::provider().await.map_err(|error| {
                laravel::Error::new(500, error)
                    .context("`FCM_CREDENTIALS` isn't set and no Google application default credentials were found")
            })?,
        };
        let project_id = match &config.project_id {
            Some(project_id) => project_id.clone(),
            None => provider
                .project_id()
                .await
                .map_err(|error| {
                    laravel::Error::new(500, error)
                        .context("`FCM_PROJECT_ID` isn't set and the credentials don't name a project")
                })?
                .to_string(),
        };

        Ok(Self { provider, project_id })
    }

    pub(crate) fn project_id(&self) -> &str {
        &self.project_id
    }

    pub(crate) async fn access_token(&self) -> laravel::Result<String> {
        let token = self
            .provider
            .token(&[SCOPE])
            .await
            .map_err(|error| laravel::Error::new(500, error).context("couldn't get an FCM access token"))?;

        Ok(token.as_str().to_owned())
    }
}
