//! Session Tokens: opaque random secrets, of which the store keeps only a hash.

use sha2::{Digest, Sha256};

const SESSION_TOKEN_BYTES: usize = 32;

/// A new Session Token: 256 random bits, written in hexadecimal.
pub(crate) fn generate() -> String {
    hex::encode(rand::random::<[u8; SESSION_TOKEN_BYTES]>())
}

/// The hash of a Session Token the store keeps instead of the token. The token is random and
/// long, so a fast hash without salt cannot be reversed.
pub(crate) fn hash(session_token: &str) -> String {
    hex::encode(Sha256::digest(session_token.as_bytes()))
}
