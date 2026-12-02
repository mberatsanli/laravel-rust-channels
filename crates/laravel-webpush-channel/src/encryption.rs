//! Message encryption for Web Push: RFC 8291's keys in one record of RFC 8188's `aes128gcm`.

use aes_gcm::Aes128Gcm;
use aes_gcm::aead::{AeadInOut, KeyInit};
use hkdf::Hkdf;
use p256::elliptic_curve::Generate;
use p256::elliptic_curve::sec1::ToSec1Point;
use p256::{PublicKey, SecretKey};
use sha2::Sha256;

use crate::WebPushError;

/// The body size every push service must accept (RFC 8030, section 7.2).
const BODY_LIMIT: usize = 4096;
const RECORD_SIZE: u32 = 4096;
const SALT_LENGTH: usize = 16;
/// RFC 8291 puts the sender's public key, an uncompressed P-256 point, in the `keyid`.
const KEY_ID_LENGTH: u8 = 65;
/// The salt, the record size, the key id's length, and the key id.
const HEADER_LENGTH: usize = SALT_LENGTH + size_of::<u32>() + 1 + KEY_ID_LENGTH as usize;
const DELIMITER: u8 = 0x02;
const TAG_LENGTH: usize = 16;

/// The largest payload whose body fits in [`BODY_LIMIT`]: a body is the header, the plaintext,
/// the delimiter and the tag (RFC 8291, section 4).
pub(crate) const PAYLOAD_LIMIT: usize = BODY_LIMIT - HEADER_LENGTH - 1 - TAG_LENGTH;

/// A subscription's keys: the browser's public key and the secret it shares with the server.
pub(crate) struct Receiver {
    pub(crate) public_key: PublicKey,
    pub(crate) auth: [u8; 16],
}

/// Encrypt a push message for the receiver, with a fresh key and salt.
pub(crate) fn encrypt(plaintext: &[u8], receiver: &Receiver) -> Result<Vec<u8>, WebPushError> {
    let sender = SecretKey::try_generate().map_err(WebPushError::encryption)?;
    let salt = <[u8; SALT_LENGTH]>::try_generate().map_err(WebPushError::encryption)?;

    encrypt_with(plaintext, receiver, &sender, &salt)
}

fn encrypt_with(
    plaintext: &[u8],
    receiver: &Receiver,
    sender: &SecretKey,
    salt: &[u8; SALT_LENGTH],
) -> Result<Vec<u8>, WebPushError> {
    let receiver_key = receiver.public_key.as_affine().to_sec1_point(false);
    let sender_key = sender.public_key().as_affine().to_sec1_point(false);

    let mut ikm = [0; 32];
    sender
        .diffie_hellman(&receiver.public_key)
        .extract::<Sha256>(Some(&receiver.auth))
        .expand_multi_info(
            &[b"WebPush: info\0", receiver_key.as_bytes(), sender_key.as_bytes()],
            &mut ikm,
        )
        .map_err(WebPushError::encryption)?;
    let content = Hkdf::<Sha256>::new(Some(salt), &ikm);
    let mut key = [0; 16];
    content
        .expand(b"Content-Encoding: aes128gcm\0", &mut key)
        .map_err(WebPushError::encryption)?;
    let mut nonce = [0; 12];
    content
        .expand(b"Content-Encoding: nonce\0", &mut nonce)
        .map_err(WebPushError::encryption)?;

    let mut record = [plaintext, &[DELIMITER]].concat();
    Aes128Gcm::new(&key.into())
        .encrypt_in_place(&nonce.into(), b"", &mut record)
        .map_err(WebPushError::encryption)?;

    Ok([
        salt.as_slice(),
        &RECORD_SIZE.to_be_bytes(),
        &[KEY_ID_LENGTH],
        sender_key.as_bytes(),
        &record,
    ]
    .concat())
}

#[cfg(test)]
mod tests {
    use base64::Engine as _;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;

    use super::*;

    fn decode(base64: &str) -> Vec<u8> {
        URL_SAFE_NO_PAD.decode(base64).unwrap()
    }

    #[test]
    fn encrypts_the_rfc_8291_example_byte_for_byte() {
        let receiver = Receiver {
            public_key: PublicKey::from_sec1_bytes(&decode(
                "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4",
            ))
            .unwrap(),
            auth: decode("BTBZMqHH6r4Tts7J_aSIgg").try_into().unwrap(),
        };
        let sender = SecretKey::from_slice(&decode("yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw")).unwrap();
        let salt = decode("DGv6ra1nlYgDCS1FRnbzlw").try_into().unwrap();

        let body = encrypt_with(
            &decode("V2hlbiBJIGdyb3cgdXAsIEkgd2FudCB0byBiZSBhIHdhdGVybWVsb24"),
            &receiver,
            &sender,
            &salt,
        )
        .unwrap();

        assert_eq!(
            URL_SAFE_NO_PAD.encode(body),
            "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27ml\
             mlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPT\
             pK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN"
        );
    }
}
