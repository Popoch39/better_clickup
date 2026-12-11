//! Where the ClickUp credential of the Session is kept between launches: the system keyring, so
//! that a launch restores the Session instead of signing in again. Nothing else of the Session is
//! kept on disk.
//!
//! The credential is kept as the `Authorization` value ClickUp takes it as: raw for a Personal API
//! Token, `Bearer` for an Access Token.

use std::panic::resume_unwind;
use std::sync::Arc;

use keyring::Entry;

/// The service the credential is filed under in the system keyring.
const KEYRING_SERVICE: &str = "better_clickup";
/// The name of the keyring entry of the credential.
const KEYRING_ENTRY: &str = "clickup_credential";

/// A place that keeps one credential across launches. Its operations block, so they run off the
/// UI thread.
pub trait CredentialStore: Send + Sync {
    /// The credential kept, if any.
    fn load(&self) -> keyring::Result<Option<String>>;
    /// Keeps `credential`, replacing the one kept before.
    fn save(&self, credential: &str) -> keyring::Result<()>;
    /// Forgets the credential kept, if any.
    fn delete(&self) -> keyring::Result<()>;
}

/// The system keyring: the Secret Service on Linux, the Keychain on macOS, the Credential
/// Manager on Windows.
pub struct SystemKeyring;

impl SystemKeyring {
    fn entry() -> keyring::Result<Entry> {
        Entry::new(KEYRING_SERVICE, KEYRING_ENTRY)
    }
}

impl CredentialStore for SystemKeyring {
    fn load(&self) -> keyring::Result<Option<String>> {
        match Self::entry()?.get_password() {
            Ok(credential) => Ok(Some(credential)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn save(&self, credential: &str) -> keyring::Result<()> {
        Self::entry()?.set_password(credential)
    }

    fn delete(&self) -> keyring::Result<()> {
        match Self::entry()?.delete_credential() {
            Err(keyring::Error::NoEntry) => Ok(()),
            result => result,
        }
    }
}

/// The credential `store` keeps. A store that cannot be read keeps none: the user signs in
/// again. Runs on the tokio runtime.
pub async fn load_credential(store: Arc<dyn CredentialStore>) -> Option<String> {
    off_the_runtime(move || {
        store.load().unwrap_or_else(|error| {
            eprintln!("Could not read the credential from the system keyring: {error}");
            None
        })
    })
    .await
}

/// Keeps `credential` in `store`. A store that cannot be written does not prevent signing in:
/// the Session then lasts for this launch only. Runs on the tokio runtime.
pub async fn keep_credential(store: Arc<dyn CredentialStore>, credential: String) {
    off_the_runtime(move || {
        if let Err(error) = store.save(&credential) {
            eprintln!("Could not keep the credential in the system keyring: {error}");
        }
    })
    .await;
}

/// Forgets the credential `store` keeps. Runs on the tokio runtime.
pub async fn remove_credential(store: Arc<dyn CredentialStore>) {
    off_the_runtime(move || forget_credential(store.as_ref())).await;
}

/// Forgets the credential `store` keeps. Blocks, so it runs off the UI thread.
pub fn forget_credential(store: &dyn CredentialStore) {
    if let Err(error) = store.delete() {
        eprintln!("Could not remove the credential from the system keyring: {error}");
    }
}

/// Runs the blocking `operation` on tokio's blocking pool, so that a slow keyring, such as one
/// waiting for the user to unlock it, holds none of the few workers network work runs on.
async fn off_the_runtime<T: Send + 'static>(operation: impl FnOnce() -> T + Send + 'static) -> T {
    match tokio::task::spawn_blocking(operation).await {
        Ok(output) => output,
        // A panic in the keyring is a bug: it surfaces here.
        Err(error) => resume_unwind(error.into_panic()),
    }
}

/// A keyring in memory, for the tests: it holds one credential, or refuses every operation like a
/// system keyring that is unavailable.
#[cfg(test)]
pub struct MemoryStore {
    credential: std::sync::Mutex<Option<String>>,
    available: bool,
}

#[cfg(test)]
impl MemoryStore {
    /// An available keyring that keeps `credential`, if any.
    pub fn holding(credential: Option<&str>) -> Arc<Self> {
        Arc::new(Self {
            credential: std::sync::Mutex::new(credential.map(str::to_owned)),
            available: true,
        })
    }

    /// A keyring that cannot be reached.
    pub fn unavailable() -> Arc<Self> {
        Arc::new(Self {
            credential: std::sync::Mutex::new(None),
            available: false,
        })
    }

    /// The credential kept.
    pub fn credential(&self) -> Option<String> {
        self.lock().clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<String>> {
        self.credential
            .lock()
            .expect("no test panics holding the lock")
    }

    fn check_available(&self) -> keyring::Result<()> {
        if self.available {
            Ok(())
        } else {
            Err(keyring::Error::NoDefaultStore)
        }
    }
}

#[cfg(test)]
impl CredentialStore for MemoryStore {
    fn load(&self) -> keyring::Result<Option<String>> {
        self.check_available()?;
        Ok(self.credential())
    }

    fn save(&self, credential: &str) -> keyring::Result<()> {
        self.check_available()?;
        *self.lock() = Some(credential.to_owned());
        Ok(())
    }

    fn delete(&self) -> keyring::Result<()> {
        self.check_available()?;
        *self.lock() = None;
        Ok(())
    }
}
