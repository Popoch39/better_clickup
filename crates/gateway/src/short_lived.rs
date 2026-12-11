//! Secrets that live a short while in memory and serve once, such as the states and the
//! one-time codes of OAuth sign-ins.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The most entries kept at once, so that requests nobody finishes cannot fill the memory.
const MAX_ENTRIES: usize = 10_000;

/// Values kept by a secret key, each taken at most once and only within `lifetime` of being
/// kept.
pub(crate) struct ShortLived<V> {
    lifetime: Duration,
    entries: Mutex<HashMap<String, Entry<V>>>,
}

struct Entry<V> {
    kept_at: Instant,
    value: V,
}

/// There are as many entries as [`ShortLived`] keeps at once.
#[derive(Debug)]
pub(crate) struct Full;

impl<V> ShortLived<V> {
    pub(crate) fn new(lifetime: Duration) -> Self {
        Self {
            lifetime,
            entries: Mutex::new(HashMap::new()),
        }
    }

    /// Keeps `value` under `key` from now, dropping the entries whose lifetime has passed.
    pub(crate) fn keep(&self, key: String, value: V) -> Result<(), Full> {
        let now = Instant::now();
        // A panic while the lock is held cannot leave an entry half written.
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        entries.retain(|_, entry| self.is_live(entry, now));
        if entries.len() >= MAX_ENTRIES {
            return Err(Full);
        }
        entries.insert(
            key,
            Entry {
                kept_at: now,
                value,
            },
        );
        Ok(())
    }

    /// Takes the value kept under `key`, if its lifetime has not passed. Either way the key
    /// serves no more.
    pub(crate) fn take(&self, key: &str) -> Option<V> {
        let entry = self
            .entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(key)?;
        self.is_live(&entry, Instant::now()).then_some(entry.value)
    }

    fn is_live(&self, entry: &Entry<V>, now: Instant) -> bool {
        now.duration_since(entry.kept_at) < self.lifetime
    }
}
