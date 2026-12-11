//! The signature ClickUp sends with each webhook delivery.

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

/// Whether `signature`, the hexadecimal `X-Signature` of a delivery, is the HMAC-SHA256 of
/// `body` under the webhook's `secret`. The comparison takes the same time whatever differs.
pub(crate) fn is_valid(body: &[u8], secret: &str, signature: &str) -> bool {
    let Ok(signature) = hex::decode(signature.trim()) else {
        return false;
    };
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret.as_bytes()) else {
        return false;
    };
    mac.update(body);
    mac.verify_slice(&signature).is_ok()
}
