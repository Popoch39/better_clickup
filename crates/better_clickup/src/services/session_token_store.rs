//! Where the Session Token is kept between launches: the system keyring, so that a launch
//! restores the Session instead of signing in again. Nothing else of the Session is kept on disk.

use std::panic::resume_unwind;
use std::sync::Arc;

use keyring::Entry;

/// The service the Session Token is filed under in the system keyring.
const KEYRING_SERVICE: &str = "better_clickup";

/// A place that keeps one Session Token across launches. Its operations block, so they run off
/// the UI thread.
pub trait SessionTokenStore: Send + Sync {
    /// The Session Token kept, if any.
    fn load(&self) -> keyring::Result<Option<String>>;
    /// Keeps `session_token`, replacing the one kept before.
    fn save(&self, session_token: &str) -> keyring::Result<()>;
    /// Forgets the Session Token kept, if any.
    fn delete(&self) -> keyring::Result<()>;
}

/// The system keyring: the Secret Service on Linux, the Keychain on macOS, the Credential
/// Manager on Windows.
pub struct SystemKeyring {
    /// The Gateway the Session Token belongs to, which names its entry: a Session Token is never
    /// sent to another Gateway than the one that issued it.
    gateway_url: String,
}

impl SystemKeyring {
    pub fn new(gateway_url: String) -> Self {
        Self { gateway_url }
    }

    fn entry(&self) -> keyring::Result<Entry> {
        Entry::new(KEYRING_SERVICE, &self.gateway_url)
    }
}

impl SessionTokenStore for SystemKeyring {
    fn load(&self) -> keyring::Result<Option<String>> {
        match self.entry()?.get_password() {
            Ok(session_token) => Ok(Some(session_token)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn save(&self, session_token: &str) -> keyring::Result<()> {
        self.entry()?.set_password(session_token)
    }

    fn delete(&self) -> keyring::Result<()> {
        match self.entry()?.delete_credential() {
            Err(keyring::Error::NoEntry) => Ok(()),
            result => result,
        }
    }
}

/// The Session Token `store` keeps. A store that cannot be read keeps none: the user signs in
/// again. Runs on the tokio runtime.
pub async fn load_session_token(store: Arc<dyn SessionTokenStore>) -> Option<String> {
    off_the_runtime(move || {
        store.load().unwrap_or_else(|error| {
            eprintln!("Could not read the Session Token from the system keyring: {error}");
            None
        })
    })
    .await
}

/// Keeps `session_token` in `store`. A store that cannot be written does not prevent signing in:
/// the Session then lasts for this launch only. Runs on the tokio runtime.
pub async fn keep_session_token(store: Arc<dyn SessionTokenStore>, session_token: String) {
    off_the_runtime(move || {
        if let Err(error) = store.save(&session_token) {
            eprintln!("Could not keep the Session Token in the system keyring: {error}");
        }
    })
    .await;
}

/// Forgets the Session Token `store` keeps. Runs on the tokio runtime.
pub async fn remove_session_token(store: Arc<dyn SessionTokenStore>) {
    off_the_runtime(move || forget_session_token(store.as_ref())).await;
}

/// Forgets the Session Token `store` keeps. Blocks, so it runs off the UI thread.
pub fn forget_session_token(store: &dyn SessionTokenStore) {
    if let Err(error) = store.delete() {
        eprintln!("Could not remove the Session Token from the system keyring: {error}");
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

/// A keyring in memory, for the tests: it holds one Session Token, or refuses every operation
/// like a system keyring that is unavailable.
#[cfg(test)]
pub struct MemoryStore {
    session_token: std::sync::Mutex<Option<String>>,
    available: bool,
}

#[cfg(test)]
impl MemoryStore {
    /// An available keyring that keeps `session_token`, if any.
    pub fn holding(session_token: Option<&str>) -> Arc<Self> {
        Arc::new(Self {
            session_token: std::sync::Mutex::new(session_token.map(str::to_owned)),
            available: true,
        })
    }

    /// A keyring that cannot be reached.
    pub fn unavailable() -> Arc<Self> {
        Arc::new(Self {
            session_token: std::sync::Mutex::new(None),
            available: false,
        })
    }

    /// The Session Token kept.
    pub fn session_token(&self) -> Option<String> {
        self.lock().clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<String>> {
        self.session_token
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
impl SessionTokenStore for MemoryStore {
    fn load(&self) -> keyring::Result<Option<String>> {
        self.check_available()?;
        Ok(self.session_token())
    }

    fn save(&self, session_token: &str) -> keyring::Result<()> {
        self.check_available()?;
        *self.lock() = Some(session_token.to_owned());
        Ok(())
    }

    fn delete(&self) -> keyring::Result<()> {
        self.check_available()?;
        *self.lock() = None;
        Ok(())
    }
}
