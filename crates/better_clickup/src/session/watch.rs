//! The watch for Notifications (ADR 0010): what it reads next, which Comments are new, and
//! which of them give a Notification. Each minute, each Workspace of the Session is asked for its
//! Tasks updated since its last cycle, then the newest Comments of each of those Tasks are read.
//! A reply does not move its Task, so every other cycle the newest Comments of the followed
//! Tasks are read too, those the Authorized User commented on or was Mentioned in over the last
//! 7 days, and then the replies of each of their threads whose reply count grew.
//!
//! No gpui and no network: the Session hands in the clock and the background budget, sends the
//! reads this module hands out, and feeds the answers back.

use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use clickup::{
    Comment, Error, NewestComments, User, UserGroup, WorkspaceOverview, WorkspaceTask,
    WorkspaceTasksPage,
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
/// How often the newest Comments of the followed Tasks are read.
const FOLLOW_ROUND: Duration = Duration::from_secs(2 * 60);
/// How long a Task stays followed after the Authorized User last commented on it or was
/// Mentioned in it.
const FOLLOWED_FOR: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// How far back the first cycle of a launch reads at most, from when the Workspace was last
/// watched.
const CATCH_UP_AT_MOST: Duration = Duration::from_secs(24 * 60 * 60);
/// How many Notifications caught up at launch show one by one at most; more show as one summary.
const CAUGHT_UP_ONE_BY_ONE: usize = 3;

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
    /// The replies in the thread of the Comment `comment_id` of `task`, which counted
    /// `reply_count` of them; `under_mine` tells whether the Authorized User wrote that
    /// Comment.
    Replies {
        workspace_id: String,
        task: Box<WatchedTask>,
        comment_id: String,
        reply_count: u32,
        under_mine: bool,
    },
}

impl WatchRead {
    fn workspace_id(&self) -> &str {
        match self {
            Self::UpdatedTasks { workspace_id, .. }
            | Self::NewestComments { workspace_id, .. }
            | Self::Replies { workspace_id, .. } => workspace_id,
        }
    }
}

/// What ClickUp answered to a [`WatchRead`].
pub enum WatchReply {
    UpdatedTasks(WorkspaceTasksPage),
    NewestComments(NewestComments),
    Replies(Vec<Comment>),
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

/// The Notifications the first cycle of a launch found, written while the app was closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaughtUp {
    pub notifications: Vec<Notification>,
}

impl CaughtUp {
    /// Whether they show as one summary desktop notification rather than one by one, since
    /// there are too many of them.
    pub fn shows_as_summary(&self) -> bool {
        self.notifications.len() > CAUGHT_UP_ONE_BY_ONE
    }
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
    /// The User groups the Authorized User belongs to, by Workspace, as far as they are read.
    user_groups: HashMap<String, Rc<[UserGroup]>>,
    /// The followed Tasks, by identifier.
    followed: HashMap<String, FollowedTask>,
    /// When an earlier launch last watched each Workspace, by identifier, until it is watched
    /// again.
    watched_before: HashMap<String, SystemTime>,
    /// The catch-up of the launch, until it is taken.
    catch_up: Option<CatchUp>,
}

/// The catch-up of a launch: the first cycle of each Workspace watched before reads from when it
/// was last watched, and what they find is held until they all end.
#[derive(Default)]
struct CatchUp {
    /// The Workspaces whose first cycle has not ended yet.
    pending: HashSet<String>,
    found: Vec<Notification>,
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
    /// When the next cycle also reads the followed Tasks.
    next_follow_at: SystemTime,
    /// The cycle under way, if any.
    cycle: Option<Cycle>,
}

impl WorkspaceWatch {
    /// The watch of the Workspace `id` from `now`; with the instant an earlier launch last
    /// watched it, `watched_before`, its first cycle starts at once and reads from then, at most
    /// [`CATCH_UP_AT_MOST`] back.
    fn start(
        id: String,
        space_names: HashMap<String, String>,
        watched_before: Option<SystemTime>,
        now: SystemTime,
    ) -> Self {
        let (since, next_cycle_at) = match watched_before {
            Some(watched_before) => {
                let earliest = now.checked_sub(CATCH_UP_AT_MOST).unwrap_or(now);
                (watched_before.clamp(earliest, now), now)
            }
            None => (now, now + CYCLE),
        };
        Self {
            id,
            space_names,
            since,
            next_cycle_at,
            next_follow_at: now + FOLLOW_ROUND,
            cycle: None,
        }
    }
}

/// A cycle under way: until all its reads are answered, the next one waits.
struct Cycle {
    started_at: SystemTime,
    /// The reads of the cycle not answered yet, queued or in flight.
    outstanding: usize,
    /// Whether a read of the cycle failed: the next cycle then asks from the same instant.
    failed: bool,
    /// The Tasks whose Comments the cycle reads, each once.
    read_tasks: HashSet<String>,
}

/// A Task the Authorized User commented on or was Mentioned in lately, whose threads the watch
/// follows, since a reply does not move its Task.
struct FollowedTask {
    workspace_id: String,
    task: WatchedTask,
    /// When the Authorized User last commented on it or was Mentioned in it.
    involved_at: SystemTime,
    /// How many replies each of its Comments read had, by identifier, as far as they were read.
    reply_counts: HashMap<String, u32>,
}

/// Where a Comment read sits: top-level, or in the thread of another.
#[derive(Clone, Copy)]
enum Placement<'a> {
    TopLevel,
    /// A reply under the Comment `thread_id`, written by the Authorized User when
    /// `under_mine`.
    Reply {
        thread_id: &'a str,
        under_mine: bool,
    },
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
            user_groups: HashMap::new(),
            followed: HashMap::new(),
            watched_before: HashMap::new(),
            catch_up: None,
        }
    }

    /// Catches up on what was written since an earlier launch last watched each Workspace,
    /// `watched_before` by identifier: the first cycle of each of them reads from then, at most
    /// [`CATCH_UP_AT_MOST`] back, as soon as it is watched.
    pub fn catching_up_from(mut self, watched_before: HashMap<String, SystemTime>) -> Self {
        self.watched_before = watched_before;
        self
    }

    /// When each Workspace was last watched, by identifier: the instant its next cycle reads
    /// from, which the next launch catches up from.
    pub fn last_watched(&self) -> HashMap<String, SystemTime> {
        self.workspaces
            .iter()
            .map(|watched| (watched.id.clone(), watched.since))
            .collect()
    }

    /// The Notifications the catch-up of the launch found, once the first cycle of every
    /// Workspace watched before has ended; given once, and none when it found nothing.
    pub fn take_caught_up(&mut self) -> Option<CaughtUp> {
        if !self.catch_up.as_ref()?.pending.is_empty() {
            return None;
        }
        let found = self.catch_up.take()?.found;
        (!found.is_empty()).then_some(CaughtUp {
            notifications: found,
        })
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
        self.catch_up = None;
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

    /// Knows that the Authorized User belongs to `groups` in the Workspace `workspace_id`, so
    /// that a Mention of one of them gives a Notification.
    pub fn know_user_groups(&mut self, workspace_id: &str, groups: Rc<[UserGroup]>) {
        self.user_groups.insert(workspace_id.to_owned(), groups);
    }

    /// Watches the Workspaces `workspaces`, at `now`: a Workspace already watched carries on,
    /// a new one is watched from `now`, and one no longer listed is dropped with its reads and
    /// its followed Tasks.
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
                    None => {
                        let watched_before = self.watched_before.remove(id);
                        if watched_before.is_some() {
                            let catch_up = self.catch_up.get_or_insert_with(CatchUp::default);
                            catch_up.pending.insert(id.clone());
                        }
                        WorkspaceWatch::start(id.clone(), space_names, watched_before, now)
                    }
                }
            })
            .collect();
        std::mem::swap(&mut self.workspaces, &mut followed);
        let watched = &self.workspaces;
        let is_watched = |workspace_id: &str| watched.iter().any(|ws| ws.id == workspace_id);
        self.queue.retain(|read| is_watched(read.workspace_id()));
        self.followed
            .retain(|_, task| is_watched(&task.workspace_id));
        if let Some(catch_up) = &mut self.catch_up {
            catch_up
                .pending
                .retain(|workspace_id| is_watched(workspace_id));
        }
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
        let notifications = match (answer, read) {
            (Err(Error::RateLimited { reset_at }), read) => {
                budget.rate_limited(reset_at, now);
                self.queue.push_front(read);
                return Vec::new();
            }
            (Err(_), _) => {
                if let Some(cycle) = &mut self.workspaces[index].cycle {
                    cycle.failed = true;
                }
                Vec::new()
            }
            (Ok(WatchReply::UpdatedTasks(page)), read) => {
                self.queue_comment_reads(index, &read, page);
                Vec::new()
            }
            (Ok(WatchReply::NewestComments(newest)), WatchRead::NewestComments { task, .. }) => {
                self.take_comments(index, &task, newest.comments, now)
            }
            (
                Ok(WatchReply::Replies(replies)),
                WatchRead::Replies {
                    task,
                    comment_id,
                    reply_count,
                    under_mine,
                    ..
                },
            ) => {
                let placement = Placement::Reply {
                    thread_id: &comment_id,
                    under_mine,
                };
                let notifications = self.take_replies(index, &task, replies, placement, now);
                self.count_replies(&task.id, &comment_id, reply_count);
                notifications
            }
            (Ok(_), _) => Vec::new(),
        };
        let notifications = self.hold_if_catching_up(index, notifications);
        self.finish_read(index);
        notifications
    }

    /// Holds `notifications` of the Workspace at `index` for the catch-up while its first cycle
    /// catches up, and gives them back otherwise.
    fn hold_if_catching_up(
        &mut self,
        index: usize,
        notifications: Vec<Notification>,
    ) -> Vec<Notification> {
        match &mut self.catch_up {
            Some(catch_up) if catch_up.pending.contains(&self.workspaces[index].id) => {
                catch_up.found.extend(notifications);
                Vec::new()
            }
            _ => notifications,
        }
    }

    /// Starts the cycle of each Workspace that is due at `now` and has none under way, with the
    /// reads of its followed Tasks every [`FOLLOW_ROUND`]. A Task followed for longer than
    /// [`FOLLOWED_FOR`] without the Authorized User being involved in it is dropped first.
    fn start_due_cycles(&mut self, now: SystemTime) {
        self.followed
            .retain(|_, task| task.involved_at + FOLLOWED_FOR > now);
        for watched in &mut self.workspaces {
            if watched.cycle.is_some() || watched.next_cycle_at > now {
                continue;
            }
            let mut reads = vec![WatchRead::UpdatedTasks {
                workspace_id: watched.id.clone(),
                since: watched.since,
                page: 0,
            }];
            let mut read_tasks = HashSet::new();
            if watched.next_follow_at <= now {
                watched.next_follow_at = now + FOLLOW_ROUND;
                for followed in self.followed.values() {
                    if followed.workspace_id == watched.id {
                        read_tasks.insert(followed.task.id.clone());
                        reads.push(WatchRead::NewestComments {
                            workspace_id: watched.id.clone(),
                            task: followed.task.clone(),
                        });
                    }
                }
            }
            watched.cycle = Some(Cycle {
                started_at: now,
                outstanding: reads.len(),
                failed: false,
                read_tasks,
            });
            watched.next_cycle_at = now + CYCLE;
            self.queue.extend(reads);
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

    /// Queues the reads of the newest Comments of the Tasks of `page` the cycle does not read
    /// yet, and of the next page when there is one.
    fn queue_comment_reads(&mut self, index: usize, read: &WatchRead, page: WorkspaceTasksPage) {
        let watched = &mut self.workspaces[index];
        let Some(cycle) = &mut watched.cycle else {
            return;
        };
        let mut reads: Vec<WatchRead> = page
            .tasks
            .iter()
            .filter(|task| cycle.read_tasks.insert(task.id.clone()))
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
        cycle.outstanding += reads.len();
        self.queue.extend(reads);
    }

    /// Takes in the newest top-level `comments` of `task`: follows the Task when the
    /// Authorized User is involved in them, queues the replies of its threads that grew, and
    /// gives the Notifications they bring.
    fn take_comments(
        &mut self,
        index: usize,
        task: &WatchedTask,
        comments: Vec<Comment>,
        now: SystemTime,
    ) -> Vec<Notification> {
        self.follow_if_involved(index, task, &comments, now);
        self.queue_grown_threads(index, task, &comments);
        self.new_notifications(index, task, comments, Placement::TopLevel)
    }

    /// Takes in the `replies` of a thread of `task`, placed as `placement` says, and gives
    /// the Notifications they bring.
    fn take_replies(
        &mut self,
        index: usize,
        task: &WatchedTask,
        replies: Vec<Comment>,
        placement: Placement<'_>,
        now: SystemTime,
    ) -> Vec<Notification> {
        self.follow_if_involved(index, task, &replies, now);
        self.new_notifications(index, task, replies, placement)
    }

    /// Follows `task`, or keeps following it longer, when the Authorized User wrote one of
    /// `comments` or is Mentioned in one, over the last [`FOLLOWED_FOR`] before `now`.
    fn follow_if_involved(
        &mut self,
        index: usize,
        task: &WatchedTask,
        comments: &[Comment],
        now: SystemTime,
    ) {
        let workspace_id = &self.workspaces[index].id;
        let user_groups = groups_in(&self.user_groups, workspace_id);
        let Some(involved_at) = comments
            .iter()
            .filter(|comment| involves(comment, &self.user, user_groups))
            .filter_map(|comment| comment.date)
            .max()
            .filter(|date| *date + FOLLOWED_FOR > now)
        else {
            return;
        };
        let followed = self
            .followed
            .entry(task.id.clone())
            .or_insert_with(|| FollowedTask {
                workspace_id: workspace_id.clone(),
                task: task.clone(),
                involved_at,
                reply_counts: HashMap::new(),
            });
        followed.involved_at = followed.involved_at.max(involved_at);
    }

    /// Queues the reads of the replies of the threads among `comments` of `task`, when it is
    /// followed, whose reply count grew since they were last read. A thread read for the first
    /// time only has its count noted.
    fn queue_grown_threads(&mut self, index: usize, task: &WatchedTask, comments: &[Comment]) {
        let Some(followed) = self.followed.get_mut(&task.id) else {
            return;
        };
        let watched = &mut self.workspaces[index];
        let mut reads = Vec::new();
        for comment in comments {
            match followed.reply_counts.get(&comment.id) {
                Some(known) if comment.reply_count > *known => reads.push(WatchRead::Replies {
                    workspace_id: watched.id.clone(),
                    task: Box::new(task.clone()),
                    comment_id: comment.id.clone(),
                    reply_count: comment.reply_count,
                    under_mine: comment.author.id == self.user.id,
                }),
                _ => {
                    followed
                        .reply_counts
                        .insert(comment.id.clone(), comment.reply_count);
                }
            }
        }
        if let Some(cycle) = &mut watched.cycle {
            cycle.outstanding += reads.len();
        }
        self.queue.extend(reads);
    }

    /// Notes that the replies of the Comment `comment_id` of `task` were read as it counted
    /// `reply_count` of them.
    fn count_replies(&mut self, task_id: &str, comment_id: &str, reply_count: u32) {
        if let Some(followed) = self.followed.get_mut(task_id) {
            followed
                .reply_counts
                .insert(comment_id.to_owned(), reply_count);
        }
    }

    /// The Notifications the Comments of `task`, placed as `placement` says, give: those
    /// written since the Workspace was last read, not seen before, that concern the Authorized
    /// User.
    fn new_notifications(
        &mut self,
        index: usize,
        task: &WatchedTask,
        comments: Vec<Comment>,
        placement: Placement<'_>,
    ) -> Vec<Notification> {
        let watched = &self.workspaces[index];
        let user_groups = groups_in(&self.user_groups, &watched.id);
        let (thread_id, under_mine) = match placement {
            Placement::TopLevel => (None, false),
            Placement::Reply {
                thread_id,
                under_mine,
            } => (Some(thread_id), under_mine),
        };
        let mut notifications = Vec::new();
        for comment in comments {
            // An edited Comment keeps the date it was written: it is not new.
            let Some(date) = comment.date.filter(|date| *date > watched.since) else {
                continue;
            };
            if self.seen.insert(comment.id.clone(), date).is_some() {
                continue;
            }
            if let Some(kind) = classify(&comment, &self.user, user_groups, under_mine) {
                notifications.push(Notification {
                    kind,
                    workspace_id: watched.id.clone(),
                    task: task.clone(),
                    comment_id: comment.id,
                    thread_id: thread_id.map(str::to_owned),
                    author: comment.author,
                    text: comment.text,
                    date,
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
        if let Some(catch_up) = &mut self.catch_up {
            catch_up.pending.remove(&watched.id);
        }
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
/// open in the focused window, if any: the Comment of a Task the user is looking at is no news
/// to them.
pub fn shows_on_desktop(notification: &Notification, task_in_sight: Option<&str>) -> bool {
    task_in_sight != Some(notification.task.id.as_str())
}

/// The User groups the Authorized User belongs to in `workspace_id`, of `user_groups` by
/// Workspace, as far as they are read.
fn groups_in<'a>(
    user_groups: &'a HashMap<String, Rc<[UserGroup]>>,
    workspace_id: &str,
) -> &'a [UserGroup] {
    user_groups
        .get(workspace_id)
        .map_or(&[][..], |groups| groups)
}

/// Whether `user`, who belongs to `user_groups`, wrote `comment` or is Mentioned in it.
fn involves(comment: &Comment, user: &User, user_groups: &[UserGroup]) -> bool {
    comment.author.id == user.id
        || comment
            .mentions
            .iter()
            .any(|mention| mention.concerns(user, user_groups))
}

/// The kind of Notification `comment` gives `user`, who belongs to `user_groups`, if any, in
/// this order: a Mention of them, a Mention of one of their User groups, an assignment to them,
/// a reply under a Comment of theirs (`under_mine`). Their own Comments give none.
fn classify(
    comment: &Comment,
    user: &User,
    user_groups: &[UserGroup],
    under_mine: bool,
) -> Option<NotificationKind> {
    if comment.author.id == user.id {
        return None;
    }
    if comment.mentions.iter().any(|mention| mention.names(user)) {
        return Some(NotificationKind::Mentioned);
    }
    if let Some(group) = mentioned_user_group(comment, user, user_groups) {
        return Some(NotificationKind::MentionedUserGroup {
            name: group.name.clone(),
        });
    }
    let assigned = comment
        .assignment
        .as_ref()
        .is_some_and(|assignment| assignment.assignee.id == user.id);
    if assigned {
        return Some(NotificationKind::AssignedComment);
    }
    under_mine.then_some(NotificationKind::RepliedToYou)
}

/// The first of `user_groups` that `user` belongs to and `comment` Mentions.
fn mentioned_user_group<'a>(
    comment: &Comment,
    user: &User,
    user_groups: &'a [UserGroup],
) -> Option<&'a UserGroup> {
    user_groups.iter().find(|group| {
        comment
            .mentions
            .iter()
            .any(|mention| mention.concerns(user, std::slice::from_ref(*group)))
    })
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
    use std::rc::Rc;
    use std::time::{Duration, SystemTime};

    use clickup::{
        Comment, CommentAssignment, Error, List, Mention, Mentioned, NewestComments, Space, Status,
        StatusKind, User, UserGroup, Workspace, WorkspaceOverview, WorkspaceTask,
        WorkspaceTasksPage,
    };

    use super::{CaughtUp, Step, Watch, WatchRead, WatchReply, shows_on_desktop};
    use crate::session::background_budget::{BackgroundBudget, BackgroundWork};
    use crate::session::notification::{Notification, NotificationKind, WatchedTask};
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

    fn group(id: &str, name: &str, members: &[User]) -> UserGroup {
        UserGroup {
            id: id.to_owned(),
            name: name.to_owned(),
            members: members.to_vec(),
        }
    }

    /// `comment` Mentioning the User group `group` too.
    fn mentioning_group(mut comment: Comment, group: &UserGroup) -> Comment {
        comment.mentions.push(Mention {
            mentioned: Mentioned::UserGroup(group.id.clone()),
            name: group.name.clone(),
            range: 0..0,
        });
        comment
    }

    /// `comment` assigned to `assignee`.
    fn assigned_to(mut comment: Comment, assignee: User) -> Comment {
        comment.assignment = Some(CommentAssignment {
            assignee,
            assigned_by: Some(sam()),
            resolved: false,
        });
        comment
    }

    fn kinds(notifications: &[Notification]) -> Vec<NotificationKind> {
        notifications
            .iter()
            .map(|notification| notification.kind.clone())
            .collect()
    }

    /// A watch of the Workspace "333" started at 0, which knows the Authorized User belongs to
    /// the User group "Design" there.
    fn watching_as_designer() -> (Watch, UserGroup) {
        let mut watch = watching(&["333"], 0);
        let design = group("g1", "Design", &[user("3", "Alex"), me()]);
        watch.know_user_groups("333", Rc::from([design.clone()]));
        (watch, design)
    }

    #[test]
    fn a_comment_mentioning_a_user_group_of_the_authorized_user_names_the_group() {
        let mut budget = BackgroundBudget::default();
        let (mut watch, design) = watching_as_designer();

        let notifications = cycle_with(
            &mut watch,
            &mut budget,
            60,
            vec![mentioning_group(comment("c1", sam(), 50, &[]), &design)],
        );

        assert_eq!(
            kinds(&notifications),
            vec![NotificationKind::MentionedUserGroup {
                name: "Design".to_owned()
            }]
        );
    }

    #[test]
    fn a_comment_mentioning_a_user_group_of_someone_else_gives_none() {
        let mut budget = BackgroundBudget::default();
        let (mut watch, _) = watching_as_designer();
        let sales = group("g2", "Sales", &[user("3", "Alex")]);

        let notifications = cycle_with(
            &mut watch,
            &mut budget,
            60,
            vec![mentioning_group(comment("c1", sam(), 50, &[]), &sales)],
        );

        assert!(notifications.is_empty());
    }

    #[test]
    fn a_comment_assigned_to_the_authorized_user_gives_an_assigned_comment() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);

        let notifications = cycle_with(
            &mut watch,
            &mut budget,
            60,
            vec![assigned_to(comment("c1", sam(), 50, &[]), me())],
        );

        assert_eq!(
            kinds(&notifications),
            vec![NotificationKind::AssignedComment]
        );
    }

    #[test]
    fn a_comment_assigned_to_someone_else_gives_none() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);

        let notifications = cycle_with(
            &mut watch,
            &mut budget,
            60,
            vec![assigned_to(
                comment("c1", sam(), 50, &[]),
                user("3", "Alex"),
            )],
        );

        assert!(notifications.is_empty());
    }

    #[test]
    fn a_mention_of_the_authorized_user_comes_before_one_of_their_user_group_and_an_assignment() {
        let mut budget = BackgroundBudget::default();
        let (mut watch, design) = watching_as_designer();
        let all = assigned_to(
            mentioning_group(comment("c1", sam(), 50, &[me()]), &design),
            me(),
        );

        let notifications = cycle_with(&mut watch, &mut budget, 60, vec![all]);

        assert_eq!(kinds(&notifications), vec![NotificationKind::Mentioned]);
    }

    #[test]
    fn a_mention_of_a_user_group_comes_before_an_assignment() {
        let mut budget = BackgroundBudget::default();
        let (mut watch, design) = watching_as_designer();
        let both = assigned_to(
            mentioning_group(comment("c1", sam(), 50, &[]), &design),
            me(),
        );

        let notifications = cycle_with(&mut watch, &mut budget, 60, vec![both]);

        assert_eq!(
            kinds(&notifications),
            vec![NotificationKind::MentionedUserGroup {
                name: "Design".to_owned()
            }]
        );
    }

    #[test]
    fn a_comment_of_the_authorized_user_assigned_to_them_and_mentioning_their_group_gives_none() {
        let mut budget = BackgroundBudget::default();
        let (mut watch, design) = watching_as_designer();
        let own = assigned_to(
            mentioning_group(comment("c1", me(), 50, &[]), &design),
            me(),
        );

        let notifications = cycle_with(&mut watch, &mut budget, 60, vec![own]);

        assert!(notifications.is_empty());
    }

    /// What the watch sent and the Notifications it gave over a run.
    #[derive(Default)]
    struct Run {
        reads: Vec<WatchRead>,
        notifications: Vec<Notification>,
    }

    /// Runs the watch at `secs` seconds until it has nothing more to send then, with `clickup`
    /// answering each read.
    fn run(
        watch: &mut Watch,
        budget: &mut BackgroundBudget,
        secs: u64,
        clickup: impl Fn(&WatchRead) -> Result<WatchReply, Error>,
    ) -> Run {
        let mut run = Run::default();
        while let Step::Send(read) = watch.next_step(budget, at(secs)) {
            let answer = clickup(&read);
            run.reads.push(read.clone());
            run.notifications
                .extend(watch.take_answer(read, answer, budget, at(secs)));
        }
        run
    }

    /// A ClickUp whose Workspace "333" has `updated` among its Tasks updated, whose Task "t1"
    /// has `newest` as its newest Comments, and whose Comments have `replies` by their id.
    fn clickup(
        updated: &[&str],
        newest: Vec<Comment>,
        replies: Vec<(&str, Vec<Comment>)>,
    ) -> impl Fn(&WatchRead) -> Result<WatchReply, Error> {
        let updated: Vec<String> = updated.iter().map(|id| (*id).to_owned()).collect();
        let replies: Vec<(String, Vec<Comment>)> = replies
            .into_iter()
            .map(|(id, comments)| (id.to_owned(), comments))
            .collect();
        move |read| match read {
            WatchRead::UpdatedTasks { .. } => {
                let ids: Vec<&str> = updated.iter().map(String::as_str).collect();
                page(&ids, true)
            }
            WatchRead::NewestComments { .. } => comments(newest.clone()),
            WatchRead::Replies { comment_id, .. } => Ok(WatchReply::Replies(
                replies
                    .iter()
                    .find(|(id, _)| id == comment_id)
                    .map(|(_, comments)| comments.clone())
                    .unwrap_or_default(),
            )),
        }
    }

    /// `comment` with `count` replies.
    fn with_replies(mut comment: Comment, count: u32) -> Comment {
        comment.reply_count = count;
        comment
    }

    fn reads_comments_of(run: &Run, task_id: &str) -> usize {
        run.reads
            .iter()
            .filter(
                |read| matches!(read, WatchRead::NewestComments { task, .. } if task.id == task_id),
            )
            .count()
    }

    fn replies_read(run: &Run) -> Vec<&str> {
        run.reads
            .iter()
            .filter_map(|read| match read {
                WatchRead::Replies { comment_id, .. } => Some(comment_id.as_str()),
                _ => None,
            })
            .collect()
    }

    const DAY: u64 = 24 * 60 * 60;

    /// A watch of the Workspace "333" started at 0, which read at 60 seconds that the
    /// Authorized User commented on the Task "t1" at 50 seconds.
    fn following_t1(budget: &mut BackgroundBudget) -> Watch {
        let mut watch = watching(&["333"], 0);
        run(
            &mut watch,
            budget,
            60,
            clickup(&["t1"], vec![comment("c0", me(), 50, &[])], Vec::new()),
        );
        watch
    }

    #[test]
    fn a_task_the_authorized_user_commented_on_is_read_every_two_minutes_though_not_updated() {
        let mut budget = BackgroundBudget::default();
        let mut watch = following_t1(&mut budget);

        let at_120 = run(
            &mut watch,
            &mut budget,
            120,
            clickup(&[], Vec::new(), Vec::new()),
        );

        assert_eq!(reads_comments_of(&at_120, "t1"), 1);
    }

    #[test]
    fn a_task_the_authorized_user_is_mentioned_in_is_followed() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);
        let mention = comment("c1", sam(), 50, &[me()]);
        run(
            &mut watch,
            &mut budget,
            60,
            clickup(&["t1"], vec![mention], Vec::new()),
        );

        let at_120 = run(
            &mut watch,
            &mut budget,
            120,
            clickup(&[], Vec::new(), Vec::new()),
        );

        assert_eq!(reads_comments_of(&at_120, "t1"), 1);
    }

    #[test]
    fn a_task_nobody_involved_the_authorized_user_in_is_not_followed() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);
        let other = comment("c1", sam(), 50, &[]);
        run(
            &mut watch,
            &mut budget,
            60,
            clickup(&["t1"], vec![other], Vec::new()),
        );

        let at_120 = run(
            &mut watch,
            &mut budget,
            120,
            clickup(&[], Vec::new(), Vec::new()),
        );

        assert_eq!(reads_comments_of(&at_120, "t1"), 0);
    }

    #[test]
    fn a_followed_task_is_still_read_six_days_after_the_authorized_user_last_commented() {
        let mut budget = BackgroundBudget::default();
        let mut watch = following_t1(&mut budget);

        let later = run(
            &mut watch,
            &mut budget,
            6 * DAY,
            clickup(&[], Vec::new(), Vec::new()),
        );

        assert_eq!(reads_comments_of(&later, "t1"), 1);
    }

    #[test]
    fn a_followed_task_leaves_after_seven_days_without_a_comment_or_mention() {
        let mut budget = BackgroundBudget::default();
        let mut watch = following_t1(&mut budget);
        // Read at day 6, it still holds only the Comment of 50 seconds.
        run(
            &mut watch,
            &mut budget,
            6 * DAY,
            clickup(&[], vec![comment("c0", me(), 50, &[])], Vec::new()),
        );

        let later = run(
            &mut watch,
            &mut budget,
            7 * DAY + 60,
            clickup(&[], Vec::new(), Vec::new()),
        );

        assert_eq!(reads_comments_of(&later, "t1"), 0);
    }

    #[test]
    fn only_the_threads_whose_reply_count_grew_have_their_replies_read() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);
        let first = vec![
            comment("c0", me(), 50, &[]),
            with_replies(comment("c1", sam(), 40, &[]), 2),
        ];
        run(
            &mut watch,
            &mut budget,
            60,
            clickup(&["t1"], first, Vec::new()),
        );
        let grown = vec![
            with_replies(comment("c0", me(), 50, &[]), 1),
            with_replies(comment("c1", sam(), 40, &[]), 2),
        ];

        let at_120 = run(
            &mut watch,
            &mut budget,
            120,
            clickup(&[], grown, Vec::new()),
        );

        assert_eq!(replies_read(&at_120), vec!["c0"]);
    }

    /// The run at 120 seconds of a watch following "t1", where the Comment "c0" of the
    /// Authorized User got `reply` in its thread.
    fn reply_under_c0(reply: Comment) -> Run {
        let mut budget = BackgroundBudget::default();
        let mut watch = following_t1(&mut budget);
        let newest = vec![with_replies(comment("c0", me(), 50, &[]), 1)];
        run(
            &mut watch,
            &mut budget,
            120,
            clickup(&[], newest, vec![("c0", vec![reply])]),
        )
    }

    #[test]
    fn a_reply_under_a_comment_of_the_authorized_user_gives_a_notification() {
        let at_120 = reply_under_c0(comment("r1", sam(), 100, &[]));

        assert_eq!(
            kinds(&at_120.notifications),
            vec![NotificationKind::RepliedToYou]
        );
    }

    #[test]
    fn a_notification_about_a_reply_knows_its_thread() {
        let at_120 = reply_under_c0(comment("r1", sam(), 100, &[]));

        let threads: Vec<_> = at_120
            .notifications
            .iter()
            .map(|notification| notification.thread_id.as_deref())
            .collect();
        assert_eq!(threads, vec![Some("c0")]);
    }

    #[test]
    fn a_mention_in_a_reply_comes_before_the_reply_under_a_comment_of_the_authorized_user() {
        let at_120 = reply_under_c0(comment("r1", sam(), 100, &[me()]));

        assert_eq!(
            kinds(&at_120.notifications),
            vec![NotificationKind::Mentioned]
        );
    }

    #[test]
    fn an_assignment_comes_before_the_reply_under_a_comment_of_the_authorized_user() {
        let at_120 = reply_under_c0(assigned_to(comment("r1", sam(), 100, &[]), me()));

        assert_eq!(
            kinds(&at_120.notifications),
            vec![NotificationKind::AssignedComment]
        );
    }

    #[test]
    fn a_reply_of_the_authorized_user_under_their_own_comment_gives_none() {
        let at_120 = reply_under_c0(comment("r1", me(), 100, &[]));

        assert!(at_120.notifications.is_empty());
    }

    #[test]
    fn a_reply_under_a_comment_of_someone_else_gives_none() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);
        let first = vec![comment("c0", me(), 50, &[]), comment("c1", sam(), 55, &[])];
        run(
            &mut watch,
            &mut budget,
            60,
            clickup(&["t1"], first.clone(), Vec::new()),
        );
        let grown = vec![first[0].clone(), with_replies(first[1].clone(), 1)];
        let reply = comment("r1", user("3", "Alex"), 100, &[]);

        let at_120 = run(
            &mut watch,
            &mut budget,
            120,
            clickup(&[], grown, vec![("c1", vec![reply])]),
        );

        assert!(at_120.notifications.is_empty());
    }

    #[test]
    fn a_mention_in_a_reply_under_a_comment_of_someone_else_gives_a_notification() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);
        let first = vec![comment("c0", me(), 50, &[]), comment("c1", sam(), 55, &[])];
        run(
            &mut watch,
            &mut budget,
            60,
            clickup(&["t1"], first.clone(), Vec::new()),
        );
        let grown = vec![first[0].clone(), with_replies(first[1].clone(), 1)];

        let at_120 = run(
            &mut watch,
            &mut budget,
            120,
            clickup(
                &[],
                grown,
                vec![("c1", vec![comment("r1", sam(), 100, &[me()])])],
            ),
        );

        assert_eq!(
            kinds(&at_120.notifications),
            vec![NotificationKind::Mentioned]
        );
    }

    #[test]
    fn a_reply_read_again_gives_no_second_notification() {
        let mut budget = BackgroundBudget::default();
        let mut watch = following_t1(&mut budget);
        let reply = comment("r1", sam(), 100, &[]);
        let newest = vec![with_replies(comment("c0", me(), 50, &[]), 1)];
        run(
            &mut watch,
            &mut budget,
            120,
            clickup(&[], newest, vec![("c0", vec![reply.clone()])]),
        );
        let grown = vec![with_replies(comment("c0", me(), 50, &[]), 2)];

        let at_240 = run(
            &mut watch,
            &mut budget,
            240,
            clickup(
                &[],
                grown,
                vec![("c0", vec![reply, comment("r2", sam(), 200, &[])])],
            ),
        );

        assert_eq!(ids(&at_240.notifications), vec!["r2"]);
    }

    #[test]
    fn a_followed_task_also_updated_is_read_once_in_a_cycle() {
        let mut budget = BackgroundBudget::default();
        let mut watch = following_t1(&mut budget);

        let at_120 = run(
            &mut watch,
            &mut budget,
            120,
            clickup(&["t1"], Vec::new(), Vec::new()),
        );

        assert_eq!(reads_comments_of(&at_120, "t1"), 1);
    }

    #[test]
    fn a_comment_seen_through_both_the_updated_and_the_followed_tasks_gives_one_notification() {
        let mut budget = BackgroundBudget::default();
        let mut watch = following_t1(&mut budget);
        let mention = comment("c1", sam(), 100, &[me()]);

        let at_120 = run(
            &mut watch,
            &mut budget,
            120,
            clickup(&["t1"], vec![mention], Vec::new()),
        );

        assert_eq!(ids(&at_120.notifications), vec!["c1"]);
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

    /// A watch of the Workspaces `ids` launched at `secs` seconds, after an earlier launch that
    /// last watched them as `kept` says, in seconds.
    fn launched(ids: &[&str], kept: &[(&str, u64)], secs: u64) -> Watch {
        let kept = kept
            .iter()
            .map(|(id, secs)| ((*id).to_owned(), at(*secs)))
            .collect();
        let mut watch = Watch::new(me()).catching_up_from(kept);
        let workspaces: Vec<_> = ids.iter().map(|id| workspace(id)).collect();
        watch.follow_workspaces(&workspaces, at(secs));
        watch
    }

    /// Two hours after the Workspace "333" was last watched, at 10 000 seconds.
    const RELAUNCH: u64 = 10_000 + 2 * 60 * 60;

    #[test]
    fn a_workspace_watched_before_is_asked_at_launch_from_its_last_watch() {
        let mut budget = BackgroundBudget::default();
        let mut watch = launched(&["333"], &[("333", 10_000)], RELAUNCH);

        let reads = sent(&mut watch, &mut budget, RELAUNCH);

        assert_eq!(reads, vec![updated_tasks("333", 10_000, 0)]);
    }

    #[test]
    fn the_catch_up_reads_at_most_24_hours_back() {
        let mut budget = BackgroundBudget::default();
        let mut watch = launched(&["333"], &[("333", 0)], 100_000);

        let reads = sent(&mut watch, &mut budget, 100_000);

        assert_eq!(reads, vec![updated_tasks("333", 100_000 - 24 * 60 * 60, 0)]);
    }

    #[test]
    fn a_workspace_with_no_time_kept_is_watched_from_the_launch() {
        let mut budget = BackgroundBudget::default();
        let mut watch = launched(&["333", "444"], &[("333", 10_000)], RELAUNCH);
        sent(&mut watch, &mut budget, RELAUNCH);

        let reads = sent(&mut watch, &mut budget, RELAUNCH + 60);

        assert_eq!(reads, vec![updated_tasks("444", RELAUNCH, 0)]);
    }

    /// Mentions of the Authorized User by Sam, written while the app was closed, `count` of them.
    fn missed_mentions(count: usize) -> Vec<Comment> {
        (0..count)
            .map(|n| comment(&format!("c{n}"), sam(), 11_000 + n as u64, &[me()]))
            .collect()
    }

    /// The Notifications caught up at `RELAUNCH`, after the app missed `missed`.
    fn caught_up_after(missed: Vec<Comment>) -> Option<CaughtUp> {
        let mut budget = BackgroundBudget::default();
        let mut watch = launched(&["333"], &[("333", 10_000)], RELAUNCH);
        cycle_with(&mut watch, &mut budget, RELAUNCH, missed);
        watch.take_caught_up()
    }

    #[test]
    fn the_missed_notifications_are_caught_up_once_the_first_cycle_ends() {
        let caught_up = caught_up_after(missed_mentions(2));

        let caught: Vec<_> = caught_up
            .iter()
            .flat_map(|c| ids(&c.notifications))
            .collect();
        assert_eq!(caught, vec!["c0", "c1"]);
    }

    #[test]
    fn three_missed_notifications_show_one_by_one() {
        let caught_up = caught_up_after(missed_mentions(3));

        assert_eq!(caught_up.map(|c| c.shows_as_summary()), Some(false));
    }

    #[test]
    fn more_than_three_missed_notifications_show_as_one_summary() {
        let caught_up = caught_up_after(missed_mentions(4));

        assert_eq!(caught_up.map(|c| c.shows_as_summary()), Some(true));
    }

    #[test]
    fn nothing_missed_catches_nothing_up() {
        assert!(caught_up_after(Vec::new()).is_none());
    }

    #[test]
    fn the_missed_notifications_do_not_come_one_by_one_from_the_answers() {
        let mut budget = BackgroundBudget::default();
        let mut watch = launched(&["333"], &[("333", 10_000)], RELAUNCH);

        let notifications = cycle_with(&mut watch, &mut budget, RELAUNCH, missed_mentions(2));

        assert!(notifications.is_empty());
    }

    #[test]
    fn the_missed_notifications_are_caught_up_once() {
        let mut budget = BackgroundBudget::default();
        let mut watch = launched(&["333"], &[("333", 10_000)], RELAUNCH);
        cycle_with(&mut watch, &mut budget, RELAUNCH, missed_mentions(2));
        watch.take_caught_up();

        assert!(watch.take_caught_up().is_none());
    }

    #[test]
    fn a_notification_found_after_the_catch_up_comes_on_its_own() {
        let mut budget = BackgroundBudget::default();
        let mut watch = launched(&["333"], &[("333", 10_000)], RELAUNCH);
        cycle_with(&mut watch, &mut budget, RELAUNCH, Vec::new());
        watch.take_caught_up();
        let later = vec![comment("c9", sam(), RELAUNCH + 30, &[me()])];

        let notifications = cycle_with(&mut watch, &mut budget, RELAUNCH + 60, later);

        assert_eq!(ids(&notifications), vec!["c9"]);
    }

    #[test]
    fn the_catch_up_waits_for_every_workspace_watched_before() {
        let mut budget = BackgroundBudget::default();
        let kept = [("333", 10_000), ("444", 10_000)];
        let mut watch = launched(&["333", "444"], &kept, RELAUNCH);
        let first = sent(&mut watch, &mut budget, RELAUNCH).remove(0);
        watch.take_answer(first, page(&[], true), &mut budget, at(RELAUNCH));

        assert!(watch.take_caught_up().is_none());
    }

    #[test]
    fn the_last_watch_of_a_workspace_moves_on_as_its_cycle_ends() {
        let mut budget = BackgroundBudget::default();
        let mut watch = watching(&["333"], 0);
        cycle_with(&mut watch, &mut budget, 60, Vec::new());

        assert_eq!(watch.last_watched().get("333"), Some(&at(30)));
    }
}
