//! The watch for Notifications (ADR 0010): what it reads next, which Comments are new, and
//! which of them give a Notification. Each minute, each Workspace of the Session is asked for its
//! Tasks updated since its last cycle, then the newest Comments of each of those Tasks are read.
//!
//! No gpui and no network: the Session hands in the clock and the background budget, sends the
//! reads this module hands out, and feeds the answers back.

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, SystemTime};

use clickup::{
    Comment, Error, NewestComments, User, WorkspaceOverview, WorkspaceTask, WorkspaceTasksPage,
};

use super::background_budget::{BackgroundBudget, BackgroundWork, Slot};
use super::notification::{Notification, NotificationKind, WatchedTask};
use super::selection::SelectedList;

/// How often each Workspace is asked for its Tasks updated since the last cycle.
const CYCLE: Duration = Duration::from_secs(60);
/// How far before the start of a cycle the next one asks from, so that a clock of this computer
/// a little ahead of ClickUp's loses no Task. What the overlap brings again is told apart by the
/// identifiers of the Comments.
const OVERLAP: Duration = Duration::from_secs(30);

/// A read the watch asks ClickUp for, one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchRead {
    /// The page `page` of the Tasks of the Workspace `workspace_id` updated after `since`.
    UpdatedTasks {
        workspace_id: String,
        since: SystemTime,
        page: u32,
    },
    /// The newest top-level Comments of `task`, of the Workspace `workspace_id`.
    NewestComments {
        workspace_id: String,
        task: WatchedTask,
    },
}

impl WatchRead {
    fn workspace_id(&self) -> &str {
        match self {
            Self::UpdatedTasks { workspace_id, .. } | Self::NewestComments { workspace_id, .. } => {
                workspace_id
            }
        }
    }
}

/// What ClickUp answered to a [`WatchRead`].
pub enum WatchReply {
    UpdatedTasks(WorkspaceTasksPage),
    NewestComments(NewestComments),
}

/// What the Session does next for the watch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Sends this read now: the background budget has noted it.
    Send(WatchRead),
    /// Comes back once this wait is over: for room in the background budget, or for the next
    /// cycle.
    Wait(Duration),
    /// Nothing to do until a read in flight is answered.
    Idle,
}

/// The watch of every Workspace of the Session, for the Authorized User.
pub struct Watch {
    user: User,
    workspaces: Vec<WorkspaceWatch>,
    /// The reads waiting for room in the background budget, the oldest first. None is dropped.
    queue: VecDeque<WatchRead>,
    /// The Comments already read that are recent enough to count as new, by identifier, with
    /// their date: a Comment never gives two Notifications.
    seen: HashMap<String, SystemTime>,
    /// Whether Notifications are switched on in the Preferences: while they are off, no read
    /// goes out.
    switched_on: bool,
}

/// Where the watch of one Workspace stands.
struct WorkspaceWatch {
    id: String,
    /// The names of its Spaces by identifier, for the path of a Task.
    space_names: HashMap<String, String>,
    /// The instant the next cycle asks from: a Comment is new when it was written after it.
    since: SystemTime,
    /// When the next cycle is due.
    next_cycle_at: SystemTime,
    /// The cycle under way, if any.
    cycle: Option<Cycle>,
}

/// A cycle under way: until all its reads are answered, the next one waits.
struct Cycle {
    started_at: SystemTime,
    /// The reads of the cycle not answered yet, queued or in flight.
    outstanding: usize,
    /// Whether a read of the cycle failed: the next cycle then asks from the same instant.
    failed: bool,
}

impl Watch {
    /// A watch for `user`, of no Workspace yet.
    pub fn new(user: User) -> Self {
        Self {
            user,
            workspaces: Vec::new(),
            queue: VecDeque::new(),
            seen: HashMap::new(),
            switched_on: true,
        }
    }

    /// Whether Notifications are switched on, as the watch was last told.
    pub fn is_switched_on(&self) -> bool {
        self.switched_on
    }

    /// Stops the watch while Notifications are switched off: no read goes out, the reads
    /// waiting are dropped, and the answers of those in flight give nothing.
    pub fn switch_off(&mut self) {
        self.switched_on = false;
        self.queue.clear();
        for watched in &mut self.workspaces {
            watched.cycle = None;
        }
    }

    /// Carries the watch on from `now` once Notifications are switched on again: each Workspace
    /// is asked a minute later for what changed since `now`, so that nothing written while they
    /// were off gives a Notification.
    pub fn switch_on(&mut self, now: SystemTime) {
        if self.switched_on {
            return;
        }
        self.switched_on = true;
        for watched in &mut self.workspaces {
            watched.since = now;
            watched.next_cycle_at = now + CYCLE;
        }
        self.forget_old_comments();
    }

    /// Watches the Workspaces `workspaces`, at `now`: a Workspace already watched carries on,
    /// a new one is watched from `now`, and one no longer listed is dropped with its reads.
    pub fn follow_workspaces(&mut self, workspaces: &[WorkspaceOverview], now: SystemTime) {
        let mut followed: Vec<WorkspaceWatch> = workspaces
            .iter()
            .map(|overview| {
                let id = &overview.workspace.id;
                let space_names = overview
                    .spaces
                    .iter()
                    .flatten()
                    .map(|space| (space.id.clone(), space.name.clone()))
                    .collect();
                match self.workspaces.iter().position(|watched| watched.id == *id) {
                    Some(index) => WorkspaceWatch {
                        space_names,
                        ..self.workspaces.swap_remove(index)
                    },
                    None => WorkspaceWatch {
                        id: id.clone(),
                        space_names,
                        since: now,
                        next_cycle_at: now + CYCLE,
                        cycle: None,
                    },
                }
            })
            .collect();
        std::mem::swap(&mut self.workspaces, &mut followed);
        let watched = &self.workspaces;
        self.queue
            .retain(|read| watched.iter().any(|ws| ws.id == read.workspace_id()));
    }

    /// What to do at `now`: starts the cycles due, then sends the oldest read waiting as soon
    /// as `budget` has room for it.
    pub fn next_step(&mut self, budget: &mut BackgroundBudget, now: SystemTime) -> Step {
        if !self.switched_on {
            return Step::Idle;
        }
        self.start_due_cycles(now);
        if !self.queue.is_empty() {
            match budget.slot(BackgroundWork::WatchRead, now) {
                Slot::Now => {
                    budget.spend(BackgroundWork::WatchRead, now);
                    if let Some(read) = self.queue.pop_front() {
                        return Step::Send(read);
                    }
                }
                Slot::Wait(wait) => return Step::Wait(wait),
                // Only the walk through the Tasks gives way to the content of the Spaces.
                Slot::Yield => {}
            }
        }
        self.until_next_cycle(now).map_or(Step::Idle, Step::Wait)
    }

    /// Takes in what ClickUp answered to `read` at `now`, and gives the Notifications it
    /// brings. A rate limit holds the background in `budget` and puts the read back first in
    /// line; any other failure leaves it, and the next cycle asks again from the same instant.
    pub fn take_answer(
        &mut self,
        read: WatchRead,
        answer: Result<WatchReply, Error>,
        budget: &mut BackgroundBudget,
        now: SystemTime,
    ) -> Vec<Notification> {
        let Some(index) = self.cycle_index(read.workspace_id()) else {
            return Vec::new();
        };
        let notifications = match answer {
            Err(Error::RateLimited { reset_at }) => {
                budget.rate_limited(reset_at, now);
                self.queue.push_front(read);
                return Vec::new();
            }
            Err(_) => {
                if let Some(cycle) = &mut self.workspaces[index].cycle {
                    cycle.failed = true;
                }
                Vec::new()
            }
            Ok(WatchReply::UpdatedTasks(page)) => {
                self.queue_comment_reads(index, &read, page);
                Vec::new()
            }
            Ok(WatchReply::NewestComments(newest)) => match read {
                WatchRead::NewestComments { task, .. } => {
                    self.new_notifications(index, &task, newest.comments)
                }
                WatchRead::UpdatedTasks { .. } => Vec::new(),
            },
        };
        self.finish_read(index);
        notifications
    }

    /// Starts the cycle of each Workspace that is due at `now` and has none under way.
    fn start_due_cycles(&mut self, now: SystemTime) {
        for watched in &mut self.workspaces {
            if watched.cycle.is_some() || watched.next_cycle_at > now {
                continue;
            }
            watched.cycle = Some(Cycle {
                started_at: now,
                outstanding: 1,
                failed: false,
            });
            watched.next_cycle_at = now + CYCLE;
            self.queue.push_back(WatchRead::UpdatedTasks {
                workspace_id: watched.id.clone(),
                since: watched.since,
                page: 0,
            });
        }
    }

    /// How long until the next cycle is due, unless every Workspace has one under way.
    fn until_next_cycle(&self, now: SystemTime) -> Option<Duration> {
        self.workspaces
            .iter()
            .filter(|watched| watched.cycle.is_none())
            .map(|watched| {
                watched
                    .next_cycle_at
                    .duration_since(now)
                    .unwrap_or_default()
            })
            .min()
    }

    /// The Workspace `workspace_id` among those watched, while it has a cycle under way.
    fn cycle_index(&self, workspace_id: &str) -> Option<usize> {
        self.workspaces
            .iter()
            .position(|watched| watched.id == workspace_id && watched.cycle.is_some())
    }

    /// Queues the reads of the newest Comments of the Tasks of `page`, and of the next page
    /// when there is one.
    fn queue_comment_reads(&mut self, index: usize, read: &WatchRead, page: WorkspaceTasksPage) {
        let watched = &self.workspaces[index];
        let mut reads: Vec<WatchRead> = page
            .tasks
            .iter()
            .map(|task| WatchRead::NewestComments {
                workspace_id: watched.id.clone(),
                task: watched_task(task, &watched.space_names),
            })
            .collect();
        if !page.is_last
            && let WatchRead::UpdatedTasks {
                since,
                page: number,
                ..
            } = read
        {
            reads.push(WatchRead::UpdatedTasks {
                workspace_id: watched.id.clone(),
                since: *since,
                page: number + 1,
            });
        }
        if let Some(cycle) = &mut self.workspaces[index].cycle {
            cycle.outstanding += reads.len();
        }
        self.queue.extend(reads);
    }

    /// The Notifications the Comments of `task` give: those written since the Workspace was last
    /// read, not seen before, that concern the Authorized User.
    fn new_notifications(
        &mut self,
        index: usize,
        task: &WatchedTask,
        comments: Vec<Comment>,
    ) -> Vec<Notification> {
        let watched = &self.workspaces[index];
        let mut notifications = Vec::new();
        for comment in comments {
            // An edited Comment keeps the date it was written: it is not new.
            let Some(date) = comment.date.filter(|date| *date > watched.since) else {
                continue;
            };
            if self.seen.insert(comment.id.clone(), date).is_some() {
                continue;
            }
            if let Some(kind) = classify(&comment, &self.user) {
                notifications.push(Notification {
                    kind,
                    workspace_id: watched.id.clone(),
                    task: task.clone(),
                    comment_id: comment.id,
                    author: comment.author,
                    text: comment.text,
                });
            }
        }
        notifications
    }

    /// Notes that a read of the cycle of the Workspace at `index` was answered, which ends the
    /// cycle once it was the last one.
    fn finish_read(&mut self, index: usize) {
        let watched = &mut self.workspaces[index];
        let Some(cycle) = &mut watched.cycle else {
            return;
        };
        cycle.outstanding = cycle.outstanding.saturating_sub(1);
        if cycle.outstanding > 0 {
            return;
        }
        if !cycle.failed {
            let from = cycle
                .started_at
                .checked_sub(OVERLAP)
                .unwrap_or(cycle.started_at);
            watched.since = watched.since.max(from);
        }
        watched.cycle = None;
        self.forget_old_comments();
    }

    /// Forgets the Comments too old to count as new in any Workspace.
    fn forget_old_comments(&mut self) {
        let Some(oldest) = self.workspaces.iter().map(|watched| watched.since).min() else {
            return;
        };
        self.seen.retain(|_, date| *date > oldest);
    }
}

/// Whether `notification` shows as a desktop notification, while `task_in_sight` is the Task
/// open in the focused window, if any.
/// The Comment of a Task the user is looking at is no news to them.
pub fn shows_on_desktop(notification: &Notification, task_in_sight: Option<&str>) -> bool {
    task_in_sight != Some(notification.task.id.as_str())
}

/// The kind of Notification `comment` gives `user`, if any. Their own Comments give none.
fn classify(comment: &Comment, user: &User) -> Option<NotificationKind> {
    if comment.author.id == user.id {
        return None;
    }
    comment
        .mentions
        .iter()
        .any(|mention| mention.names(user))
        .then_some(NotificationKind::Mentioned)
}

/// `task` as the watch reads it, with the path of its List; `space_names` names its Space.
fn watched_task(task: &WorkspaceTask, space_names: &HashMap<String, String>) -> WatchedTask {
    WatchedTask {
        id: task.id.clone(),
        name: task.name.clone(),
        list: SelectedList {
            list: task.list.clone(),
            space_name: space_names.get(&task.space_id).cloned().unwrap_or_default(),
            folder_name: task.folder.as_ref().map(|folder| folder.name.clone()),
        },
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use clickup::{
        Comment, Error, List, Mention, Mentioned, NewestComments, Space, Status, StatusKind, User,
        Workspace, WorkspaceOverview, WorkspaceTask, WorkspaceTasksPage,
    };

    use super::{Step, Watch, WatchRead, WatchReply, shows_on_desktop};
    use crate::session::background_budget::{BackgroundBudget, BackgroundWork};
    use crate::session::notification::{Notification, WatchedTask};
    use crate::session::selection::SelectedList;

    /// The instant `secs` seconds after the Unix epoch.
    fn at(secs: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(secs)
    }

    fn user(id: &str, username: &str) -> User {
        User {
            id: id.to_owned(),
            username: username.to_owned(),
            initials: None,
            color: None,
            avatar_url: None,
        }
    }

    /// The Authorized User.
    fn me() -> User {
        user("1", "John Doe")
    }

    fn workspace(id: &str) -> WorkspaceOverview {
        WorkspaceOverview {
            workspace: Workspace {
                id: id.to_owned(),
                name: format!("Workspace {id}"),
                color: None,
                avatar_url: None,
            },
            spaces: Ok(vec![Space {
                id: "700".to_owned(),
                name: "Product".to_owned(),
                private: false,
                color: None,
                avatar_url: None,
            }]),
        }
    }

    /// A watch of the Workspaces `ids`, started at `secs` seconds.
    fn watching(ids: &[&str], secs: u64) -> Watch {
        let mut watch = Watch::new(me());
        let workspaces: Vec<_> = ids.iter().map(|id| workspace(id)).collect();
        watch.follow_workspaces(&workspaces, at(secs));
        watch
    }

    /// The reads the watch sends at `secs` seconds, as far as `budget` has room.
    fn sent(watch: &mut Watch, budget: &mut BackgroundBudget, secs: u64) -> Vec<WatchRead> {
        let mut reads = Vec::new();
        while let Step::Send(read) = watch.next_step(budget, at(secs)) {
            reads.push(read);
        }
        reads
    }

    fn updated_tasks(workspace_id: &str, since: u64, page: u32) -> WatchRead {
        WatchRead::UpdatedTasks {
            workspace_id: workspace_id.to_owned(),
            since: at(since),
            page,
        }
    }

    #[test]
    fn each_workspace_is_asked_a_minute_later_for_its_tasks_updated_since_the_watch_started() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333", "444"], 0);

        let reads = sent(&mut watch, &mut budget, 60);

        assert_eq!(
            reads,
            vec![updated_tasks("333", 0, 0), updated_tasks("444", 0, 0)]
        );
    }

    fn sam() -> User {
        user("2", "Sam")
    }

    fn task(id: &str) -> WorkspaceTask {
        WorkspaceTask {
            id: id.to_owned(),
            custom_id: None,
            name: format!("Task {id}"),
            status: Status {
                name: "to do".to_owned(),
                color: None,
                kind: StatusKind::Open,
            },
            list: List {
                id: "900".to_owned(),
                name: "Sprint 14".to_owned(),
                color: None,
            },
            folder: None,
            space_id: "700".to_owned(),
            updated_at: None,
        }
    }

    fn watched(id: &str) -> WatchedTask {
        WatchedTask {
            id: id.to_owned(),
            name: format!("Task {id}"),
            list: SelectedList {
                list: List {
                    id: "900".to_owned(),
                    name: "Sprint 14".to_owned(),
                    color: None,
                },
                space_name: "Product".to_owned(),
                folder_name: None,
            },
        }
    }

    fn newest_comments(workspace_id: &str, task_id: &str) -> WatchRead {
        WatchRead::NewestComments {
            workspace_id: workspace_id.to_owned(),
            task: watched(task_id),
        }
    }

    fn page(task_ids: &[&str], is_last: bool) -> Result<WatchReply, Error> {
        Ok(WatchReply::UpdatedTasks(WorkspaceTasksPage {
            tasks: task_ids.iter().map(|id| task(id)).collect(),
            archived_task_ids: Vec::new(),
            is_last,
        }))
    }

    /// A Comment `id` by `author`, written at `secs` seconds, that Mentions `mentioned`.
    fn comment(id: &str, author: User, secs: u64, mentioned: &[User]) -> Comment {
        Comment {
            id: id.to_owned(),
            author,
            date: Some(at(secs)),
            text: "Can you look?".to_owned(),
            images: Vec::new(),
            reply_count: 0,
            mentions: mentioned
                .iter()
                .map(|user| Mention {
                    mentioned: Mentioned::User(user.id.clone()),
                    name: user.username.clone(),
                    range: 0..0,
                })
                .collect(),
            assignment: None,
        }
    }

    fn comments(comments: Vec<Comment>) -> Result<WatchReply, Error> {
        Ok(WatchReply::NewestComments(NewestComments {
            comments,
            older: None,
        }))
    }

    fn ids(notifications: &[Notification]) -> Vec<&str> {
        notifications
            .iter()
            .map(|notification| notification.comment_id.as_str())
            .collect()
    }

    /// Runs the cycle due at `secs` seconds of the Workspace "333", whose Task "t1" was updated
    /// with `newest` as its Comments, and gives the Notifications they bring.
    fn cycle_with(
        watch: &mut Watch,
        budget: &mut BackgroundBudget,
        secs: u64,
        newest: Vec<Comment>,
    ) -> Vec<Notification> {
        let reads = sent(watch, budget, secs);
        let mut notifications = Vec::new();
        for read in reads {
            notifications.extend(watch.take_answer(read, page(&["t1"], true), budget, at(secs)));
        }
        for read in sent(watch, budget, secs) {
            notifications.extend(watch.take_answer(
                read,
                comments(newest.clone()),
                budget,
                at(secs),
            ));
        }
        notifications
    }

    #[test]
    fn no_workspace_is_asked_before_a_minute_has_passed() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);

        let step = watch.next_step(&mut budget, at(30));

        assert_eq!(step, Step::Wait(Duration::from_secs(30)));
    }

    #[test]
    fn the_newest_comments_of_each_updated_task_are_read_then_the_next_page() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);
        let first = sent(&mut watch, &mut budget, 60).remove(0);

        watch.take_answer(first, page(&["t1", "t2"], false), &mut budget, at(61));

        assert_eq!(
            sent(&mut watch, &mut budget, 61),
            vec![
                newest_comments("333", "t1"),
                newest_comments("333", "t2"),
                updated_tasks("333", 0, 1),
            ]
        );
    }

    #[test]
    fn the_next_cycle_asks_from_shortly_before_the_last_one_started() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);
        cycle_with(&mut watch, &mut budget, 60, Vec::new());

        let reads = sent(&mut watch, &mut budget, 120);

        assert_eq!(reads, vec![updated_tasks("333", 30, 0)]);
    }

    #[test]
    fn a_new_comment_mentioning_the_authorized_user_gives_a_notification() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);

        let notifications = cycle_with(
            &mut watch,
            &mut budget,
            60,
            vec![comment("c1", sam(), 50, &[me()])],
        );

        assert_eq!(ids(&notifications), vec!["c1"]);
    }

    #[test]
    fn a_comment_read_again_in_the_next_cycle_gives_no_second_notification() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);
        let mention = comment("c1", sam(), 50, &[me()]);
        cycle_with(&mut watch, &mut budget, 60, vec![mention.clone()]);

        let notifications = cycle_with(&mut watch, &mut budget, 120, vec![mention]);

        assert!(notifications.is_empty());
    }

    #[test]
    fn a_comment_written_by_the_authorized_user_gives_none() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);

        let notifications = cycle_with(
            &mut watch,
            &mut budget,
            60,
            vec![comment("c1", me(), 50, &[me()])],
        );

        assert!(notifications.is_empty());
    }

    #[test]
    fn a_comment_written_before_the_watch_and_edited_since_gives_none() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 100);

        let notifications = cycle_with(
            &mut watch,
            &mut budget,
            160,
            vec![comment("c1", sam(), 40, &[me()])],
        );

        assert!(notifications.is_empty());
    }

    #[test]
    fn a_comment_mentioning_someone_else_gives_none() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);

        let notifications = cycle_with(
            &mut watch,
            &mut budget,
            60,
            vec![comment("c1", sam(), 50, &[user("3", "Alex")])],
        );

        assert!(notifications.is_empty());
    }

    #[test]
    fn under_a_burst_the_reads_wait_for_room_in_the_background_budget() {
        let mut budget = BackgroundBudget::default();
        for _ in 0..40 {
            budget.spend(BackgroundWork::TaskPage, at(50));
        }
        let mut watch = watching(&["333"], 0);

        let step = watch.next_step(&mut budget, at(60));

        assert_eq!(step, Step::Wait(Duration::from_secs(50)));
    }

    #[test]
    fn no_read_is_dropped_under_a_burst() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);
        let first = sent(&mut watch, &mut budget, 60).remove(0);
        let task_ids: Vec<String> = (0..50).map(|n| format!("t{n}")).collect();
        let task_ids: Vec<&str> = task_ids.iter().map(String::as_str).collect();
        watch.take_answer(first, page(&task_ids, true), &mut budget, at(60));

        let mut reads = sent(&mut watch, &mut budget, 60);
        reads.extend(sent(&mut watch, &mut budget, 120));

        // 50 reads of Comments after the page, 40 reads a minute at most: the 11 the first
        // minute leaves no room for go the next one.
        assert_eq!(reads.len(), 50);
    }

    #[test]
    fn a_rate_limited_read_is_sent_again_once_the_limit_resets() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);
        let first = sent(&mut watch, &mut budget, 60).remove(0);

        watch.take_answer(
            first,
            Err(Error::RateLimited {
                reset_at: Some(at(90)),
            }),
            &mut budget,
            at(61),
        );

        assert_eq!(
            watch.next_step(&mut budget, at(61)),
            Step::Wait(Duration::from_secs(29))
        );
        assert_eq!(
            sent(&mut watch, &mut budget, 90),
            vec![updated_tasks("333", 0, 0)]
        );
    }

    #[test]
    fn a_cycle_that_failed_is_asked_again_from_the_same_instant() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);
        let first = sent(&mut watch, &mut budget, 60).remove(0);
        let failed = Error::Api {
            status: 502,
            message: None,
            code: None,
        };
        watch.take_answer(first, Err(failed), &mut budget, at(61));

        let reads = sent(&mut watch, &mut budget, 120);

        assert_eq!(reads, vec![updated_tasks("333", 0, 0)]);
    }

    #[test]
    fn no_read_goes_out_while_notifications_are_switched_off() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);
        watch.switch_off();

        let step = watch.next_step(&mut budget, at(60));

        assert_eq!(step, Step::Idle);
    }

    #[test]
    fn a_comment_read_once_notifications_are_switched_off_gives_none() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);
        let first = sent(&mut watch, &mut budget, 60).remove(0);
        watch.take_answer(first, page(&["t1"], true), &mut budget, at(60));
        let read = sent(&mut watch, &mut budget, 60).remove(0);
        watch.switch_off();

        let notifications = watch.take_answer(
            read,
            comments(vec![comment("c1", sam(), 50, &[me()])]),
            &mut budget,
            at(61),
        );

        assert!(notifications.is_empty());
    }

    #[test]
    fn switched_on_again_the_watch_asks_a_minute_later_from_then() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);
        watch.switch_off();
        watch.switch_on(at(100));

        let reads = sent(&mut watch, &mut budget, 160);

        assert_eq!(reads, vec![updated_tasks("333", 100, 0)]);
    }

    #[test]
    fn switched_on_again_a_comment_written_while_off_gives_none() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);
        watch.switch_off();
        watch.switch_on(at(100));

        let notifications = cycle_with(
            &mut watch,
            &mut budget,
            160,
            vec![comment("c1", sam(), 50, &[me()])],
        );

        assert!(notifications.is_empty());
    }

    #[test]
    fn switched_on_again_a_comment_written_since_gives_a_notification() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);
        watch.switch_off();
        watch.switch_on(at(100));

        let notifications = cycle_with(
            &mut watch,
            &mut budget,
            160,
            vec![comment("c1", sam(), 120, &[me()])],
        );

        assert_eq!(ids(&notifications), vec!["c1"]);
    }

    /// The Notification of a Comment Mentioning the Authorized User on the Task "t1".
    fn mention_on_t1() -> Notification {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);
        cycle_with(
            &mut watch,
            &mut budget,
            60,
            vec![comment("c1", sam(), 50, &[me()])],
        )
        .remove(0)
    }

    #[test]
    fn a_notification_of_the_task_open_in_the_focused_window_stays_off_the_desktop() {
        let notification = mention_on_t1();

        assert!(!shows_on_desktop(&notification, Some("t1")));
    }

    #[test]
    fn a_notification_of_another_task_than_the_one_in_sight_shows_on_the_desktop() {
        let notification = mention_on_t1();

        assert!(shows_on_desktop(&notification, Some("t2")));
    }

    #[test]
    fn a_notification_shows_on_the_desktop_while_no_task_is_in_sight() {
        let notification = mention_on_t1();

        assert!(shows_on_desktop(&notification, None));
    }

    #[test]
    fn a_cycle_still_reading_holds_the_next_one_back() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);
        sent(&mut watch, &mut budget, 60);

        let step = watch.next_step(&mut budget, at(130));

        assert_eq!(step, Step::Idle);
    }
}
