use std::sync::Arc;
use std::time::Duration;

use gcp_auth::{CustomServiceAccount, TokenProvider};

use crate::{FcmConfig, FcmError};

const SCOPE: &str = "https://www.googleapis.com/auth/firebase.messaging";

/// `gcp_auth` sets no timeout of its own on the token request.
const TOKEN_DEADLINE: Duration = Duration::from_secs(30);

/// The service account that signs FCM requests. `gcp_auth` caches its access tokens until they
/// expire, so one instance serves the whole application.
pub(crate) struct FcmAuth {
    provider: Arc<dyn TokenProvider>,
    project_id: String,
}

impl FcmAuth {
    pub(crate) async fn new(config: &FcmConfig) -> Result<Self, FcmError> {
        let provider: Arc<dyn TokenProvider> = match &config.credentials {
            Some(path) => {
                let path = path.clone();
                let account = laravel::task::spawn_blocking(move || CustomServiceAccount::from_file(path))
                    .await
                    .map_err(|error| FcmError::Credentials(Box::new(error)))?
                    .map_err(|error| FcmError::Credentials(Box::new(error)))?;
                Arc::new(account)
            }
            None => gcp_auth::provider()
                .await
                .map_err(|error| FcmError::Credentials(Box::new(error)))?,
        };
        let project_id = match &config.project_id {
            Some(project_id) => project_id.clone(),
            None => provider
                .project_id()
                .await
                .map_err(|error| FcmError::MissingProject(Box::new(error)))?
                .to_string(),
        };

        Ok(Self { provider, project_id })
    }

    pub(crate) fn project_id(&self) -> &str {
        &self.project_id
    }

    pub(crate) async fn access_token(&self) -> Result<String, FcmError> {
        let token = laravel::task::timeout(TOKEN_DEADLINE, self.provider.token(&[SCOPE]))
            .await
            .map_err(|_elapsed| FcmError::TokenTimedOut)?
            .map_err(|error| FcmError::Token(Box::new(error)))?;

        Ok(token.as_str().to_owned())
    }
}
