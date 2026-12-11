//! The Gateway's own rate limit per Session, counted in fixed windows as ClickUp counts its own.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::config::RateLimit;

/// Counts the requests of each Session in the current window of the rate limit.
pub(crate) struct SessionRateLimiter {
    limit: RateLimit,
    /// The window of each Session that made a request lately, by the hash of its Session Token.
    windows: Mutex<HashMap<String, Window>>,
}

/// The requests a Session made since the start of its window.
struct Window {
    started: Instant,
    requests: u32,
}

/// A Session reached the rate limit: its window ends in `resets_in`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct LimitReached {
    pub(crate) resets_in: Duration,
}

impl SessionRateLimiter {
    pub(crate) fn new(limit: RateLimit) -> Self {
        Self {
            limit,
            windows: Mutex::new(HashMap::new()),
        }
    }

    /// Counts a request of the Session whose Session Token has the hash `token_hash`, unless it
    /// already made as many as the limit allows in its window.
    pub(crate) fn count(&self, token_hash: &str) -> Result<(), LimitReached> {
        let now = Instant::now();
        // A panic while the lock is held cannot leave a count half updated.
        let mut windows = self.windows.lock().unwrap_or_else(PoisonError::into_inner);
        if !windows.contains_key(token_hash) {
            // Sessions come and go: forget the windows that ended, so the map holds only the
            // Sessions that made a request lately.
            windows.retain(|_, window| !self.has_ended(window, now));
        }
        let window = windows.entry(token_hash.to_owned()).or_insert(Window {
            started: now,
            requests: 0,
        });
        if self.has_ended(window, now) {
            *window = Window {
                started: now,
                requests: 0,
            };
        }
        if window.requests >= self.limit.requests {
            let resets_in = self.limit.window - now.duration_since(window.started);
            return Err(LimitReached { resets_in });
        }
        window.requests += 1;
        Ok(())
    }

    fn has_ended(&self, window: &Window, now: Instant) -> bool {
        now.duration_since(window.started) >= self.limit.window
    }
}
