//! VAPID (RFC 8292): the signed token that tells a push service which server sends a message.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::time::{SignedDuration, Timestamp};
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use serde_json::json;

use crate::{VapidPrivateKey, WebPushError};

/// The length of a P-256 private key.
const KEY_LENGTH: usize = 32;
/// How long a token stays valid. RFC 8292 allows at most 24 hours.
const TOKEN_LIFETIME: SignedDuration = SignedDuration::from_hours(12);
const TOKEN_HEADER: &str = r#"{"typ":"JWT","alg":"ES256"}"#;

pub(crate) fn signing_key(private_key: &VapidPrivateKey) -> Result<SigningKey, WebPushError> {
    // `base64`'s error names the offending byte of the key, so only the kind of problem is kept.
    let decoded = URL_SAFE_NO_PAD
        .decode(private_key.expose())
        .map_err(|_secret| invalid(KeyFormat::NotBase64))?;
    if decoded.len() != KEY_LENGTH {
        return Err(invalid(KeyFormat::WrongLength(decoded.len())));
    }

    SigningKey::from_slice(&decoded).map_err(|_opaque| invalid(KeyFormat::OutOfRange))
}

/// The public key, as URL-safe base64, that browsers subscribe with.
pub(crate) fn public_key(signing_key: &SigningKey) -> String {
    URL_SAFE_NO_PAD.encode(signing_key.verifying_key().to_sec1_point(false))
}

/// The `Authorization` header that identifies the server to the push service at `audience`.
pub(crate) fn authorization(
    signing_key: &SigningKey,
    audience: &str,
    subject: &str,
    now: Timestamp,
) -> Result<String, WebPushError> {
    let claims = json!({
        "aud": audience,
        "exp": now.as_second() + TOKEN_LIFETIME.as_secs(),
        "sub": subject,
    });
    let unsigned = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(TOKEN_HEADER),
        URL_SAFE_NO_PAD.encode(claims.to_string())
    );
    let signature: Signature = signing_key
        .try_sign(unsigned.as_bytes())
        .map_err(WebPushError::encryption)?;

    Ok(format!(
        "vapid t={unsigned}.{}, k={}",
        URL_SAFE_NO_PAD.encode(signature.to_bytes()),
        public_key(signing_key)
    ))
}

fn invalid(format: KeyFormat) -> WebPushError {
    WebPushError::InvalidPrivateKey(Box::new(format))
}

#[derive(Debug, thiserror::Error)]
enum KeyFormat {
    #[error("it isn't URL-safe base64 without padding")]
    NotBase64,
    #[error("it decodes to {0} bytes instead of {KEY_LENGTH}")]
    WrongLength(usize),
    #[error("it's zero or not below the order of the P-256 curve")]
    OutOfRange,
}
