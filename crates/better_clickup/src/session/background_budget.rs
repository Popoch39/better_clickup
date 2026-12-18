//! The share of the rate limit of ClickUp left to the work done in the background: the walk
//! through the Tasks of the Workspace shown, the loads of the content of its Spaces and the read
//! of its User groups, which take it together. A token is allowed 100 requests a minute; what the background leaves goes
//! to what the user looks at: the Board view, its Refresh, the Covers of its cards, moves and Comments.
//!
//! No gpui and no network: the Session and the Task indexer hand in the clock, and send the
//! requests this module makes room for.

use std::collections::VecDeque;
use std::time::{Duration, SystemTime};

/// How many requests the background sends within [`WINDOW`] at most, every kind of work
/// together: the pace of the walk alone. The 60 left cover the Refresh (about 26 a minute) and the
/// loads of a board opened meanwhile, its Covers read one Task at a time as the cards come on
/// screen.
const MAX_REQUESTS: usize = 40;
const WINDOW: Duration = Duration::from_secs(60);
/// How long the background waits after a rate limit that does not say when it resets: the
/// limit of a token is counted by the minute.
const RATE_LIMIT_WAIT: Duration = Duration::from_secs(60);

/// A piece of work done in the background.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundWork {
    /// The load of the content of a Space: its Folders and its folderless Lists, two requests.
    SpaceContent,
    /// A page of the walk through the Tasks of the Workspace shown, one request.
    TaskPage,
    /// A read of the watch for Notifications (ADR 0010): a page of the Tasks of a Workspace
    /// updated since its last cycle, or the newest Comments of one of them, one request.
    WatchRead,
    /// The read of the User groups of a Workspace, one request.
    UserGroups,
}

impl BackgroundWork {
    fn requests(self) -> usize {
        match self {
            Self::SpaceContent => 2,
            Self::TaskPage | Self::WatchRead | Self::UserGroups => 1,
        }
    }
}

/// When a piece of work can be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// Now: [`BackgroundBudget::spend`] notes it once it is sent.
    Now,
    /// Not before this wait is over.
    Wait(Duration),
    /// Not while the content of the Spaces loads: the walk gives way to it.
    Yield,
}

/// The requests the background sent in the last minute, and what holds it back.
#[derive(Default)]
pub struct BackgroundBudget {
    /// When each request of the last minute was sent, the oldest first.
    sent: VecDeque<SystemTime>,
    /// Until when a rate limit holds every background request.
    paused_until: Option<SystemTime>,
    space_loads_running: bool,
}

impl BackgroundBudget {
    /// When `work` can be sent, at `now`.
    pub fn slot(&self, work: BackgroundWork, now: SystemTime) -> Slot {
        if work == BackgroundWork::TaskPage && self.space_loads_running {
            return Slot::Yield;
        }
        if let Some(wait) = self
            .paused_until
            .and_then(|until| until.duration_since(now).ok())
            && !wait.is_zero()
        {
            return Slot::Wait(wait);
        }
        let recent: Vec<SystemTime> = self
            .sent
            .iter()
            .copied()
            .filter(|sent| in_window(*sent, now))
            .collect();
        let over = (recent.len() + work.requests()).saturating_sub(MAX_REQUESTS);
        match over.checked_sub(1).and_then(|index| recent.get(index)) {
            // Once the `over` oldest requests have left the minute, there is room.
            Some(oldest) => {
                let leaves_at = *oldest + WINDOW;
                Slot::Wait(leaves_at.duration_since(now).unwrap_or_default())
            }
            None => Slot::Now,
        }
    }

    /// Notes that `work` was sent at `now`.
    pub fn spend(&mut self, work: BackgroundWork, now: SystemTime) {
        while self.sent.front().is_some_and(|sent| !in_window(*sent, now)) {
            self.sent.pop_front();
        }
        self.sent.extend(std::iter::repeat_n(now, work.requests()));
    }

    /// Holds every background request until `reset_at`, when ClickUp answered a request with
    /// its rate limit at `now`; for a minute when it did not say when the limit resets.
    pub fn rate_limited(&mut self, reset_at: Option<SystemTime>, now: SystemTime) {
        let until = reset_at.unwrap_or(now + RATE_LIMIT_WAIT);
        self.paused_until = Some(self.paused_until.map_or(until, |paused| paused.max(until)));
    }

    /// Notes whether the content of the Spaces loads, which the walk gives way to.
    pub fn set_space_loads_running(&mut self, running: bool) {
        self.space_loads_running = running;
    }
}

/// Whether a request sent at `sent` counts in the minute that ends at `now`. One sent after
/// `now`, as a clock that went back tells, does.
fn in_window(sent: SystemTime, now: SystemTime) -> bool {
    now.duration_since(sent)
        .map_or(true, |elapsed| elapsed < WINDOW)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::{BackgroundBudget, BackgroundWork, Slot};

    const MINUTE: Duration = Duration::from_secs(60);

    /// The instant `secs` seconds after the Unix epoch.
    fn at(secs: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(secs)
    }

    fn secs(secs: u64) -> Duration {
        Duration::from_secs(secs)
    }

    /// A budget that sent `work` `times` times at `secs` seconds.
    fn spent(budget: &mut BackgroundBudget, work: BackgroundWork, times: usize, secs: u64) {
        for _ in 0..times {
            budget.spend(work, at(secs));
        }
    }

    #[test]
    fn the_walk_and_the_space_loads_together_send_forty_requests_a_minute_at_most() {
        let mut budget = BackgroundBudget::default();
        spent(&mut budget, BackgroundWork::TaskPage, 20, 0);
        spent(&mut budget, BackgroundWork::SpaceContent, 10, 0);

        assert_eq!(
            budget.slot(BackgroundWork::TaskPage, at(10)),
            Slot::Wait(secs(50))
        );
        assert_eq!(
            budget.slot(BackgroundWork::SpaceContent, at(10)),
            Slot::Wait(secs(50))
        );
    }

    #[test]
    fn there_is_room_once_the_minute_is_over() {
        let mut budget = BackgroundBudget::default();
        spent(&mut budget, BackgroundWork::TaskPage, 40, 0);

        assert_eq!(budget.slot(BackgroundWork::TaskPage, at(60)), Slot::Now);
    }

    #[test]
    fn a_request_waits_until_the_oldest_one_leaves_the_minute() {
        let mut budget = BackgroundBudget::default();
        spent(&mut budget, BackgroundWork::TaskPage, 20, 0);
        spent(&mut budget, BackgroundWork::TaskPage, 20, 20);

        assert_eq!(
            budget.slot(BackgroundWork::TaskPage, at(30)),
            Slot::Wait(secs(30))
        );
    }

    #[test]
    fn the_content_of_a_space_waits_for_room_for_its_two_requests() {
        let mut budget = BackgroundBudget::default();
        spent(&mut budget, BackgroundWork::TaskPage, 1, 0);
        spent(&mut budget, BackgroundWork::TaskPage, 38, 10);

        assert_eq!(budget.slot(BackgroundWork::TaskPage, at(20)), Slot::Now);
        assert_eq!(
            budget.slot(BackgroundWork::SpaceContent, at(20)),
            Slot::Wait(secs(40))
        );
    }

    #[test]
    fn the_walk_yields_while_the_content_of_the_spaces_loads() {
        let mut budget = BackgroundBudget::default();

        budget.set_space_loads_running(true);

        assert_eq!(budget.slot(BackgroundWork::TaskPage, at(0)), Slot::Yield);
        assert_eq!(budget.slot(BackgroundWork::SpaceContent, at(0)), Slot::Now);
    }

    #[test]
    fn the_walk_goes_on_once_the_content_of_the_spaces_has_loaded() {
        let mut budget = BackgroundBudget::default();
        budget.set_space_loads_running(true);

        budget.set_space_loads_running(false);

        assert_eq!(budget.slot(BackgroundWork::TaskPage, at(0)), Slot::Now);
    }

    #[test]
    fn a_rate_limit_holds_every_background_work_until_it_resets() {
        let mut budget = BackgroundBudget::default();

        budget.rate_limited(Some(at(30)), at(5));

        assert_eq!(
            budget.slot(BackgroundWork::TaskPage, at(10)),
            Slot::Wait(secs(20))
        );
        assert_eq!(
            budget.slot(BackgroundWork::SpaceContent, at(10)),
            Slot::Wait(secs(20))
        );
        assert_eq!(budget.slot(BackgroundWork::TaskPage, at(30)), Slot::Now);
    }

    #[test]
    fn a_rate_limit_that_does_not_say_when_it_resets_holds_the_background_a_minute() {
        let mut budget = BackgroundBudget::default();

        budget.rate_limited(None, at(5));

        assert_eq!(
            budget.slot(BackgroundWork::SpaceContent, at(5)),
            Slot::Wait(MINUTE)
        );
    }

    #[test]
    fn an_earlier_reset_does_not_shorten_the_wait_of_a_later_one() {
        let mut budget = BackgroundBudget::default();
        budget.rate_limited(Some(at(40)), at(5));

        budget.rate_limited(Some(at(20)), at(6));

        assert_eq!(
            budget.slot(BackgroundWork::TaskPage, at(10)),
            Slot::Wait(secs(30))
        );
    }
}
