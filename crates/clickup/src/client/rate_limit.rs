//! The pace every request to ClickUp keeps, so that the requests of one token, whoever sends
//! them, stay within its rate limit: 100 requests a minute on most plans. The background work
//! stops short of that, and the work for what the user sees without waiting on it (the Covers of
//! the cards) stops a little before the ceiling, so that what the user waits on always finds room.
//!
//! The window is sliding: no minute, wherever it starts, holds more requests than the ceiling,
//! so the fixed minutes ClickUp counts in do not either. A rate-limited answer holds every
//! request until the limit resets, for requests sent elsewhere with the same token count too.

use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

/// The span the ceilings count requests in.
const WINDOW: Duration = Duration::from_secs(60);
/// How many requests may be sent within [`WINDOW`], a few short of the 100 ClickUp allows.
const FOREGROUND_CEILING: usize = 90;
/// How many requests may be sent within [`WINDOW`] for what the user sees without waiting on
/// it: the 15 left keep the Comments of a Task opened, or a move, from waiting behind the Covers
/// of a long board.
const SECONDARY_CEILING: usize = 75;
/// How many requests may be sent within [`WINDOW`] when the work is done in the background:
/// the 30 left to the foreground cover a board opened meanwhile.
const BACKGROUND_CEILING: usize = 60;
/// How long the requests wait after a rate-limited answer that does not say when the limit
/// resets: the limit counts the requests of a minute.
const RATE_LIMIT_WAIT: Duration = Duration::from_secs(60);
/// The shortest wait after a rate-limited answer, when the reset it tells is already past: the
/// header counts whole seconds.
const MIN_RATE_LIMIT_WAIT: Duration = Duration::from_secs(1);

/// Whom a request is sent for, which tells how much of the rate limit it may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Priority {
    /// What the user waits on or asked for.
    Foreground,
    /// What the user sees without waiting on it, which leaves room to the foreground.
    Secondary,
    /// Work nobody waits for, which leaves room to the foreground.
    Background,
}

impl Priority {
    fn ceiling(self) -> usize {
        match self {
            Self::Foreground => FOREGROUND_CEILING,
            Self::Secondary => SECONDARY_CEILING,
            Self::Background => BACKGROUND_CEILING,
        }
    }
}

/// The requests sent within the last [`WINDOW`], and what holds them back. No clock of its own:
/// the limiter hands in the time.
#[derive(Debug, Default)]
struct Pace {
    /// When each request of the window was sent, the oldest first.
    sent: VecDeque<Instant>,
    /// Until when a rate-limited answer holds every request.
    paused_until: Option<Instant>,
}

impl Pace {
    /// Notes a request of `priority` as sent at `now` when it may be, or returns how long it
    /// waits before it asks again.
    fn try_send(&mut self, priority: Priority, now: Instant) -> Result<(), Duration> {
        if let Some(wait) = self
            .paused_until
            .map(|until| until.saturating_duration_since(now))
            .filter(|wait| !wait.is_zero())
        {
            return Err(wait);
        }
        while self
            .sent
            .front()
            .is_some_and(|sent| now.saturating_duration_since(*sent) >= WINDOW)
        {
            self.sent.pop_front();
        }
        let ceiling = priority.ceiling();
        match self.sent.len().checked_sub(ceiling) {
            // Once the requests over the ceiling, and the oldest one under it, have left the
            // window, there is room.
            Some(over) => Err((self.sent[over] + WINDOW).saturating_duration_since(now)),
            None => {
                self.sent.push_back(now);
                Ok(())
            }
        }
    }

    /// Holds every request for `wait` from `now`; a longer hold already set stays.
    fn pause(&mut self, wait: Duration, now: Instant) {
        let until = now + wait;
        self.paused_until = Some(self.paused_until.map_or(until, |paused| paused.max(until)));
    }
}

/// How long to hold the requests from `now` after a rate-limited answer that says the limit
/// resets at `reset_at`, if it says.
fn rate_limit_wait(reset_at: Option<SystemTime>, now: SystemTime) -> Duration {
    reset_at.map_or(RATE_LIMIT_WAIT, |reset_at| {
        reset_at
            .duration_since(now)
            .unwrap_or_default()
            .max(MIN_RATE_LIMIT_WAIT)
    })
}

/// The pace shared by every request of one token.
#[derive(Debug, Default)]
pub(crate) struct RateLimiter {
    pace: Mutex<Pace>,
}

impl RateLimiter {
    /// Waits until a request of `priority` may be sent, and notes it as sent.
    pub(crate) async fn acquire(&self, priority: Priority) {
        loop {
            // The lock is let go before the wait.
            let attempt = self.pace().try_send(priority, Instant::now());
            match attempt {
                Ok(()) => return,
                Err(wait) => tokio::time::sleep(wait).await,
            }
        }
    }

    /// Holds every request after ClickUp answered one with its rate limit, until `reset_at`
    /// when it said when the limit resets.
    pub(crate) fn rate_limited(&self, reset_at: Option<SystemTime>) {
        let wait = rate_limit_wait(reset_at, SystemTime::now());
        self.pace().pause(wait, Instant::now());
    }

    fn pace(&self) -> std::sync::MutexGuard<'_, Pace> {
        // The pace stays consistent whatever panicked while holding it: each change is one step.
        self.pace.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Times counted in seconds from the start of a test.
    struct Clock(Instant);

    impl Clock {
        fn new() -> Self {
            Self(Instant::now())
        }

        fn at(&self, seconds: u64) -> Instant {
            self.0 + Duration::from_secs(seconds)
        }
    }

    fn secs(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    /// A pace that sent `times` requests at `seconds`.
    fn sent(pace: &mut Pace, clock: &Clock, times: usize, seconds: u64) {
        for _ in 0..times {
            pace.try_send(Priority::Foreground, clock.at(seconds))
                .expect("the request has room");
        }
    }

    #[test]
    fn the_foreground_sends_up_to_its_ceiling_within_a_minute() {
        let clock = Clock::new();
        let mut pace = Pace::default();
        sent(&mut pace, &clock, FOREGROUND_CEILING - 1, 0);

        assert_eq!(pace.try_send(Priority::Foreground, clock.at(1)), Ok(()));
        assert_eq!(
            pace.try_send(Priority::Foreground, clock.at(2)),
            Err(secs(58))
        );
    }

    #[test]
    fn the_background_stops_at_its_lower_ceiling() {
        let clock = Clock::new();
        let mut pace = Pace::default();
        sent(&mut pace, &clock, BACKGROUND_CEILING, 0);

        assert_eq!(
            pace.try_send(Priority::Background, clock.at(10)),
            Err(secs(50))
        );
        assert_eq!(pace.try_send(Priority::Foreground, clock.at(10)), Ok(()));
    }

    #[test]
    fn secondary_work_stops_at_its_ceiling_and_leaves_room_to_the_foreground() {
        let clock = Clock::new();
        let mut pace = Pace::default();
        sent(&mut pace, &clock, SECONDARY_CEILING, 0);

        assert_eq!(
            pace.try_send(Priority::Secondary, clock.at(10)),
            Err(secs(50))
        );
        assert_eq!(pace.try_send(Priority::Foreground, clock.at(10)), Ok(()));
    }

    #[test]
    fn a_request_waits_until_enough_requests_leave_the_window() {
        let clock = Clock::new();
        let mut pace = Pace::default();
        sent(&mut pace, &clock, 10, 0);
        sent(&mut pace, &clock, BACKGROUND_CEILING, 20);

        // The 10 sent at 0 leave at 60, those sent at 20 at 80.
        assert_eq!(
            pace.try_send(Priority::Background, clock.at(30)),
            Err(secs(50))
        );
    }

    #[test]
    fn there_is_room_again_once_the_minute_is_over() {
        let clock = Clock::new();
        let mut pace = Pace::default();
        sent(&mut pace, &clock, FOREGROUND_CEILING, 0);

        assert_eq!(pace.try_send(Priority::Background, clock.at(60)), Ok(()));
    }

    #[test]
    fn a_rate_limit_holds_every_request_until_it_resets() {
        let clock = Clock::new();
        let mut pace = Pace::default();

        pace.pause(secs(30), clock.at(5));

        assert_eq!(
            pace.try_send(Priority::Foreground, clock.at(10)),
            Err(secs(25))
        );
        assert_eq!(pace.try_send(Priority::Foreground, clock.at(35)), Ok(()));
    }

    #[test]
    fn a_shorter_rate_limit_does_not_shorten_a_longer_one() {
        let clock = Clock::new();
        let mut pace = Pace::default();
        pace.pause(secs(40), clock.at(0));

        pace.pause(secs(5), clock.at(1));

        assert_eq!(
            pace.try_send(Priority::Foreground, clock.at(10)),
            Err(secs(30))
        );
    }

    #[test]
    fn a_rate_limit_waits_for_the_reset_it_tells() {
        let now = SystemTime::UNIX_EPOCH + secs(1_000);

        assert_eq!(rate_limit_wait(Some(now + secs(20)), now), secs(20));
    }

    #[test]
    fn a_rate_limit_that_does_not_say_when_it_resets_waits_a_minute() {
        assert_eq!(
            rate_limit_wait(None, SystemTime::UNIX_EPOCH),
            RATE_LIMIT_WAIT
        );
    }

    #[test]
    fn a_rate_limit_whose_reset_is_past_still_waits_a_moment() {
        let now = SystemTime::UNIX_EPOCH + secs(1_000);

        assert_eq!(
            rate_limit_wait(Some(now - secs(3)), now),
            MIN_RATE_LIMIT_WAIT
        );
    }
}
