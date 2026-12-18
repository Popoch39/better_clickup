//! The Refresh of a board (ADR 0003): what to read from ClickUp, and when, so that a Remote
//! change shows without the user asking.
//!
//! Every 5 seconds it reads the Tasks of the List updated since the last read and the newest
//! Comments of the Task open in the drawer; every minute the whole board; and when the window
//! regains focus, the whole board and the newest Comments of the open Task. The cycles stop while the window has no focus, and every read waits for the
//! reset time after a rate-limited answer.
//!
//! A pure state, fed with clock ticks, focus and answers: the Board entity runs the reads it asks
//! for and tells it how they went.

use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime};

use clickup::{Error, RATE_LIMIT_WAIT};

/// How often the Tasks updated since the last read, and the newest Comments, are read.
const CYCLE: Duration = Duration::from_secs(5);
/// How often the whole board is read, which alone shows a Task deleted, archived or moved out of
/// the List.
const BOARD_CYCLE: Duration = Duration::from_secs(60);
/// How far before the last read the Tasks updated since are asked for, so that a clock of
/// ClickUp a little behind this one loses no change. A Task read twice changes nothing.
const DELTA_OVERLAP: Duration = Duration::from_secs(10);
/// How old the last read that succeeded is when what it shows is told stale, once a read failed
/// since: several cycles of the board in a row. Home ages its "Updated … ago" the same.
pub const STALE_AFTER: Duration = Duration::from_secs(30);

/// The same moment on the monotonic clock, which times the cycles, and on the wall clock, which
/// ClickUp dates changes with.
#[derive(Debug, Clone, Copy)]
pub struct Now {
    pub instant: Instant,
    pub wall: SystemTime,
}

impl Now {
    pub fn current() -> Self {
        Self {
            instant: Instant::now(),
            wall: SystemTime::now(),
        }
    }

    /// When a rate limit ClickUp answered at this moment ends: at `reset_at` when ClickUp says,
    /// else once the minute it counts requests in has passed.
    pub fn rate_limit_end(self, reset_at: Option<SystemTime>) -> Instant {
        let wait = reset_at.map_or(RATE_LIMIT_WAIT, |reset_at| {
            reset_at.duration_since(self.wall).unwrap_or_default()
        });
        self.instant + wait
    }
}

/// What the Refresh asks to read from ClickUp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Read {
    /// The whole board: the Statuses of the List and all its Tasks.
    Board,
    /// The Tasks of the List updated after `since`.
    UpdatedTasks { since: SystemTime },
    /// The newest page of Comments of the Task `task_id`.
    NewestComments { task_id: String },
}

/// A read, numbered so that its answer is told apart from the others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub number: u64,
    pub read: Read,
}

/// The local moves of one Task, as far as reads of the board must not undo them.
#[derive(Default)]
struct LocalMoves {
    /// How many moves of the Task ClickUp has not answered yet.
    unsettled: u32,
    /// The number of the last read asked when the last of them settled: the answers to this read
    /// and those before it may still show the Task where it was.
    settled_after: u64,
}

/// How the last read of the board went, as far as it tells how fresh the board is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BoardReads {
    /// None failed yet, or the last one succeeded.
    Succeeding,
    /// The last one failed with an answer.
    Failing,
    /// The last one failed as ClickUp could not be reached.
    Unreachable,
}

/// A read of the board, whole or of its updated Tasks, not answered yet.
struct BoardRead {
    number: u64,
    /// When it was asked, on the wall clock: once it succeeds, the next read asks for the Tasks
    /// updated since then.
    asked_at: SystemTime,
}

pub struct Refresh {
    /// Whether the window has the focus; the cycles stop while it has not.
    focused: bool,
    /// When the next cycle is due.
    next_cycle: Instant,
    /// When the whole board is due again.
    next_board: Instant,
    /// Until when ClickUp refuses requests, after a rate-limited answer.
    limited_until: Option<Instant>,
    /// When the last read of the board that succeeded was asked, on the wall clock.
    read_since: Option<SystemTime>,
    board_read: Option<BoardRead>,
    /// The number of the read of the newest Comments not answered yet.
    comments_read: Option<u64>,
    /// The number of the last read asked.
    last_number: u64,
    /// When the last read of the board that succeeded was answered.
    updated_at: Option<Instant>,
    /// How the last read of the board went.
    board_reads: BoardReads,
    /// The Tasks moved here, by their id, while a read could still undo their move.
    moves: HashMap<String, LocalMoves>,
}

impl Refresh {
    /// A Refresh that has read nothing yet; `focused` tells whether the window has the focus.
    pub fn new(focused: bool, now: Instant) -> Self {
        Self {
            focused,
            next_cycle: now + CYCLE,
            next_board: now + BOARD_CYCLE,
            limited_until: None,
            read_since: None,
            board_read: None,
            comments_read: None,
            last_number: 0,
            updated_at: None,
            board_reads: BoardReads::Succeeding,
            moves: HashMap::new(),
        }
    }

    /// Notes that the Task `task_id` was moved or changed here and ClickUp is asked to do the
    /// same.
    pub fn move_started(&mut self, task_id: &str) {
        self.moves.entry(task_id.to_owned()).or_default().unsettled += 1;
    }

    /// Notes that ClickUp answered a move or a change of the Task `task_id`, made or refused.
    pub fn move_settled(&mut self, task_id: &str) {
        if let Some(moves) = self.moves.get_mut(task_id) {
            moves.unsettled = moves.unsettled.saturating_sub(1);
            moves.settled_after = self.last_number;
        }
    }

    /// Whether the answer to the read `number` is to be ignored for the Task `task_id`: it was
    /// asked before a local move of the Task settled, so it may show the Task where it was.
    pub fn ignores(&self, number: u64, task_id: &str) -> bool {
        self.moves
            .get(task_id)
            .is_some_and(|moves| moves.unsettled > 0 || number <= moves.settled_after)
    }

    /// When the board was last read whole or in part, if ever.
    pub fn updated_at(&self) -> Option<Instant> {
        self.updated_at
    }

    /// Whether the board is behind ClickUp: a cycle failed and the last read of the board that
    /// succeeded is old.
    pub fn is_stale(&self, now: Instant) -> bool {
        self.board_reads != BoardReads::Succeeding
            && self
                .updated_at
                .is_some_and(|updated_at| now.saturating_duration_since(updated_at) >= STALE_AFTER)
    }

    /// Whether the board is stale because the last read of the board could not reach ClickUp.
    pub fn is_unreachable(&self, now: Instant) -> bool {
        self.board_reads == BoardReads::Unreachable && self.is_stale(now)
    }

    /// Asks for the whole board now, in place of a read of the board not answered yet, whose
    /// answer is then ignored.
    pub fn read_board(&mut self, now: Now) -> Request {
        self.next_board = now.instant + BOARD_CYCLE;
        self.ask_board(Read::Board, now)
    }

    /// When the next read is due: the next cycle while the window has the focus, never before
    /// the rate limit resets.
    pub fn next_due(&self) -> Option<Instant> {
        let due = self.focused.then_some(self.next_cycle)?;
        Some(self.limited_until.map_or(due, |until| due.max(until)))
    }

    /// Takes in whether the window has the focus. Regaining it reads the whole board and the
    /// newest Comments of `open_task`, the Task whose Comments the drawer shows, at once or once
    /// the rate limit resets.
    pub fn focus(&mut self, focused: bool, now: Now, open_task: Option<&str>) -> Vec<Request> {
        let regained = focused && !self.focused;
        self.focused = focused;
        if !regained {
            return Vec::new();
        }
        self.next_cycle = now.instant + CYCLE;
        if self.is_limited(now.instant) {
            // The board is read as soon as the limit resets; the Comments with the next cycle.
            self.next_board = now.instant;
            return Vec::new();
        }
        let mut requests = vec![self.read_board(now)];
        requests.extend(self.comments_read_due(open_task));
        requests
    }

    /// The reads of the cycle due at `now`, if any; `open_task` is the Task whose Comments the
    /// drawer shows. A read already unanswered is not asked again.
    pub fn tick(&mut self, now: Now, open_task: Option<&str>) -> Vec<Request> {
        if self.is_limited(now.instant) || !self.focused || now.instant < self.next_cycle {
            return Vec::new();
        }
        self.cycle(now, open_task)
    }

    /// The reads of the cycle due at `now`.
    fn cycle(&mut self, now: Now, open_task: Option<&str>) -> Vec<Request> {
        self.next_cycle = now.instant + CYCLE;
        let mut requests = Vec::new();
        if self.board_read.is_none() {
            requests.extend(self.board_read_due(now));
        }
        requests.extend(self.comments_read_due(open_task));
        requests
    }

    /// The read of the newest Comments of `open_task`, unless one is unanswered.
    fn comments_read_due(&mut self, open_task: Option<&str>) -> Option<Request> {
        let task_id = open_task.filter(|_| self.comments_read.is_none())?;
        Some(self.ask_comments(task_id))
    }

    /// The read of the Tasks updated since the last read of the board that succeeded, if one
    /// did.
    fn updated_tasks(&self) -> Option<Read> {
        let since = self.read_since? - DELTA_OVERLAP;
        Some(Read::UpdatedTasks { since })
    }

    fn is_limited(&self, now: Instant) -> bool {
        self.limited_until.is_some_and(|until| now < until)
    }

    /// Takes in the answer to the read `number`, and returns whether it is one the Refresh
    /// awaits, rather than one replaced by a newer read.
    pub fn answered(&mut self, number: u64, result: Result<(), &Error>, now: Now) -> bool {
        if let Some(read) = self.board_read.take_if(|read| read.number == number) {
            self.board_answered(&read, result, now);
            self.forget_moves_settled_before(number);
            return true;
        }
        if self.comments_read.take_if(|read| *read == number).is_some() {
            if let Err(error) = result {
                self.limit(error, now);
            }
            return true;
        }
        false
    }

    /// Forgets the moves that settled before the read `number` was asked: neither its answer nor
    /// those of the reads after it can undo them.
    fn forget_moves_settled_before(&mut self, number: u64) {
        self.moves
            .retain(|_, moves| moves.unsettled > 0 || moves.settled_after >= number);
    }

    fn board_answered(&mut self, read: &BoardRead, result: Result<(), &Error>, now: Now) {
        self.board_reads = match result {
            Ok(()) => BoardReads::Succeeding,
            Err(Error::Transport(_)) => BoardReads::Unreachable,
            Err(_) => BoardReads::Failing,
        };
        match result {
            Ok(()) => {
                self.read_since = Some(read.asked_at);
                self.updated_at = Some(now.instant);
            }
            Err(error) => self.limit(error, now),
        }
    }

    /// Waits for the rate limit to reset, when `error` says ClickUp refuses more requests.
    fn limit(&mut self, error: &Error, now: Now) {
        let Error::RateLimited { reset_at } = error else {
            return;
        };
        self.limited_until = Some(now.rate_limit_end(*reset_at));
    }

    /// The read of the board a cycle at `now` asks for: the whole board once a minute, else the
    /// Tasks updated since the last read that succeeded. A board that never loaded waits for the
    /// minute, as a failed read is not worth asking again every cycle.
    fn board_read_due(&mut self, now: Now) -> Option<Request> {
        if now.instant >= self.next_board {
            return Some(self.read_board(now));
        }
        let read = self.updated_tasks()?;
        Some(self.ask_board(read, now))
    }

    /// Asks for a read of the board.
    fn ask_board(&mut self, read: Read, now: Now) -> Request {
        let number = self.number();
        self.board_read = Some(BoardRead {
            number,
            asked_at: now.wall,
        });
        Request { number, read }
    }

    /// Asks for the newest Comments of the Task `task_id`, in place of a read of them not
    /// answered yet.
    fn ask_comments(&mut self, task_id: &str) -> Request {
        let number = self.number();
        self.comments_read = Some(number);
        Request {
            number,
            read: Read::NewestComments {
                task_id: task_id.to_owned(),
            },
        }
    }

    fn number(&mut self) -> u64 {
        self.last_number += 1;
        self.last_number
    }
}

#[cfg(test)]
mod tests {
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

        fn at(&self, seconds: u64) -> Now {
            Now {
                instant: self.start + Duration::from_secs(seconds),
                wall: wall(seconds),
            }
        }
    }

    /// The wall clock `seconds` after the start of a test.
    fn wall(seconds: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_765_000_000 + seconds)
    }

    fn read(number: u64, read: Read) -> Request {
        Request { number, read }
    }

    fn updated_tasks_since(seconds: u64) -> Read {
        Read::UpdatedTasks {
            since: wall(seconds) - DELTA_OVERLAP,
        }
    }

    fn newest_comments(task_id: &str) -> Read {
        Read::NewestComments {
            task_id: task_id.to_owned(),
        }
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

    /// A focused Refresh whose first read of the whole board, asked at 0, succeeded at 1.
    fn loaded(clock: &Clock) -> Refresh {
        let mut refresh = Refresh::new(true, clock.at(0).instant);
        let first = refresh.read_board(clock.at(0));
        refresh.answered(first.number, Ok(()), clock.at(1));
        refresh
    }

    #[test]
    fn numbers_the_first_read_of_the_whole_board() {
        let clock = Clock::new();
        let mut refresh = Refresh::new(true, clock.at(0).instant);

        assert_eq!(refresh.read_board(clock.at(0)), read(1, Read::Board));
    }

    #[test]
    fn reads_the_tasks_updated_since_the_last_read_five_seconds_later() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);

        let requests = refresh.tick(clock.at(5), None);

        assert_eq!(requests, [read(2, updated_tasks_since(0))]);
    }

    #[test]
    fn is_due_five_seconds_after_it_starts() {
        let clock = Clock::new();
        let refresh = loaded(&clock);

        assert_eq!(refresh.next_due(), Some(clock.at(5).instant));
    }

    #[test]
    fn reads_nothing_before_the_cycle_is_due() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);

        assert_eq!(refresh.tick(clock.at(4), Some("a")), []);
    }

    #[test]
    fn reads_the_newest_comments_of_the_task_open_in_the_drawer_each_cycle() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);

        let requests = refresh.tick(clock.at(5), Some("a"));

        let expected = [
            read(2, updated_tasks_since(0)),
            read(3, newest_comments("a")),
        ];
        assert_eq!(requests, expected);
    }

    #[test]
    fn reads_the_tasks_updated_since_the_last_cycle_once_it_succeeded() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        refresh.tick(clock.at(5), None);
        refresh.answered(2, Ok(()), clock.at(6));

        let requests = refresh.tick(clock.at(10), None);

        assert_eq!(requests, [read(3, updated_tasks_since(5))]);
    }

    #[test]
    fn reads_the_whole_board_again_a_minute_after_the_last_time() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        for seconds in (5..60).step_by(5) {
            for request in refresh.tick(clock.at(seconds), None) {
                refresh.answered(request.number, Ok(()), clock.at(seconds));
            }
        }

        let requests = refresh.tick(clock.at(60), None);

        assert_eq!(
            requests
                .iter()
                .map(|request| &request.read)
                .collect::<Vec<_>>(),
            [&Read::Board]
        );
    }

    #[test]
    fn does_not_read_the_board_again_while_a_read_of_it_is_unanswered() {
        let clock = Clock::new();
        let mut refresh = Refresh::new(true, clock.at(0).instant);
        refresh.read_board(clock.at(0));

        let requests = refresh.tick(clock.at(5), Some("a"));

        assert_eq!(requests, [read(2, newest_comments("a"))]);
    }

    #[test]
    fn does_not_read_the_comments_again_while_a_read_of_them_is_unanswered() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        refresh.tick(clock.at(5), Some("a"));
        refresh.answered(2, Ok(()), clock.at(6));

        let requests = refresh.tick(clock.at(10), Some("a"));

        assert_eq!(requests, [read(4, updated_tasks_since(5))]);
    }

    #[test]
    fn ignores_the_answer_of_a_read_of_the_board_replaced_by_a_newer_one() {
        let clock = Clock::new();
        let mut refresh = Refresh::new(true, clock.at(0).instant);
        let replaced = refresh.read_board(clock.at(0));
        refresh.read_board(clock.at(1));

        assert!(!refresh.answered(replaced.number, Ok(()), clock.at(2)));
    }

    #[test]
    fn stops_while_the_window_has_no_focus() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);

        let regained = refresh.focus(false, clock.at(2), Some("a"));

        assert_eq!(regained, []);
        assert_eq!(refresh.next_due(), None);
        assert_eq!(refresh.tick(clock.at(5), Some("a")), []);
    }

    #[test]
    fn reads_the_whole_board_when_the_window_regains_focus() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        refresh.focus(false, clock.at(2), None);

        let regained = refresh.focus(true, clock.at(30), None);

        assert_eq!(regained, [read(2, Read::Board)]);
        assert_eq!(refresh.next_due(), Some(clock.at(35).instant));
    }

    #[test]
    fn reads_the_newest_comments_of_the_open_task_when_the_window_regains_focus() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        refresh.focus(false, clock.at(2), Some("a"));

        let regained = refresh.focus(true, clock.at(30), Some("a"));

        assert_eq!(
            regained,
            [read(2, Read::Board), read(3, newest_comments("a"))]
        );
    }

    #[test]
    fn starts_no_cycle_when_the_window_is_told_focused_again() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);

        assert_eq!(refresh.focus(true, clock.at(2), Some("a")), []);
    }

    #[test]
    fn reads_the_tasks_updated_since_the_last_read_that_succeeded_after_a_failed_cycle() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        refresh.tick(clock.at(5), None);
        refresh.answered(2, Err(&failure()), clock.at(6));

        let requests = refresh.tick(clock.at(10), None);

        assert_eq!(requests, [read(3, updated_tasks_since(0))]);
    }

    #[test]
    fn tells_when_the_board_was_last_read() {
        let clock = Clock::new();
        let refresh = loaded(&clock);

        assert_eq!(refresh.updated_at(), Some(clock.at(1).instant));
    }

    #[test]
    fn is_not_stale_while_its_cycles_succeed() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        refresh.tick(clock.at(5), None);
        refresh.answered(2, Ok(()), clock.at(6));

        assert!(!refresh.is_stale(clock.at(40).instant));
    }

    #[test]
    fn is_stale_thirty_seconds_after_the_last_read_that_succeeded_once_a_cycle_failed() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        refresh.tick(clock.at(5), None);
        refresh.answered(2, Err(&failure()), clock.at(6));

        assert!(!refresh.is_stale(clock.at(30).instant));
        assert!(refresh.is_stale(clock.at(31).instant));
    }

    #[test]
    fn is_fresh_again_once_a_cycle_succeeds() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        refresh.tick(clock.at(5), None);
        refresh.answered(2, Err(&failure()), clock.at(6));
        refresh.tick(clock.at(35), None);
        refresh.answered(3, Ok(()), clock.at(36));

        assert!(!refresh.is_stale(clock.at(37).instant));
        assert_eq!(refresh.updated_at(), Some(clock.at(36).instant));
    }

    #[test]
    fn is_unreachable_once_stale_after_a_cycle_that_could_not_reach_clickup() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        refresh.tick(clock.at(5), None);
        refresh.answered(2, Err(&unreachable()), clock.at(6));

        assert!(!refresh.is_unreachable(clock.at(30).instant));
        assert!(refresh.is_unreachable(clock.at(31).instant));
    }

    #[test]
    fn is_not_unreachable_when_a_cycle_failed_with_an_answer() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        refresh.tick(clock.at(5), None);
        refresh.answered(2, Err(&failure()), clock.at(6));

        assert!(!refresh.is_unreachable(clock.at(31).instant));
    }

    #[test]
    fn is_reachable_again_once_a_cycle_succeeds() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        refresh.tick(clock.at(5), None);
        refresh.answered(2, Err(&unreachable()), clock.at(6));
        refresh.tick(clock.at(35), None);
        refresh.answered(3, Ok(()), clock.at(36));

        assert!(!refresh.is_unreachable(clock.at(70).instant));
    }

    #[test]
    fn waits_for_the_reset_time_after_a_rate_limited_answer() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        refresh.tick(clock.at(5), None);
        let limited = Error::RateLimited {
            reset_at: Some(wall(42)),
        };

        refresh.answered(2, Err(&limited), clock.at(6));

        assert_eq!(refresh.next_due(), Some(clock.at(42).instant));
        assert_eq!(refresh.tick(clock.at(41), Some("a")), []);
        assert_eq!(
            refresh.tick(clock.at(42), None),
            [read(3, updated_tasks_since(0))]
        );
    }

    #[test]
    fn waits_a_minute_after_a_rate_limited_answer_without_a_reset_time() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        refresh.tick(clock.at(5), Some("a"));

        refresh.answered(3, Err(&Error::RateLimited { reset_at: None }), clock.at(6));

        assert_eq!(refresh.next_due(), Some(clock.at(66).instant));
    }

    #[test]
    fn reads_the_whole_board_once_the_reset_time_passed_when_the_window_regains_focus() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        refresh.tick(clock.at(5), None);
        let limited = Error::RateLimited {
            reset_at: Some(wall(42)),
        };
        refresh.answered(2, Err(&limited), clock.at(6));
        refresh.focus(false, clock.at(7), None);

        let regained = refresh.focus(true, clock.at(20), None);

        assert_eq!(regained, []);
        assert_eq!(refresh.tick(clock.at(42), None), [read(3, Read::Board)]);
    }

    #[test]
    fn ignores_for_a_task_the_answer_of_a_read_asked_before_its_local_move_settled() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        refresh.move_started("a");
        let requests = refresh.tick(clock.at(5), None);
        refresh.move_settled("a");

        assert!(refresh.ignores(requests[0].number, "a"));
    }

    #[test]
    fn ignores_for_a_task_the_answer_of_a_read_asked_before_its_local_move_started() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        let requests = refresh.tick(clock.at(5), None);
        refresh.move_started("a");
        refresh.move_settled("a");

        assert!(refresh.ignores(requests[0].number, "a"));
    }

    #[test]
    fn takes_for_the_other_tasks_the_answer_of_a_read_asked_before_a_local_move_settled() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        refresh.move_started("a");
        let requests = refresh.tick(clock.at(5), None);

        assert!(!refresh.ignores(requests[0].number, "b"));
    }

    #[test]
    fn takes_for_a_task_the_answer_of_a_read_asked_after_its_local_move_settled() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        refresh.move_started("a");
        refresh.move_settled("a");
        let requests = refresh.tick(clock.at(5), None);

        assert!(!refresh.ignores(requests[0].number, "a"));
    }

    #[test]
    fn ignores_for_a_task_moved_twice_the_answers_asked_before_both_moves_settled() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        refresh.move_started("a");
        refresh.move_started("a");
        refresh.move_settled("a");
        let requests = refresh.tick(clock.at(5), None);

        assert!(refresh.ignores(requests[0].number, "a"));
    }

    #[test]
    fn still_ignores_for_a_task_the_answer_taken_in_after_its_local_move_settled() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        let requests = refresh.tick(clock.at(5), None);
        refresh.move_started("a");
        refresh.move_settled("a");

        refresh.answered(requests[0].number, Ok(()), clock.at(6));

        assert!(refresh.ignores(requests[0].number, "a"));
    }

    #[test]
    fn reads_the_whole_board_of_a_failed_first_load_again_only_a_minute_later() {
        let clock = Clock::new();
        let mut refresh = Refresh::new(true, clock.at(0).instant);
        let first = refresh.read_board(clock.at(0));
        refresh.answered(first.number, Err(&failure()), clock.at(1));

        assert_eq!(refresh.tick(clock.at(5), None), []);
        assert_eq!(refresh.tick(clock.at(60), None), [read(2, Read::Board)]);
    }
}
