//! The Refresh of Home (ADR 0010): when it loads its Tasks again, through which share of the
//! pacing of the client, and what a failed load leaves on screen.
//!
//! Home loads in full when it becomes the page shown and when the window regains focus, as what
//! the user looks at, and every 60 seconds while it is shown and the window has focus, as work
//! done in the background. It loads nothing while another page is shown or the window has no
//! focus, and nothing before the reset time of a rate limit.
//!
//! A pure state, fed with the clock, the page shown, the focus and the answers: the Home page
//! runs the loads it asks for and tells it how they went.

use std::time::{Duration, Instant};

use clickup::Error;

use crate::features::board::{Freshness, Now};
use crate::format::relative_time;

/// How long after the last load Home loads again while it is shown and the window has focus.
const CYCLE: Duration = Duration::from_secs(60);
/// How long a rate-limited load waits when ClickUp does not say when the limit resets: the
/// limit counts the requests of a minute.
const RATE_LIMIT_WAIT: Duration = Duration::from_secs(60);
/// How old the last load that succeeded is when "Updated … ago" turns into a warning, once a
/// load failed since: as on the board.
const STALE_AFTER: Duration = Duration::from_secs(30);

/// The share of the pacing of the client a load of Home goes through (ADR 0008).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Lane {
    /// The load every 60 seconds, within the share the walk of the Task index takes too.
    Background,
    /// What the user looks at: Home becoming the page shown, the window regaining focus, Retry.
    Foreground,
}

/// What a failed load leaves on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// What Home shows stays: its Tasks, under an "Updated … ago" that ages, or the shimmer of
    /// its first load until the rate limit resets.
    KeepShown,
    /// Home never loaded: it says why and offers Retry.
    OfferRetry,
}

/// How the last load went, as far as it tells how fresh Home is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Loads {
    /// None failed yet, or the last one succeeded.
    Succeeding,
    /// The last one failed with an answer.
    Failing,
    /// The last one failed as ClickUp could not be reached.
    Unreachable,
}

pub struct HomeRefresh {
    /// Whether Home is the page the main area shows.
    shown: bool,
    /// Whether the window has the focus.
    focused: bool,
    /// The lane of the load in flight.
    loading: Option<Lane>,
    /// The lane of a load the rate limit holds, which goes once it resets.
    held: Option<Lane>,
    /// When Home loads again, once a load answered.
    next_cycle: Option<Instant>,
    /// Until when ClickUp refuses requests, after a rate-limited answer.
    limited_until: Option<Instant>,
    /// When the last load that succeeded answered.
    updated_at: Option<Instant>,
    loads: Loads,
}

impl HomeRefresh {
    /// A Refresh that has loaded nothing, of a Home not shown yet; `focused` tells whether the
    /// window has the focus.
    pub fn new(focused: bool) -> Self {
        Self {
            shown: false,
            focused,
            loading: None,
            held: None,
            next_cycle: None,
            limited_until: None,
            updated_at: None,
            loads: Loads::Succeeding,
        }
    }

    /// Takes in whether Home is the page shown. Becoming it loads at once.
    pub fn show(&mut self, shown: bool, now: Instant) -> Option<Lane> {
        let became = shown && !self.shown;
        self.shown = shown;
        became.then(|| self.load(Lane::Foreground, now)).flatten()
    }

    /// Takes in whether the window has the focus. Regaining it loads at once.
    pub fn focus(&mut self, focused: bool, now: Instant) -> Option<Lane> {
        let regained = focused && !self.focused;
        self.focused = focused;
        regained.then(|| self.load(Lane::Foreground, now)).flatten()
    }

    /// Loads at once, as the user asks: Retry, or a click on "Updated … ago".
    pub fn reload(&mut self, now: Instant) -> Option<Lane> {
        self.load(Lane::Foreground, now)
    }

    /// Forgets every load, as another Workspace is shown, and loads it at once. A rate limit
    /// still holds: it counts the requests of the credential, whatever the Workspace.
    pub fn restart(&mut self, now: Instant) -> Option<Lane> {
        self.loading = None;
        self.held = None;
        self.next_cycle = None;
        self.updated_at = None;
        self.loads = Loads::Succeeding;
        self.load(Lane::Foreground, now)
    }

    /// The load due at `now`, if any: one the rate limit held, or the one every 60 seconds.
    pub fn tick(&mut self, now: Instant) -> Option<Lane> {
        if !self.may_load() || self.is_limited(now) {
            return None;
        }
        if let Some(lane) = self.held.take() {
            return self.load(lane, now);
        }
        let due = self.next_cycle.is_some_and(|due| now >= due);
        due.then(|| self.load(Lane::Background, now)).flatten()
    }

    /// When the next load is due: none while Home is not shown, the window has no focus or a
    /// load is in flight, and never before the rate limit resets.
    pub fn next_due(&self) -> Option<Instant> {
        if !self.may_load() {
            return None;
        }
        let due = match self.held {
            Some(_) => self.limited_until,
            None => self.next_cycle,
        }?;
        Some(self.limited_until.map_or(due, |until| due.max(until)))
    }

    /// Takes in that the load in flight brought the Tasks at `now`.
    pub fn loaded(&mut self, now: Instant) {
        self.loading = None;
        self.next_cycle = Some(now + CYCLE);
        self.updated_at = Some(now);
        self.loads = Loads::Succeeding;
    }

    /// Takes in that the load in flight failed with `error` at `now`, and tells what Home
    /// shows meanwhile. A rate-limited load goes again once the limit resets.
    pub fn failed(&mut self, error: &Error, now: Now) -> Failure {
        let lane = self.loading.take();
        self.next_cycle = Some(now.instant + CYCLE);
        self.loads = match error {
            Error::Transport(_) => Loads::Unreachable,
            _ => Loads::Failing,
        };
        if let Error::RateLimited { reset_at } = error {
            let wait = reset_at.map_or(RATE_LIMIT_WAIT, |reset_at| {
                reset_at.duration_since(now.wall).unwrap_or_default()
            });
            self.limited_until = Some(now.instant + wait);
            self.held = self.held.max(lane);
            return Failure::KeepShown;
        }
        if self.updated_at.is_some() {
            Failure::KeepShown
        } else {
            Failure::OfferRetry
        }
    }

    /// How fresh Home is at `now`, as "Updated … ago" tells it; none before a load succeeded.
    pub fn freshness(&self, now: Instant) -> Option<Freshness> {
        let age = now.saturating_duration_since(self.updated_at?);
        let ago = relative_time(age);
        let stale = self.loads != Loads::Succeeding && age >= STALE_AFTER;
        Some(if stale && self.loads == Loads::Unreachable {
            Freshness::Unreachable { ago }
        } else {
            Freshness::Updated { ago, stale }
        })
    }

    /// Asks for a load through `lane`, while Home is shown, the window has focus and none is
    /// in flight. A rate limit holds it until it resets.
    fn load(&mut self, lane: Lane, now: Instant) -> Option<Lane> {
        if !self.may_load() {
            return None;
        }
        if self.is_limited(now) {
            self.held = self.held.max(Some(lane));
            return None;
        }
        self.loading = Some(lane);
        Some(lane)
    }

    fn may_load(&self) -> bool {
        self.shown && self.focused && self.loading.is_none()
    }

    fn is_limited(&self, now: Instant) -> bool {
        self.limited_until.is_some_and(|until| now < until)
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::*;

    /// Times counted in seconds from the start of a test, on both clocks.
    struct Clock {
        start: Instant,
    }

    impl Clock {
        fn new() -> Self {
            Self {
                start: Instant::now(),
            }
        }

        fn at(&self, seconds: u64) -> Instant {
            self.start + Duration::from_secs(seconds)
        }

        fn now(&self, seconds: u64) -> Now {
            Now {
                instant: self.at(seconds),
                wall: wall(seconds),
            }
        }
    }

    /// The wall clock `seconds` after the start of a test.
    fn wall(seconds: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_765_000_000 + seconds)
    }

    fn failure() -> Error {
        Error::Api {
            status: 500,
            message: None,
            code: None,
        }
    }

    /// A failure to send a request, as when ClickUp cannot be reached.
    fn unreachable() -> Error {
        let error = reqwest::Client::new()
            .get("not a URL")
            .build()
            .expect_err("a request needs a URL");
        Error::Transport(error)
    }

    fn rate_limited(reset_at: Option<SystemTime>) -> Error {
        Error::RateLimited { reset_at }
    }

    /// A Refresh of Home shown with the focus, whose first load succeeded at 0 s.
    fn loaded_at_start(clock: &Clock) -> HomeRefresh {
        let mut refresh = HomeRefresh::new(true);
        refresh.show(true, clock.at(0));
        refresh.loaded(clock.at(0));
        refresh
    }

    #[test]
    fn becoming_the_page_shown_loads_as_what_the_user_looks_at() {
        let clock = Clock::new();
        let mut refresh = HomeRefresh::new(true);

        assert_eq!(refresh.show(true, clock.at(0)), Some(Lane::Foreground));
    }

    #[test]
    fn becoming_the_page_shown_without_focus_loads_nothing() {
        let clock = Clock::new();
        let mut refresh = HomeRefresh::new(false);

        assert_eq!(refresh.show(true, clock.at(0)), None);
    }

    #[test]
    fn regaining_focus_while_shown_loads_as_what_the_user_looks_at() {
        let clock = Clock::new();
        let mut refresh = HomeRefresh::new(false);
        refresh.show(true, clock.at(0));

        assert_eq!(refresh.focus(true, clock.at(1)), Some(Lane::Foreground));
    }

    #[test]
    fn regaining_focus_while_another_page_is_shown_loads_nothing() {
        let clock = Clock::new();
        let mut refresh = HomeRefresh::new(false);

        assert_eq!(refresh.focus(true, clock.at(1)), None);
    }

    #[test]
    fn a_load_in_flight_is_not_asked_again() {
        let clock = Clock::new();
        let mut refresh = HomeRefresh::new(true);
        refresh.show(true, clock.at(0));
        refresh.focus(false, clock.at(1));

        assert_eq!(refresh.focus(true, clock.at(2)), None);
    }

    #[test]
    fn home_loads_again_in_the_background_sixty_seconds_after_the_last_load() {
        let clock = Clock::new();
        let mut refresh = loaded_at_start(&clock);

        assert_eq!(refresh.next_due(), Some(clock.at(60)));
        assert_eq!(refresh.tick(clock.at(59)), None);
        assert_eq!(refresh.tick(clock.at(60)), Some(Lane::Background));
    }

    #[test]
    fn home_does_not_load_again_while_another_page_is_shown() {
        let clock = Clock::new();
        let mut refresh = loaded_at_start(&clock);

        refresh.show(false, clock.at(10));

        assert_eq!(refresh.next_due(), None);
        assert_eq!(refresh.tick(clock.at(90)), None);
    }

    #[test]
    fn home_does_not_load_again_while_the_window_has_no_focus() {
        let clock = Clock::new();
        let mut refresh = loaded_at_start(&clock);

        refresh.focus(false, clock.at(10));

        assert_eq!(refresh.next_due(), None);
        assert_eq!(refresh.tick(clock.at(90)), None);
    }

    #[test]
    fn a_failed_refresh_keeps_the_tasks_shown() {
        let clock = Clock::new();
        let mut refresh = loaded_at_start(&clock);
        refresh.tick(clock.at(60));

        assert_eq!(
            refresh.failed(&failure(), clock.now(61)),
            Failure::KeepShown
        );
    }

    #[test]
    fn a_failed_first_load_offers_retry() {
        let clock = Clock::new();
        let mut refresh = HomeRefresh::new(true);
        refresh.show(true, clock.at(0));

        assert_eq!(
            refresh.failed(&failure(), clock.now(1)),
            Failure::OfferRetry
        );
    }

    #[test]
    fn retry_loads_again_at_once() {
        let clock = Clock::new();
        let mut refresh = HomeRefresh::new(true);
        refresh.show(true, clock.at(0));
        refresh.failed(&failure(), clock.now(1));

        assert_eq!(refresh.reload(clock.at(5)), Some(Lane::Foreground));
    }

    #[test]
    fn a_rate_limited_first_load_keeps_the_shimmer() {
        let clock = Clock::new();
        let mut refresh = HomeRefresh::new(true);
        refresh.show(true, clock.at(0));

        assert_eq!(
            refresh.failed(&rate_limited(Some(wall(30))), clock.now(1)),
            Failure::KeepShown
        );
    }

    #[test]
    fn a_rate_limit_holds_every_load_until_its_reset_time() {
        let clock = Clock::new();
        let mut refresh = HomeRefresh::new(true);
        refresh.show(true, clock.at(0));
        refresh.failed(&rate_limited(Some(wall(30))), clock.now(1));

        assert_eq!(refresh.reload(clock.at(10)), None);
        assert_eq!(refresh.next_due(), Some(clock.at(30)));
        assert_eq!(refresh.tick(clock.at(29)), None);
        assert_eq!(refresh.tick(clock.at(30)), Some(Lane::Foreground));
    }

    #[test]
    fn a_rate_limit_that_does_not_say_its_reset_time_holds_a_minute() {
        let clock = Clock::new();
        let mut refresh = HomeRefresh::new(true);
        refresh.show(true, clock.at(0));

        refresh.failed(&rate_limited(None), clock.now(1));

        assert_eq!(refresh.next_due(), Some(clock.at(61)));
    }

    #[test]
    fn a_load_held_by_a_rate_limit_goes_through_the_lane_it_was_asked_through() {
        let clock = Clock::new();
        let mut refresh = loaded_at_start(&clock);
        refresh.tick(clock.at(60));
        refresh.failed(&rate_limited(Some(wall(80))), clock.now(61));

        assert_eq!(refresh.tick(clock.at(80)), Some(Lane::Background));
    }

    #[test]
    fn nothing_says_how_fresh_home_is_before_a_load_succeeded() {
        let clock = Clock::new();
        let mut refresh = HomeRefresh::new(true);
        refresh.show(true, clock.at(0));
        refresh.failed(&failure(), clock.now(1));

        assert_eq!(refresh.freshness(clock.at(2)), None);
    }

    #[test]
    fn home_tells_how_long_ago_it_loaded() {
        let clock = Clock::new();
        let refresh = loaded_at_start(&clock);

        assert_eq!(
            refresh.freshness(clock.at(130)),
            Some(Freshness::Updated {
                ago: "2m ago".to_owned(),
                stale: false
            })
        );
    }

    #[test]
    fn a_failed_refresh_ages_updated_ago_into_a_warning() {
        let clock = Clock::new();
        let mut refresh = loaded_at_start(&clock);
        refresh.tick(clock.at(60));

        refresh.failed(&failure(), clock.now(61));

        assert_eq!(
            refresh.freshness(clock.at(61)),
            Some(Freshness::Updated {
                ago: "1m ago".to_owned(),
                stale: true
            })
        );
    }

    #[test]
    fn a_refresh_that_cannot_reach_clickup_says_so() {
        let clock = Clock::new();
        let mut refresh = loaded_at_start(&clock);
        refresh.tick(clock.at(60));

        refresh.failed(&unreachable(), clock.now(61));

        assert_eq!(
            refresh.freshness(clock.at(61)),
            Some(Freshness::Unreachable {
                ago: "1m ago".to_owned()
            })
        );
    }

    #[test]
    fn a_load_that_succeeds_again_freshens_updated_ago() {
        let clock = Clock::new();
        let mut refresh = loaded_at_start(&clock);
        refresh.tick(clock.at(60));
        refresh.failed(&failure(), clock.now(61));
        refresh.tick(clock.at(121));

        refresh.loaded(clock.at(122));

        assert_eq!(
            refresh.freshness(clock.at(122)),
            Some(Freshness::Updated {
                ago: "just now".to_owned(),
                stale: false
            })
        );
    }

    #[test]
    fn another_workspace_loads_at_once_as_what_the_user_looks_at() {
        let clock = Clock::new();
        let mut refresh = loaded_at_start(&clock);

        assert_eq!(refresh.restart(clock.at(10)), Some(Lane::Foreground));
    }

    #[test]
    fn another_workspace_starts_from_nothing_loaded() {
        let clock = Clock::new();
        let mut refresh = loaded_at_start(&clock);

        refresh.restart(clock.at(10));

        assert_eq!(refresh.freshness(clock.at(11)), None);
        assert_eq!(
            refresh.failed(&failure(), clock.now(11)),
            Failure::OfferRetry
        );
    }

    #[test]
    fn another_workspace_shown_during_a_load_loads_again() {
        let clock = Clock::new();
        let mut refresh = HomeRefresh::new(true);
        refresh.show(true, clock.at(0));

        assert_eq!(refresh.restart(clock.at(1)), Some(Lane::Foreground));
    }
}
