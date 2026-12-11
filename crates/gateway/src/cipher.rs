//! Encryption of the ClickUp credentials kept in the store.

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};

use crate::config::EncryptionKey;

const NONCE_LENGTH: usize = 12;

/// Encrypts and decrypts ClickUp credentials with ChaCha20-Poly1305 and the key of the
/// configuration. A sealed credential is a random nonce followed by the ciphertext.
pub(crate) struct CredentialCipher(ChaCha20Poly1305);

/// A credential could not be sealed or opened, for example because the key changed.
#[derive(Debug, thiserror::Error)]
#[error("could not encrypt or decrypt a credential")]
pub(crate) struct CipherError;

impl CredentialCipher {
    pub(crate) fn new(key: &EncryptionKey) -> Self {
        Self(ChaCha20Poly1305::new(&Key::from(key.0)))
    }

    /// Encrypts `credential` under a fresh random nonce.
    pub(crate) fn seal(&self, credential: &str) -> Result<Vec<u8>, CipherError> {
        let nonce = rand::random::<[u8; NONCE_LENGTH]>();
        let ciphertext = self
            .0
            .encrypt(&Nonce::from(nonce), credential.as_bytes())
            .map_err(|_| CipherError)?;
        Ok([nonce.as_slice(), &ciphertext].concat())
    }

    /// Decrypts a credential sealed by [`Self::seal`] with the same key.
    pub(crate) fn open(&self, sealed: &[u8]) -> Result<String, CipherError> {
        let (nonce, ciphertext) = sealed.split_at_checked(NONCE_LENGTH).ok_or(CipherError)?;
        let nonce = Nonce::try_from(nonce).map_err(|_| CipherError)?;
        let credential = self
            .0
            .decrypt(&nonce, ciphertext)
            .map_err(|_| CipherError)?;
        String::from_utf8(credential).map_err(|_| CipherError)
    }
}
