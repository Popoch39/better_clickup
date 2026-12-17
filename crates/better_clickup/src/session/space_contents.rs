//! The content of the Spaces of the Workspace shown, and the order their loads start in. Every
//! Space loads in the background, a few at a time and within a share of the rate limit of
//! ClickUp; a Space the user wants to see loads at once.
//!
//! No gpui and no network: the Session runs the loads this module hands out, and gives it the
//! clock.

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use clickup::{Error, SpaceContent};

use super::state::SpaceContentState;

/// How many Spaces load in the background at once. The content of a Space is two requests, so
/// as many requests are in flight as the overview keeps for the Spaces of the Workspaces.
const MAX_CONCURRENT_LOADS: usize = 2;
/// How many loads start in the background within [`BUDGET_WINDOW`]: 30 requests of the 100
/// ClickUp allows a token each minute. The rest is left to what the user is looking at, the
/// board and its Refresh first.
const MAX_LOADS_PER_WINDOW: usize = 15;
const BUDGET_WINDOW: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct SpaceContents {
    states: HashMap<String, SpaceContentState>,
    /// The Spaces whose load has not started, the next one first.
    waiting: VecDeque<String>,
    in_flight: HashSet<String>,
    /// When the loads of the last [`BUDGET_WINDOW`] started, the oldest first.
    recent_starts: VecDeque<Instant>,
}

/// What the background loading does next.
#[derive(Debug, PartialEq, Eq)]
pub enum NextLoad {
    /// The load of the content of this Space starts now.
    Start(String),
    /// No load can start before this instant: the last ones used the share of the rate limit.
    WaitUntil(Instant),
    /// No load can start: none waits, or as many as allowed are in flight.
    Nothing,
}

impl SpaceContents {
    /// Drops what was loaded, with the loads in flight, and queues the content of `space_ids`,
    /// to load in that order. The loads started so far still count against the rate limit.
    pub fn queue(&mut self, space_ids: impl IntoIterator<Item = String>) {
        self.waiting = space_ids.into_iter().collect();
        self.in_flight.clear();
        self.states = self
            .waiting
            .iter()
            .map(|space_id| (space_id.clone(), SpaceContentState::Loading))
            .collect();
    }

    /// The content of the Space `space_id`, as far as it is loaded; none for a Space that was
    /// not queued.
    pub fn state(&self, space_id: &str) -> Option<&SpaceContentState> {
        self.states.get(space_id)
    }

    /// What the background loading does at `now`. A load handed out is in flight until
    /// [`Self::finish`] ends it: the caller asks again until no load starts, and after each
    /// load ends.
    pub fn next_load(&mut self, now: Instant) -> NextLoad {
        self.forget_old_starts(now);
        if self.waiting.is_empty() || self.in_flight.len() >= MAX_CONCURRENT_LOADS {
            return NextLoad::Nothing;
        }
        if self.recent_starts.len() >= MAX_LOADS_PER_WINDOW
            && let Some(oldest) = self.recent_starts.front()
        {
            return NextLoad::WaitUntil(*oldest + BUDGET_WINDOW);
        }
        match self.waiting.pop_front() {
            Some(space_id) => {
                self.start(&space_id, now);
                NextLoad::Start(space_id)
            }
            None => NextLoad::Nothing,
        }
    }

    /// Asks for the content of the Space `space_id` at once, as the user wants to see it.
    /// Returns whether its load starts now: one that waited for its turn, or one that failed
    /// and is tried again. Content that is loaded or loading is not loaded a second time.
    pub fn load_now(&mut self, space_id: &str, now: Instant) -> bool {
        let failed = matches!(
            self.states.get(space_id),
            Some(SpaceContentState::Failed(_))
        );
        let waited = self.waiting.iter().position(|waiting| waiting == space_id);
        if let Some(position) = waited {
            self.waiting.remove(position);
        } else if !failed {
            return false;
        }
        self.states
            .insert(space_id.to_owned(), SpaceContentState::Loading);
        self.forget_old_starts(now);
        self.start(space_id, now);
        true
    }

    /// Ends the load of the Space `space_id` with what it brought. The result of a load that
    /// is not in flight anymore, as other Spaces were queued since, is ignored.
    pub fn finish(&mut self, space_id: &str, result: Result<SpaceContent, Error>) {
        if !self.in_flight.remove(space_id) {
            return;
        }
        let state = match result {
            Ok(content) => SpaceContentState::Loaded(content),
            Err(error) => SpaceContentState::Failed(error),
        };
        self.states.insert(space_id.to_owned(), state);
    }

    /// Whether a load waits for its turn while fewer loads than allowed are in flight: one
    /// starts once the rate limit leaves it room.
    pub fn has_load_to_start(&self) -> bool {
        !self.waiting.is_empty() && self.in_flight.len() < MAX_CONCURRENT_LOADS
    }

    /// Whether the content of a Space still loads, or waits for its turn.
    pub fn is_loading(&self) -> bool {
        !self.waiting.is_empty() || !self.in_flight.is_empty()
    }

    fn start(&mut self, space_id: &str, now: Instant) {
        self.in_flight.insert(space_id.to_owned());
        self.recent_starts.push_back(now);
    }

    fn forget_old_starts(&mut self, now: Instant) {
        while let Some(oldest) = self.recent_starts.front()
            && now.duration_since(*oldest) >= BUDGET_WINDOW
        {
            self.recent_starts.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use clickup::{Error, List, SpaceContent};

    use super::{NextLoad, SpaceContents};
    use crate::session::SpaceContentState;

    const MINUTE: Duration = Duration::from_secs(60);

    fn queued(space_ids: &[&str]) -> SpaceContents {
        let mut contents = SpaceContents::default();
        contents.queue(ids(space_ids));
        contents
    }

    fn ids(space_ids: &[&str]) -> Vec<String> {
        space_ids.iter().map(|id| (*id).to_owned()).collect()
    }

    /// The content of a Space that holds one List of this name.
    fn content(list_name: &str) -> SpaceContent {
        SpaceContent {
            folders: Vec::new(),
            folderless_lists: vec![List {
                id: list_name.to_owned(),
                name: list_name.to_owned(),
                color: None,
            }],
        }
    }

    /// The Spaces whose load starts at `now`, until none starts anymore.
    fn started(contents: &mut SpaceContents, now: Instant) -> Vec<String> {
        let mut started = Vec::new();
        while let NextLoad::Start(space_id) = contents.next_load(now) {
            started.push(space_id);
        }
        started
    }

    /// Runs every load that can start at `now` to its end, and tells how many did.
    fn loaded_at(contents: &mut SpaceContents, now: Instant) -> usize {
        let mut loaded = 0;
        while let NextLoad::Start(space_id) = contents.next_load(now) {
            contents.finish(&space_id, Ok(content("Backlog")));
            loaded += 1;
        }
        loaded
    }

    fn is_loading(contents: &SpaceContents, space_id: &str) -> bool {
        matches!(contents.state(space_id), Some(SpaceContentState::Loading))
    }

    #[test]
    fn loads_two_spaces_at_a_time_in_the_order_queued() {
        let now = Instant::now();
        let mut contents = queued(&["1", "2", "3", "4"]);

        assert_eq!(started(&mut contents, now), ["1", "2"]);

        contents.finish("2", Ok(content("Backlog")));
        assert_eq!(started(&mut contents, now), ["3"]);

        contents.finish("1", Ok(content("Backlog")));
        contents.finish("3", Ok(content("Backlog")));
        assert_eq!(started(&mut contents, now), ["4"]);

        contents.finish("4", Ok(content("Backlog")));
        assert_eq!(contents.next_load(now), NextLoad::Nothing);
    }

    #[test]
    fn a_space_queued_is_loading_until_its_content_arrives() {
        let now = Instant::now();
        let mut contents = queued(&["1", "2", "3"]);
        // The third waits for its turn: it is loading all the same.
        started(&mut contents, now);
        assert!(["1", "2", "3"].iter().all(|id| is_loading(&contents, id)));

        contents.finish("1", Ok(content("Backlog")));

        let loaded = match contents.state("1") {
            Some(SpaceContentState::Loaded(loaded)) => Some(loaded),
            _ => None,
        };
        assert_eq!(loaded, Some(&content("Backlog")));
        assert!(is_loading(&contents, "2"));
    }

    #[test]
    fn a_load_has_to_start_while_a_space_waits_and_fewer_than_two_are_in_flight() {
        let now = Instant::now();
        let mut contents = queued(&["1", "2", "3"]);
        assert!(contents.has_load_to_start());

        started(&mut contents, now);
        assert!(!contents.has_load_to_start());

        contents.finish("1", Ok(content("Backlog")));
        assert!(contents.has_load_to_start());
    }

    #[test]
    fn loads_until_the_last_space_queued_has_its_content() {
        let now = Instant::now();
        let mut contents = queued(&["1", "2"]);
        started(&mut contents, now);
        contents.finish("1", Ok(content("Backlog")));
        assert!(contents.is_loading());

        contents.finish("2", Err(Error::Unauthorized));

        assert!(!contents.is_loading());
        assert!(!contents.has_load_to_start());
    }

    #[test]
    fn a_space_that_was_not_queued_has_no_content() {
        let contents = queued(&["1"]);

        assert!(contents.state("2").is_none());
    }

    #[test]
    fn a_failure_stays_with_its_space() {
        let now = Instant::now();
        let mut contents = queued(&["1", "2"]);
        started(&mut contents, now);

        contents.finish("1", Err(Error::Unauthorized));
        contents.finish("2", Ok(content("Backlog")));

        assert!(matches!(
            contents.state("1"),
            Some(SpaceContentState::Failed(Error::Unauthorized))
        ));
        assert!(matches!(
            contents.state("2"),
            Some(SpaceContentState::Loaded(_))
        ));
    }

    #[test]
    fn starts_fifteen_loads_a_minute_at_most_and_carries_on_when_the_minute_is_over() {
        let start = Instant::now();
        let space_ids: Vec<String> = (1..=20).map(|id| id.to_string()).collect();
        let mut contents = SpaceContents::default();
        contents.queue(space_ids);

        assert_eq!(loaded_at(&mut contents, start), 15);
        assert_eq!(
            contents.next_load(start + Duration::from_secs(59)),
            NextLoad::WaitUntil(start + MINUTE)
        );

        assert_eq!(loaded_at(&mut contents, start + MINUTE), 5);
        assert_eq!(contents.next_load(start + MINUTE), NextLoad::Nothing);
    }

    #[test]
    fn the_minute_is_counted_from_each_load_not_from_the_first() {
        let start = Instant::now();
        let later = start + Duration::from_secs(30);
        let space_ids: Vec<String> = (1..=30).map(|id| id.to_string()).collect();
        let mut contents = SpaceContents::default();
        contents.queue(space_ids);
        // Ten loads at first, five half a minute later.
        for _ in 0..10 {
            let NextLoad::Start(space_id) = contents.next_load(start) else {
                panic!("a load should start");
            };
            contents.finish(&space_id, Ok(content("Backlog")));
        }
        assert_eq!(loaded_at(&mut contents, later), 5);

        // The first ten leave the last minute together, the other five do not.
        assert_eq!(loaded_at(&mut contents, start + MINUTE), 10);
        assert_eq!(
            contents.next_load(start + MINUTE),
            NextLoad::WaitUntil(later + MINUTE)
        );
    }

    #[test]
    fn a_space_the_user_wants_to_see_loads_at_once_ahead_of_its_turn() {
        let now = Instant::now();
        let mut contents = queued(&["1", "2", "3", "4"]);
        started(&mut contents, now);

        // Two loads are in flight already: the fourth starts all the same.
        assert!(contents.load_now("4", now));

        // It does not start a second time when its turn comes.
        contents.finish("1", Ok(content("Backlog")));
        contents.finish("2", Ok(content("Backlog")));
        contents.finish("4", Ok(content("Backlog")));
        assert_eq!(started(&mut contents, now), ["3"]);
        assert!(matches!(
            contents.state("4"),
            Some(SpaceContentState::Loaded(_))
        ));
    }

    #[test]
    fn a_space_the_user_wants_to_see_does_not_wait_for_the_minute_to_be_over() {
        let start = Instant::now();
        let space_ids: Vec<String> = (1..=20).map(|id| id.to_string()).collect();
        let mut contents = SpaceContents::default();
        contents.queue(space_ids);
        loaded_at(&mut contents, start);

        assert!(contents.load_now("20", start));
    }

    #[test]
    fn content_loading_or_loaded_is_not_loaded_a_second_time() {
        let now = Instant::now();
        let mut contents = queued(&["1", "2"]);
        started(&mut contents, now);

        assert!(!contents.load_now("1", now));

        contents.finish("1", Ok(content("Backlog")));
        assert!(!contents.load_now("1", now));
        assert!(matches!(
            contents.state("1"),
            Some(SpaceContentState::Loaded(_))
        ));
    }

    #[test]
    fn content_that_failed_to_load_is_tried_again_when_the_user_wants_to_see_it() {
        let now = Instant::now();
        let mut contents = queued(&["1"]);
        started(&mut contents, now);
        contents.finish("1", Err(Error::Unauthorized));

        assert!(contents.load_now("1", now));
        assert!(is_loading(&contents, "1"));

        contents.finish("1", Ok(content("Backlog")));
        assert!(matches!(
            contents.state("1"),
            Some(SpaceContentState::Loaded(_))
        ));
    }

    #[test]
    fn a_space_that_was_not_queued_is_not_loaded() {
        let mut contents = queued(&["1"]);

        assert!(!contents.load_now("2", Instant::now()));
        assert!(contents.state("2").is_none());
    }

    #[test]
    fn queuing_other_spaces_drops_what_was_loaded_and_what_was_loading() {
        let now = Instant::now();
        let mut contents = queued(&["1", "2", "3"]);
        started(&mut contents, now);
        contents.finish("1", Ok(content("Backlog")));

        contents.queue(ids(&["7", "8", "9"]));
        // The load of the Space 2 was in flight: what it brings has nowhere to go.
        contents.finish("2", Ok(content("Backlog")));

        assert!(
            ["1", "2", "3"]
                .iter()
                .all(|id| contents.state(id).is_none())
        );
        assert!(["7", "8", "9"].iter().all(|id| is_loading(&contents, id)));
        assert_eq!(started(&mut contents, now), ["7", "8"]);
    }

    #[test]
    fn the_loads_of_the_spaces_queued_before_still_count_in_the_minute() {
        let start = Instant::now();
        let mut contents = SpaceContents::default();
        contents.queue((1..=15).map(|id| id.to_string()));
        assert_eq!(loaded_at(&mut contents, start), 15);

        contents.queue(ids(&["90", "91"]));

        assert_eq!(
            contents.next_load(start),
            NextLoad::WaitUntil(start + MINUTE)
        );
        assert_eq!(loaded_at(&mut contents, start + MINUTE), 2);
    }
}
