//! The Refresh of a board (ADR 0003, ADR 0004): what to read from ClickUp, and when, so that a
//! Remote change shows without the user asking.
//!
//! While the stream of Change notices is up, each notice reads again what it names: the newest
//! Comments of the Task open in the drawer at once; a Task a few hundred milliseconds later,
//! together with the other notices that arrive meanwhile, so that the several notices ClickUp
//! sends for one change read it once: the Task on the board alone, or the Tasks of the List
//! updated since the last read for a Task the board does not have. The whole board is read when the stream comes up, when the window regains focus and
//! every 5 minutes, as a notice can be lost. While the stream is down, the cycle of ADR 0003
//! runs: every 5 seconds the Tasks of the List updated since the last read and the newest
//! Comments of the Task open in the drawer; every minute, and when the window regains focus, the
//! whole board. The cycles stop while the window has no focus, and every read waits for the
//! reset time after a rate-limited answer.
//!
//! A pure state, fed with clock ticks, focus, the state of the stream, notices and answers: the
//! Board entity runs the reads it asks for and tells it how they went.

use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant, SystemTime};

use clickup::{ChangeKind, ChangeNotice, Error};

/// How often the Tasks updated since the last read, and the newest Comments, are read.
const CYCLE: Duration = Duration::from_secs(5);
/// How often the whole board is read, which alone shows a Task deleted, archived or moved out of
/// the List.
const BOARD_CYCLE: Duration = Duration::from_secs(60);
/// How often the whole board is read while the stream of Change notices is up, in case a notice
/// was lost.
const STREAMING_BOARD_CYCLE: Duration = Duration::from_secs(5 * 60);
/// How long the notices for Tasks the board does not have are gathered into one read of the
/// Tasks updated, as a busy Workspace sends many for other Lists.
const NOTICE_GROUPING: Duration = Duration::from_millis(300);
/// How far before the last read the Tasks updated since are asked for, so that a clock of
/// ClickUp a little behind this one loses no change. A Task read twice changes nothing.
const DELTA_OVERLAP: Duration = Duration::from_secs(10);
/// How long a rate-limited Refresh waits when ClickUp does not say when the limit resets: the
/// limit counts the requests of a minute.
const RATE_LIMIT_WAIT: Duration = Duration::from_secs(60);
/// How old the last read of the board that succeeded is when the board is told stale, once a
/// cycle failed: several cycles in a row.
const STALE_AFTER: Duration = Duration::from_secs(30);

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
    /// The Task `task_id` of the board, alone.
    Task { task_id: String },
}

/// What the board does at once for a Change notice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reaction {
    /// Runs the read.
    Read(Request),
    /// Takes the Task `task_id` off the board: it was deleted.
    Remove { task_id: String },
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
    /// The last one failed as the Gateway could not be reached.
    Unreachable,
}

/// The notices of Tasks gathered to be read together, a few hundred milliseconds after the
/// first: ClickUp tells one change with several notices, which then read it once.
#[derive(Default)]
struct GatheredNotices {
    /// When they are read.
    due: Option<Instant>,
    /// The Tasks of the board they named, each with whether one said it moved to another List.
    on_board: BTreeMap<String, bool>,
    /// Whether one named a Task the board does not have.
    elsewhere: bool,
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
    /// Whether the stream of Change notices is up, which replaces the 5-second cycle.
    streaming: bool,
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
    /// The number of the read of each Task of the board not answered yet, by its id.
    task_reads: HashMap<String, u64>,
    /// The notices of Tasks gathered since they were last read.
    gathered: GatheredNotices,
    /// The Task whose Comments a notice said changed while the rate limit lasted: its newest
    /// Comments are read once the limit resets, if the drawer still shows it.
    pending_comments: Option<String>,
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
            streaming: false,
            next_cycle: now + CYCLE,
            next_board: now + BOARD_CYCLE,
            limited_until: None,
            read_since: None,
            board_read: None,
            comments_read: None,
            task_reads: HashMap::new(),
            gathered: GatheredNotices::default(),
            pending_comments: None,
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

    /// Whether the board follows the stream of Change notices, so that it shows ClickUp as it is
    /// now: the stream is up and the last read of the board succeeded.
    pub fn is_streaming(&self) -> bool {
        self.streaming && self.board_reads == BoardReads::Succeeding && self.updated_at.is_some()
    }

    /// Whether the board is behind ClickUp: a cycle failed and the last read of the board that
    /// succeeded is old.
    pub fn is_stale(&self, now: Instant) -> bool {
        self.board_reads != BoardReads::Succeeding
            && self
                .updated_at
                .is_some_and(|updated_at| now.saturating_duration_since(updated_at) >= STALE_AFTER)
    }

    /// Whether the board is stale because the last read of the board could not reach the
    /// Gateway.
    pub fn is_unreachable(&self, now: Instant) -> bool {
        self.board_reads == BoardReads::Unreachable && self.is_stale(now)
    }

    /// Asks for the whole board now, in place of a read of the board not answered yet, whose
    /// answer is then ignored.
    pub fn read_board(&mut self, now: Now) -> Request {
        let cycle = if self.streaming {
            STREAMING_BOARD_CYCLE
        } else {
            BOARD_CYCLE
        };
        self.next_board = now.instant + cycle;
        self.ask_board(Read::Board, now)
    }

    /// When the next read is due: the next cycle while the window has the focus, the read of the
    /// notices gathered, never before the rate limit resets.
    pub fn next_due(&self) -> Option<Instant> {
        let cycle = self.focused.then(|| self.next_cycle_at());
        let comments = self.pending_comments.as_ref().and(self.limited_until);
        let due = cycle
            .into_iter()
            .chain(self.grouped_read_at())
            .chain(comments)
            .min()?;
        Some(self.limited_until.map_or(due, |until| due.max(until)))
    }

    /// Takes in that the stream of Change notices is up: the 5-second cycle stops, and the whole
    /// board is read, at once or once the rate limit resets, as notices may have been missed.
    pub fn stream_up(&mut self, now: Now) -> Option<Request> {
        self.streaming = true;
        self.read_board_unless_limited(now)
    }

    /// Takes in that the stream of Change notices dropped: the cycle of ADR 0003 runs again,
    /// with the whole board within the minute.
    pub fn stream_down(&mut self, now: Now) {
        self.streaming = false;
        self.next_cycle = now.instant + CYCLE;
        self.next_board = self.next_board.min(now.instant + BOARD_CYCLE);
    }

    /// Takes in `notice`, about a Task the board has when `on_board`; `open_task` is the Task
    /// whose Comments the drawer shows. Returns what to do at once, if anything: the Tasks of a
    /// notice that names none of the board are read later, together with those of other
    /// notices, as are those of every notice while the rate limit lasts.
    pub fn notice(
        &mut self,
        notice: &ChangeNotice,
        on_board: bool,
        open_task: Option<&str>,
        now: Now,
    ) -> Option<Reaction> {
        let task_id = notice.task_id.as_str();
        let limited = self.is_limited(now.instant);
        match notice.kind {
            ChangeKind::TaskDeleted => on_board.then(|| Reaction::Remove {
                task_id: task_id.to_owned(),
            }),
            ChangeKind::CommentPosted | ChangeKind::CommentChanged => {
                self.comments_notice(task_id, open_task, limited)
            }
            ChangeKind::TaskCreated | ChangeKind::TaskChanged | ChangeKind::TaskMoved => {
                let moved = notice.kind == ChangeKind::TaskMoved;
                self.gather_notice(on_board.then_some((task_id, moved)), now.instant);
                None
            }
        }
    }

    /// Takes in a notice that a Comment of the Task `task_id` changed: its newest Comments are
    /// read when the drawer shows it, at once or once the rate limit resets.
    fn comments_notice(
        &mut self,
        task_id: &str,
        open_task: Option<&str>,
        limited: bool,
    ) -> Option<Reaction> {
        if open_task != Some(task_id) {
            return None;
        }
        if limited {
            self.pending_comments = Some(task_id.to_owned());
            return None;
        }
        Some(Reaction::Read(self.ask_comments(task_id)))
    }

    /// Takes in whether the window has the focus. Regaining it reads the whole board, at once or
    /// once the rate limit resets.
    pub fn focus(&mut self, focused: bool, now: Now) -> Option<Request> {
        let regained = focused && !self.focused;
        self.focused = focused;
        if !regained {
            return None;
        }
        self.next_cycle = now.instant + CYCLE;
        self.read_board_unless_limited(now)
    }

    /// Asks for the whole board now, or, while the rate limit lasts, as soon as it resets.
    fn read_board_unless_limited(&mut self, now: Now) -> Option<Request> {
        if self.is_limited(now.instant) {
            self.next_board = now.instant;
            return None;
        }
        Some(self.read_board(now))
    }

    /// The reads due at `now`, if any: those of the notices taken in while the rate limit
    /// lasted, then those of the cycle, or of the notices gathered; `open_task` is the Task whose
    /// Comments the drawer shows. A read already unanswered is not asked again.
    pub fn tick(&mut self, now: Now, open_task: Option<&str>) -> Vec<Request> {
        if self.is_limited(now.instant) {
            return Vec::new();
        }
        let mut requests: Vec<Request> =
            self.pending_comments_read(open_task).into_iter().collect();
        if self.focused && now.instant >= self.next_cycle_at() {
            requests.extend(self.cycle(now, open_task));
        } else {
            requests.extend(self.grouped_read(now));
        }
        requests
    }

    /// The read of the newest Comments a notice named while the rate limit lasted, if the drawer
    /// still shows their Task.
    fn pending_comments_read(&mut self, open_task: Option<&str>) -> Option<Request> {
        let task_id = self.pending_comments.take()?;
        (open_task == Some(task_id.as_str())).then(|| self.ask_comments(&task_id))
    }

    /// The reads of the cycle due at `now`: while the stream is up the whole board, else the
    /// cycle of ADR 0003.
    fn cycle(&mut self, now: Now, open_task: Option<&str>) -> Vec<Request> {
        if self.streaming {
            return vec![self.read_board(now)];
        }
        self.next_cycle = now.instant + CYCLE;
        let mut requests = Vec::new();
        if self.board_read.is_none() {
            requests.extend(self.board_read_due(now));
        }
        if let Some(task_id) = open_task.filter(|_| self.comments_read.is_none()) {
            requests.push(self.ask_comments(task_id));
        }
        requests
    }

    /// When the next cycle is due, while the window has the focus.
    fn next_cycle_at(&self) -> Instant {
        if self.streaming {
            self.next_board
        } else {
            self.next_cycle
        }
    }

    /// When the notices gathered are due to be read: not while a read of the board is
    /// unanswered, whose answer may make it due at once.
    fn grouped_read_at(&self) -> Option<Instant> {
        self.gathered
            .due
            .filter(|_| self.board_read.is_none() && self.read_since.is_some())
    }

    /// Gathers a notice, of the Task `on_board` with whether it moved to another List, or of a
    /// Task the board does not have, to be read with the other notices that arrive by then.
    /// Nothing is gathered before the board first loads, which reads it whole.
    fn gather_notice(&mut self, on_board: Option<(&str, bool)>, now: Instant) {
        if self.read_since.is_none() {
            return;
        }
        self.gathered.due.get_or_insert(now + NOTICE_GROUPING);
        match on_board {
            Some((task_id, moved)) => {
                *self
                    .gathered
                    .on_board
                    .entry(task_id.to_owned())
                    .or_default() |= moved;
            }
            None => self.gathered.elsewhere = true,
        }
    }

    /// The reads of the notices gathered, if they are due at `now`: each Task of the board read
    /// alone, or, when a notice named a Task the board does not have, the Tasks updated, which
    /// bring every Task that changed in the List, with alone only those that left it.
    fn grouped_read(&mut self, now: Now) -> Vec<Request> {
        if self.grouped_read_at().is_none_or(|due| due > now.instant) {
            return Vec::new();
        }
        let GatheredNotices {
            on_board,
            elsewhere,
            ..
        } = std::mem::take(&mut self.gathered);
        let read_alone = on_board
            .into_iter()
            .filter(|(_, moved)| *moved || !elsewhere);
        let mut requests: Vec<Request> = read_alone
            .map(|(task_id, _)| self.ask_task(&task_id))
            .collect();
        if elsewhere && let Some(read) = self.updated_tasks() {
            requests.push(self.ask_board(read, now));
        }
        requests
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
        let task_reads = self.task_reads.len();
        self.task_reads.retain(|_, read| *read != number);
        let task_read = self.task_reads.len() < task_reads;
        if task_read || self.comments_read.take_if(|read| *read == number).is_some() {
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
        let wait = reset_at.map_or(RATE_LIMIT_WAIT, |reset_at| {
            reset_at.duration_since(now.wall).unwrap_or_default()
        });
        self.limited_until = Some(now.instant + wait);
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

    /// Asks for a read of the board, which reads the Tasks of the notices gathered so far too.
    fn ask_board(&mut self, read: Read, now: Now) -> Request {
        let number = self.number();
        self.board_read = Some(BoardRead {
            number,
            asked_at: now.wall,
        });
        self.gathered = GatheredNotices::default();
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

    /// Asks for the Task `task_id` of the board, in place of a read of it not answered yet.
    fn ask_task(&mut self, task_id: &str) -> Request {
        let number = self.number();
        self.task_reads.insert(task_id.to_owned(), number);
        Request {
            number,
            read: Read::Task {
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
    use clickup::{ChangeKind, ChangeNotice};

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

        /// `millis` milliseconds after the start of a test.
        fn at_ms(&self, millis: u64) -> Now {
            let elapsed = Duration::from_millis(millis);
            Now {
                instant: self.start + elapsed,
                wall: wall(0) + elapsed,
            }
        }
    }

    fn notice(kind: ChangeKind, task_id: &str) -> ChangeNotice {
        ChangeNotice {
            kind,
            task_id: task_id.to_owned(),
        }
    }

    fn task(task_id: &str) -> Read {
        Read::Task {
            task_id: task_id.to_owned(),
        }
    }

    /// A focused Refresh whose board loaded whole at 1, then whose stream came up at 2 and read
    /// the whole board again, answered at 3.
    fn streaming(clock: &Clock) -> Refresh {
        let mut refresh = loaded(clock);
        let up = refresh.stream_up(clock.at(2)).expect("the board is read");
        refresh.answered(up.number, Ok(()), clock.at(3));
        refresh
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

    /// A failure to send a request, as when the Gateway does not answer.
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

        let regained = refresh.focus(false, clock.at(2));

        assert_eq!(regained, None);
        assert_eq!(refresh.next_due(), None);
        assert_eq!(refresh.tick(clock.at(5), Some("a")), []);
    }

    #[test]
    fn reads_the_whole_board_when_the_window_regains_focus() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        refresh.focus(false, clock.at(2));

        let regained = refresh.focus(true, clock.at(30));

        assert_eq!(regained, Some(read(2, Read::Board)));
        assert_eq!(refresh.next_due(), Some(clock.at(35).instant));
    }

    #[test]
    fn starts_no_cycle_when_the_window_is_told_focused_again() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);

        assert_eq!(refresh.focus(true, clock.at(2)), None);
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
    fn is_unreachable_once_stale_after_a_cycle_that_could_not_reach_the_gateway() {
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
        refresh.focus(false, clock.at(7));

        let regained = refresh.focus(true, clock.at(20));

        assert_eq!(regained, None);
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
    fn reads_again_a_task_of_the_board_300_ms_after_a_notice_says_changed() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);

        let reaction = refresh.notice(
            &notice(ChangeKind::TaskChanged, "a"),
            true,
            None,
            clock.at_ms(10_000),
        );

        assert_eq!(reaction, None);
        assert_eq!(refresh.next_due(), Some(clock.at_ms(10_300).instant));
        assert_eq!(refresh.tick(clock.at_ms(10_299), None), []);
        assert_eq!(
            refresh.tick(clock.at_ms(10_300), None),
            [read(3, task("a"))]
        );
    }

    #[test]
    fn reads_again_a_task_of_the_board_a_notice_says_moved() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);

        let reaction = refresh.notice(
            &notice(ChangeKind::TaskMoved, "a"),
            true,
            None,
            clock.at_ms(10_000),
        );

        assert_eq!(reaction, None);
        assert_eq!(
            refresh.tick(clock.at_ms(10_300), None),
            [read(3, task("a"))]
        );
    }

    #[test]
    fn reads_a_task_once_for_a_change_noticed_before_its_move() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);
        refresh.notice(
            &notice(ChangeKind::TaskChanged, "a"),
            true,
            None,
            clock.at_ms(10_000),
        );
        refresh.notice(
            &notice(ChangeKind::TaskMoved, "a"),
            true,
            None,
            clock.at_ms(10_100),
        );

        assert_eq!(
            refresh.tick(clock.at_ms(10_300), None),
            [read(3, task("a"))]
        );
    }

    #[test]
    fn reads_a_task_once_for_a_change_noticed_after_its_move() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);
        refresh.notice(
            &notice(ChangeKind::TaskMoved, "a"),
            true,
            None,
            clock.at_ms(10_000),
        );
        refresh.notice(
            &notice(ChangeKind::TaskChanged, "a"),
            true,
            None,
            clock.at_ms(10_100),
        );

        assert_eq!(
            refresh.tick(clock.at_ms(10_300), None),
            [read(3, task("a"))]
        );
    }

    #[test]
    fn reads_the_newest_comments_for_a_comment_noticed_after_its_task_changed() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);
        let changed = notice(ChangeKind::TaskChanged, "a");
        refresh.notice(&changed, true, Some("a"), clock.at_ms(10_000));

        let reaction = refresh.notice(
            &notice(ChangeKind::CommentPosted, "a"),
            true,
            Some("a"),
            clock.at_ms(10_100),
        );

        assert_eq!(
            reaction,
            Some(Reaction::Read(read(3, newest_comments("a"))))
        );
        assert_eq!(
            refresh.tick(clock.at_ms(10_300), Some("a")),
            [read(4, task("a"))]
        );
    }

    #[test]
    fn reads_the_newest_comments_for_a_comment_noticed_before_its_task_changed() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);

        let reaction = refresh.notice(
            &notice(ChangeKind::CommentPosted, "a"),
            true,
            Some("a"),
            clock.at_ms(10_000),
        );
        let changed = notice(ChangeKind::TaskChanged, "a");
        refresh.notice(&changed, true, Some("a"), clock.at_ms(10_100));

        assert_eq!(
            reaction,
            Some(Reaction::Read(read(3, newest_comments("a"))))
        );
        assert_eq!(
            refresh.tick(clock.at_ms(10_400), Some("a")),
            [read(4, task("a"))]
        );
    }

    #[test]
    fn reads_the_updated_tasks_alone_for_tasks_changed_on_and_off_the_board_together() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);
        let changed_here = notice(ChangeKind::TaskChanged, "a");
        let changed_elsewhere = notice(ChangeKind::TaskChanged, "x");
        refresh.notice(&changed_here, true, None, clock.at_ms(10_000));
        refresh.notice(&changed_elsewhere, false, None, clock.at_ms(10_100));

        assert_eq!(
            refresh.tick(clock.at_ms(10_300), None),
            [read(3, updated_tasks_since(2))]
        );
    }

    #[test]
    fn reads_alone_a_task_moved_off_the_board_with_the_updated_tasks_noticed_together() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);
        let moved_here = notice(ChangeKind::TaskMoved, "a");
        let changed_elsewhere = notice(ChangeKind::TaskChanged, "x");
        refresh.notice(&moved_here, true, None, clock.at_ms(10_000));
        refresh.notice(&changed_elsewhere, false, None, clock.at_ms(10_100));

        assert_eq!(
            refresh.tick(clock.at_ms(10_300), None),
            [read(3, task("a")), read(4, updated_tasks_since(2))]
        );
    }

    #[test]
    fn removes_a_task_of_the_board_a_notice_says_deleted() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);

        let reaction = refresh.notice(
            &notice(ChangeKind::TaskDeleted, "a"),
            true,
            None,
            clock.at(10),
        );

        let expected = Reaction::Remove {
            task_id: "a".to_owned(),
        };
        assert_eq!(reaction, Some(expected));
    }

    #[test]
    fn does_nothing_for_a_deleted_task_the_board_does_not_have() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);

        let reaction = refresh.notice(
            &notice(ChangeKind::TaskDeleted, "z"),
            false,
            None,
            clock.at(10),
        );

        assert_eq!(reaction, None);
        assert_eq!(refresh.tick(clock.at(11), None), []);
    }

    #[test]
    fn reads_the_updated_tasks_300_ms_after_a_notice_for_a_task_not_on_the_board() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);

        let reaction = refresh.notice(
            &notice(ChangeKind::TaskCreated, "n"),
            false,
            None,
            clock.at_ms(10_000),
        );

        assert_eq!(reaction, None);
        assert_eq!(refresh.next_due(), Some(clock.at_ms(10_300).instant));
        assert_eq!(refresh.tick(clock.at_ms(10_299), None), []);
        assert_eq!(
            refresh.tick(clock.at_ms(10_300), None),
            [read(3, updated_tasks_since(2))]
        );
    }

    #[test]
    fn groups_the_notices_for_tasks_not_on_the_board_into_one_read() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);
        let changed = notice(ChangeKind::TaskChanged, "x");
        refresh.notice(&changed, false, None, clock.at_ms(10_000));
        refresh.notice(&changed, false, None, clock.at_ms(10_200));

        let requests = refresh.tick(clock.at_ms(10_300), None);
        refresh.notice(&changed, false, None, clock.at_ms(10_350));

        assert_eq!(requests.len(), 1);
        assert_eq!(refresh.tick(clock.at_ms(10_500), None), []);
    }

    #[test]
    fn reads_the_updated_tasks_of_a_notice_once_the_read_of_the_board_in_flight_answered() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);
        let whole = refresh.focus(false, clock.at(9));
        assert_eq!(whole, None);
        let whole = refresh
            .focus(true, clock.at(10))
            .expect("the board is read");
        refresh.notice(
            &notice(ChangeKind::TaskCreated, "n"),
            false,
            None,
            clock.at(11),
        );

        assert_eq!(refresh.tick(clock.at(12), None), []);
        refresh.answered(whole.number, Ok(()), clock.at(13));

        assert_eq!(refresh.next_due(), Some(clock.at_ms(11_300).instant));
        assert_eq!(
            refresh.tick(clock.at(13), None),
            [read(4, updated_tasks_since(10))]
        );
    }

    #[test]
    fn reads_the_tasks_of_notices_while_the_window_has_no_focus() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);
        refresh.focus(false, clock.at(9));

        refresh.notice(
            &notice(ChangeKind::TaskCreated, "n"),
            false,
            None,
            clock.at(10),
        );

        assert_eq!(refresh.next_due(), Some(clock.at_ms(10_300).instant));
    }

    #[test]
    fn reads_the_newest_comments_of_the_task_open_in_the_drawer_a_notice_names() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);

        let reaction = refresh.notice(
            &notice(ChangeKind::CommentPosted, "a"),
            true,
            Some("a"),
            clock.at(10),
        );

        let expected = Reaction::Read(read(3, newest_comments("a")));
        assert_eq!(reaction, Some(expected));
    }

    #[test]
    fn does_nothing_for_a_comment_of_a_task_not_open_in_the_drawer() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);

        let reaction = refresh.notice(
            &notice(ChangeKind::CommentChanged, "b"),
            true,
            Some("a"),
            clock.at(10),
        );

        assert_eq!(reaction, None);
        assert_eq!(refresh.tick(clock.at(11), Some("a")), []);
    }

    /// A Refresh following the stream whose read of the newest Comments of "a", for a notice at
    /// 10, was answered at 11 that the rate limit resets at 42.
    fn rate_limited_on_comments(clock: &Clock) -> Refresh {
        let mut refresh = streaming(clock);
        let posted = notice(ChangeKind::CommentPosted, "a");
        refresh.notice(&posted, true, Some("a"), clock.at(10));
        let limited = Error::RateLimited {
            reset_at: Some(wall(42)),
        };
        refresh.answered(3, Err(&limited), clock.at(11));
        refresh
    }

    #[test]
    fn reads_the_newest_comments_a_notice_names_once_the_rate_limit_resets() {
        let clock = Clock::new();
        let mut refresh = rate_limited_on_comments(&clock);

        let reaction = refresh.notice(
            &notice(ChangeKind::CommentChanged, "a"),
            true,
            Some("a"),
            clock.at(12),
        );

        assert_eq!(reaction, None);
        assert_eq!(refresh.next_due(), Some(clock.at(42).instant));
        assert_eq!(
            refresh.tick(clock.at(42), Some("a")),
            [read(4, newest_comments("a"))]
        );
    }

    #[test]
    fn forgets_the_comments_noticed_while_rate_limited_once_their_task_is_closed() {
        let clock = Clock::new();
        let mut refresh = rate_limited_on_comments(&clock);
        let changed = notice(ChangeKind::CommentChanged, "a");
        refresh.notice(&changed, true, Some("a"), clock.at(12));

        assert_eq!(refresh.tick(clock.at(42), Some("b")), []);
    }

    #[test]
    fn ignores_the_answer_of_a_read_of_a_task_replaced_by_a_newer_one() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);
        let changed = notice(ChangeKind::TaskChanged, "a");
        refresh.notice(&changed, true, None, clock.at(10));
        refresh.tick(clock.at(11), None);
        refresh.notice(&changed, true, None, clock.at(11));
        refresh.tick(clock.at(12), None);

        assert!(!refresh.answered(3, Ok(()), clock.at(12)));
        assert!(refresh.answered(4, Ok(()), clock.at(12)));
    }

    #[test]
    fn ignores_for_a_task_the_answer_of_its_read_asked_before_its_local_move_settled() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);
        refresh.move_started("a");
        refresh.notice(
            &notice(ChangeKind::TaskChanged, "a"),
            true,
            None,
            clock.at(10),
        );
        refresh.tick(clock.at(11), None);
        refresh.move_settled("a");

        assert!(refresh.ignores(3, "a"));
    }

    #[test]
    fn reads_a_task_a_notice_names_once_the_rate_limit_resets() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);
        let limited = Error::RateLimited {
            reset_at: Some(wall(42)),
        };
        refresh.notice(
            &notice(ChangeKind::TaskChanged, "a"),
            true,
            None,
            clock.at(10),
        );
        refresh.tick(clock.at(11), None);
        refresh.answered(3, Err(&limited), clock.at(11));

        let reaction = refresh.notice(
            &notice(ChangeKind::TaskChanged, "b"),
            true,
            None,
            clock.at(12),
        );

        assert_eq!(reaction, None);
        assert_eq!(refresh.next_due(), Some(clock.at(42).instant));
        assert_eq!(refresh.tick(clock.at(42), None), [read(4, task("b"))]);
    }

    #[test]
    fn reads_the_whole_board_when_the_stream_comes_up() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);

        assert_eq!(refresh.stream_up(clock.at(2)), Some(read(2, Read::Board)));
    }

    #[test]
    fn stops_the_five_second_cycle_while_the_stream_is_up() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);

        assert_eq!(refresh.tick(clock.at(5), Some("a")), []);
        assert_eq!(refresh.tick(clock.at(60), Some("a")), []);
    }

    #[test]
    fn reads_the_whole_board_every_five_minutes_while_the_stream_is_up() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);

        assert_eq!(refresh.next_due(), Some(clock.at(302).instant));
        assert_eq!(
            refresh.tick(clock.at(302), Some("a")),
            [read(3, Read::Board)]
        );
    }

    #[test]
    fn reads_the_whole_board_when_the_window_regains_focus_while_the_stream_is_up() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);
        refresh.focus(false, clock.at(9));

        assert_eq!(
            refresh.focus(true, clock.at(30)),
            Some(read(3, Read::Board))
        );
    }

    #[test]
    fn runs_the_five_second_cycle_again_once_the_stream_drops() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);

        refresh.stream_down(clock.at(10));

        assert_eq!(refresh.next_due(), Some(clock.at(15).instant));
        assert_eq!(
            refresh.tick(clock.at(15), Some("a")),
            [
                read(3, updated_tasks_since(2)),
                read(4, newest_comments("a"))
            ]
        );
    }

    #[test]
    fn reads_the_whole_board_within_a_minute_once_the_stream_drops() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);
        refresh.stream_down(clock.at(10));
        for seconds in (15..70).step_by(5) {
            for request in refresh.tick(clock.at(seconds), None) {
                refresh.answered(request.number, Ok(()), clock.at(seconds));
            }
        }

        let requests = refresh.tick(clock.at(70), None);

        assert_eq!(
            requests
                .iter()
                .map(|request| &request.read)
                .collect::<Vec<_>>(),
            [&Read::Board]
        );
    }

    #[test]
    fn leaves_the_five_second_cycle_once_the_stream_is_back() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);
        refresh.stream_down(clock.at(10));
        let back = refresh.stream_up(clock.at(12)).expect("the board is read");
        refresh.answered(back.number, Ok(()), clock.at(13));

        assert_eq!(refresh.tick(clock.at(15), Some("a")), []);
        assert_eq!(refresh.next_due(), Some(clock.at(312).instant));
    }

    #[test]
    fn reads_the_whole_board_once_the_reset_time_passed_when_the_stream_comes_up() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        refresh.tick(clock.at(5), None);
        let limited = Error::RateLimited {
            reset_at: Some(wall(42)),
        };
        refresh.answered(2, Err(&limited), clock.at(6));

        assert_eq!(refresh.stream_up(clock.at(10)), None);
        assert_eq!(refresh.tick(clock.at(42), None), [read(3, Read::Board)]);
    }

    #[test]
    fn is_streaming_while_the_stream_is_up_and_the_board_read() {
        let clock = Clock::new();
        let refresh = streaming(&clock);

        assert!(refresh.is_streaming());
    }

    #[test]
    fn is_not_streaming_once_the_stream_drops() {
        let clock = Clock::new();
        let mut refresh = streaming(&clock);

        refresh.stream_down(clock.at(10));

        assert!(!refresh.is_streaming());
    }

    #[test]
    fn is_not_streaming_while_the_reads_of_the_board_fail() {
        let clock = Clock::new();
        let mut refresh = loaded(&clock);
        let up = refresh.stream_up(clock.at(2)).expect("the board is read");

        refresh.answered(up.number, Err(&failure()), clock.at(3));

        assert!(!refresh.is_streaming());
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
