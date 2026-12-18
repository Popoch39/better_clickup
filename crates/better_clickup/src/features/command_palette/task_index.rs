//! The Task index: the Tasks of the Workspace shown, kept in memory for the Command palette to
//! search (ADR 0005), where the walk through the pages that fills it stands, and the deltas that
//! keep it up to date. No gpui and no network: what drives the walk and the deltas hands in the
//! clock and the pages.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use clickup::{Error, StatusKind, WorkspaceTask, WorkspaceTasksPage};

use crate::fold::fold;

/// How long the walk leaves between two pages it asks for: about 40 pages a minute. The
/// background budget the walk shares with the loads of the content of the Spaces keeps them
/// both within the share of the rate limit left to the background.
const PAGE_INTERVAL: Duration = Duration::from_millis(1_500);
/// How many Tasks the index keeps at most: the walk ends there, with the Tasks updated most
/// recently.
const MAX_TASKS: usize = 10_000;
/// How long the walk waits after a rate limit that does not say when it resets: the limit of a
/// token is counted by the minute.
const RATE_LIMIT_WAIT: Duration = Duration::from_secs(60);

/// The Tasks of the Workspace shown, as far as the walk has gone.
#[derive(Default)]
pub struct TaskIndex {
    /// The Workspace indexed: the one shown, when there is one.
    workspace_id: Option<String>,
    /// The most recently updated first. Shared one by one, so that a search holds them without
    /// a copy while the walk goes on.
    tasks: Vec<Arc<IndexedTask>>,
    walk: Walk,
    /// When the last pass over the Tasks asked ClickUp for them: the first page of the walk,
    /// then the last delta answered. A delta asks for what changed since.
    last_pass: Option<SystemTime>,
    /// The delta whose answer is awaited, if any.
    delta: Option<Delta>,
    /// Moves each time the Tasks change.
    revision: u64,
}

/// Where the walk through the pages stands.
#[derive(Default)]
enum Walk {
    /// Nothing is left to ask for: there is no Workspace, or the last page is in.
    #[default]
    Complete,
    /// The walk stopped at the size of the index, before the last page.
    Partial,
    /// A page could not be loaded: the walk carries on from it once it is retried.
    Failed { page: u32 },
    Running {
        next_page: u32,
        /// When the next page may be asked for, to keep the pace of the walk; at once without
        /// one.
        due_at: Option<SystemTime>,
    },
}

/// A delta under way: the Tasks updated since the last pass, page after page.
struct Delta {
    /// When the delta started, which becomes the last pass once it has answered.
    started_at: SystemTime,
    since: SystemTime,
    next_page: u32,
}

/// A page of the Tasks updated since the last pass, for a delta to ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeltaRequest {
    /// The instant of the last pass: what changed after it is asked for.
    pub since: SystemTime,
    pub page: u32,
}

/// Where the index stands, as the Command palette tells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexState {
    /// The walk goes on, with `tasks` in so far.
    Loading { tasks: usize },
    /// Every Task of the Workspace shown is in.
    Complete,
    /// The Workspace holds more Tasks than the index keeps: those updated longest ago are out.
    Partial,
    /// A page could not be loaded, and the walk stopped there until it is retried.
    Failed,
}

/// A page for the walk to ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageRequest {
    pub page: u32,
    /// How long to wait before asking, to keep the pace of the walk.
    pub delay: Duration,
}

/// A Task of the index, with what it is found by folded once, when it enters the index: a
/// keystroke then folds the query only.
pub struct IndexedTask {
    task: WorkspaceTask,
    folded_name: String,
    folded_custom_id: Option<String>,
}

impl IndexedTask {
    fn new(task: WorkspaceTask) -> Self {
        Self {
            folded_name: fold(&task.name),
            folded_custom_id: task.custom_id.as_deref().map(fold),
            task,
        }
    }

    pub fn task(&self) -> &WorkspaceTask {
        &self.task
    }

    /// The name of the Task as a query matches it: lower case, accents removed.
    pub fn folded_name(&self) -> &str {
        &self.folded_name
    }

    /// The custom Task id as a query matches it, for a Task that has one.
    pub fn folded_custom_id(&self) -> Option<&str> {
        self.folded_custom_id.as_deref()
    }
}

impl TaskIndex {
    /// Makes `workspace_id` the Workspace indexed, none without one, and returns whether it
    /// was another one: its Tasks are then dropped, and the walk starts again from the first
    /// page.
    pub fn show_workspace(&mut self, workspace_id: Option<&str>) -> bool {
        if self.workspace_id.as_deref() == workspace_id {
            return false;
        }
        self.workspace_id = workspace_id.map(str::to_owned);
        self.tasks.clear();
        self.revision += 1;
        self.last_pass = None;
        self.delta = None;
        self.walk = match workspace_id {
            Some(_) => Walk::Running {
                next_page: 0,
                due_at: None,
            },
            None => Walk::Complete,
        };
        true
    }

    pub fn workspace_id(&self) -> Option<&str> {
        self.workspace_id.as_deref()
    }

    /// The Tasks loaded so far.
    pub fn tasks(&self) -> &[Arc<IndexedTask>] {
        &self.tasks
    }

    /// A number that moves each time the Tasks change, and only then: what shows them can tell
    /// whether to draw them again.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn state(&self) -> IndexState {
        match self.walk {
            Walk::Running { .. } => IndexState::Loading {
                tasks: self.tasks.len(),
            },
            Walk::Complete => IndexState::Complete,
            Walk::Partial => IndexState::Partial,
            Walk::Failed { .. } => IndexState::Failed,
        }
    }

    /// The page the walk asks for next at `now`, which it is then held to have asked for after
    /// the delay; none once the walk has ended.
    pub fn next_request(&mut self, now: SystemTime) -> Option<PageRequest> {
        let Walk::Running { next_page, due_at } = &mut self.walk else {
            return None;
        };
        // A clock that went back waits for nothing.
        let delay = due_at
            .and_then(|due_at| due_at.duration_since(now).ok())
            .unwrap_or_default();
        *due_at = Some(now + delay + PAGE_INTERVAL);
        // The walk is the first pass: what changes once it has asked for its first page is
        // left to a delta.
        self.last_pass.get_or_insert(now + delay);
        Some(PageRequest {
            page: *next_page,
            delay,
        })
    }

    /// Adds the Tasks of the page the walk asked for, and drops those it tells are archived.
    /// The last page ends the walk, and so does an index that is full.
    pub fn apply_page(&mut self, page: WorkspaceTasksPage) {
        let WorkspaceTasksPage {
            tasks,
            archived_task_ids,
            is_last,
        } = page;
        self.add(tasks, &archived_task_ids);
        if is_last {
            self.walk = Walk::Complete;
        } else if self.tasks.len() >= MAX_TASKS {
            self.walk = Walk::Partial;
        } else if let Walk::Running { next_page, .. } = &mut self.walk {
            *next_page += 1;
        }
    }

    /// Starts a delta at `now`, in place of one under way: the first page of the Tasks updated
    /// since the last pass, to ask for at once. None before the walk has asked for a page.
    pub fn start_delta(&mut self, now: SystemTime) -> Option<DeltaRequest> {
        let since = self.last_pass?;
        self.delta = Some(Delta {
            started_at: now,
            since,
            next_page: 0,
        });
        Some(DeltaRequest { since, page: 0 })
    }

    /// Brings the index up to date with a page of the delta under way: a new Task is added, a
    /// changed one replaces what it was, and a closed or an archived one leaves. Returns the page to ask for
    /// next; on the last page, the delta ends and its start becomes the last pass. A page with
    /// no delta under way, which answers one replaced since, is left out.
    pub fn apply_delta(&mut self, page: WorkspaceTasksPage) -> Option<DeltaRequest> {
        let delta = self.delta.as_mut()?;
        let WorkspaceTasksPage {
            tasks,
            archived_task_ids,
            is_last,
        } = page;
        let next = if is_last {
            self.last_pass = Some(delta.started_at);
            self.delta = None;
            None
        } else {
            delta.next_page += 1;
            Some(DeltaRequest {
                since: delta.since,
                page: delta.next_page,
            })
        };
        if !self.holds_already(&tasks, &archived_task_ids) {
            self.add(tasks, &archived_task_ids);
        }
        next
    }

    /// Whether the index stands already as adding `tasks` and dropping the archived Tasks
    /// `archived_task_ids` would leave it, as when a delta brings again what an earlier one did.
    fn holds_already(&self, tasks: &[WorkspaceTask], archived_task_ids: &[String]) -> bool {
        let held: HashMap<&str, &WorkspaceTask> = self
            .tasks
            .iter()
            .map(|indexed| (indexed.task.id.as_str(), &indexed.task))
            .collect();
        let is_held = |task: &WorkspaceTask| match held.get(task.id.as_str()) {
            Some(held) => task.status.kind != StatusKind::Closed && *held == task,
            None => task.status.kind == StatusKind::Closed,
        };
        tasks.iter().all(is_held)
            && archived_task_ids
                .iter()
                .all(|task_id| !held.contains_key(task_id.as_str()))
    }

    /// Drops the Task `task_id`, which turned out to be no longer in its List: deleted or
    /// archived, which a delta does not tell. Returns whether the index had it.
    pub fn drop_gone_task(&mut self, task_id: &str) -> bool {
        let count = self.tasks.len();
        self.tasks.retain(|indexed| indexed.task.id != task_id);
        let dropped = self.tasks.len() != count;
        if dropped {
            self.revision += 1;
        }
        dropped
    }

    /// Takes the failure of the page the walk asked for, known at `now`. A rate limit holds the
    /// walk until it resets, then the same page is asked for again; any other failure stops the
    /// walk there. What was loaded stays.
    pub fn page_failed(&mut self, error: &Error, now: SystemTime) {
        let Walk::Running { next_page, due_at } = &mut self.walk else {
            return;
        };
        match error {
            Error::RateLimited { reset_at } => {
                let reset_at = reset_at.unwrap_or(now + RATE_LIMIT_WAIT);
                // A reset time already past, as a clock out of step would give, still keeps
                // the pace of the walk.
                *due_at = Some(reset_at.max(now + PAGE_INTERVAL));
            }
            _ => self.walk = Walk::Failed { page: *next_page },
        }
    }

    /// Carries the walk on at once from the page that failed. Nothing happens to a walk that
    /// did not fail.
    pub fn retry(&mut self) {
        if let Walk::Failed { page } = self.walk {
            self.walk = Walk::Running {
                next_page: page,
                due_at: None,
            };
        }
    }

    /// Adds `tasks`, each in place of the Task the index has under its identifier: a Task that
    /// changes while the walk goes on comes again on a later page. A closed Task is left out,
    /// the archived Tasks `archived_task_ids` leave, and past its size the index drops the Tasks
    /// updated longest ago.
    fn add(&mut self, tasks: Vec<WorkspaceTask>, archived_task_ids: &[String]) {
        let given: HashSet<&str> = tasks
            .iter()
            .map(|task| task.id.as_str())
            .chain(archived_task_ids.iter().map(String::as_str))
            .collect();
        self.tasks
            .retain(|indexed| !given.contains(indexed.task.id.as_str()));
        let open = tasks
            .into_iter()
            .filter(|task| task.status.kind != StatusKind::Closed);
        self.tasks.extend(open.map(IndexedTask::new).map(Arc::new));
        // Stable: Tasks updated at the same instant keep the order they came in. A Task that
        // does not say when it was updated comes last.
        self.tasks
            .sort_by_key(|indexed| Reverse(indexed.task.updated_at));
        self.tasks.truncate(MAX_TASKS);
        self.revision += 1;
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use clickup::{Error, List, StatusKind, WorkspaceTask, WorkspaceTasksPage};

    use super::{DeltaRequest, IndexState, PageRequest, TaskIndex};
    use crate::features::command_palette::fixtures::{at, last_page, page, task};

    /// An index that shows the Workspace 333, and has asked for nothing yet.
    fn index() -> TaskIndex {
        let mut index = TaskIndex::default();
        index.show_workspace(Some("333"));
        index
    }

    fn names(index: &TaskIndex) -> Vec<&str> {
        index
            .tasks()
            .iter()
            .map(|task| task.task().name.as_str())
            .collect()
    }

    /// The page asked for at `millis`, and how long to wait before sending the request.
    fn asked_at(index: &mut TaskIndex, millis: u64) -> Option<(u32, Duration)> {
        index
            .next_request(at(millis))
            .map(|PageRequest { page, delay }| (page, delay))
    }

    const AT_ONCE: Duration = Duration::ZERO;

    #[test]
    fn asks_for_nothing_while_no_workspace_is_shown() {
        let mut index = TaskIndex::default();

        assert_eq!(asked_at(&mut index, 0), None);
        assert_eq!(names(&index), [] as [&str; 0]);
    }

    #[test]
    fn asks_for_the_first_page_at_once_when_a_workspace_becomes_the_one_shown() {
        let mut index = TaskIndex::default();

        let changed = index.show_workspace(Some("333"));

        assert!(changed);
        assert_eq!(index.workspace_id(), Some("333"));
        assert_eq!(asked_at(&mut index, 0), Some((0, AT_ONCE)));
    }

    #[test]
    fn the_tasks_of_a_page_are_found_while_the_walk_goes_on() {
        let mut index = index();
        index.next_request(at(0));

        index.apply_page(page(vec![task("Fix login", 20), task("Write docs", 10)]));

        assert_eq!(names(&index), ["Fix login", "Write docs"]);
        assert_eq!(asked_at(&mut index, 5_000).map(|(page, _)| page), Some(1));
    }

    #[test]
    fn asks_for_about_forty_pages_a_minute() {
        let mut index = index();

        // Each page is answered 400 ms after it was asked for.
        let mut clock = 0;
        let mut sent = Vec::new();
        for _ in 0..41 {
            let (_, delay) = asked_at(&mut index, clock).expect("the walk goes on");
            clock += u64::try_from(delay.as_millis()).expect("a short delay");
            sent.push(clock);
            clock += 400;
            index.apply_page(page(Vec::new()));
        }

        assert_eq!(sent[..3], [0, 1_500, 3_000]);
        assert_eq!(sent[40], 60_000);
    }

    #[test]
    fn a_page_that_was_long_to_come_is_followed_at_once() {
        let mut index = index();
        index.next_request(at(0));
        index.apply_page(page(Vec::new()));

        assert_eq!(asked_at(&mut index, 2_000), Some((1, AT_ONCE)));
    }

    #[test]
    fn the_last_page_ends_the_walk() {
        let mut index = index();
        index.next_request(at(0));
        index.apply_page(page(vec![task("Fix login", 20)]));
        index.next_request(at(1_500));

        index.apply_page(last_page(vec![task("Write docs", 10)]));

        assert_eq!(asked_at(&mut index, 60_000), None);
        assert_eq!(names(&index), ["Fix login", "Write docs"]);
    }

    #[test]
    fn a_page_that_fails_stops_the_walk_and_keeps_what_was_loaded() {
        let mut index = index();
        index.next_request(at(0));
        index.apply_page(page(vec![task("Fix login", 20)]));
        index.next_request(at(1_500));

        index.page_failed(&Error::Unauthorized, at(1_600));

        assert_eq!(asked_at(&mut index, 60_000), None);
        assert_eq!(names(&index), ["Fix login"]);
        assert_eq!(index.state(), IndexState::Failed);
    }

    /// An index whose walk failed on the second page, after a first page of one Task.
    fn failed_on_the_second_page() -> TaskIndex {
        let mut index = index();
        index.next_request(at(0));
        index.apply_page(page(vec![task("Fix login", 20)]));
        index.next_request(at(1_500));
        index.page_failed(&Error::Unauthorized, at(1_600));
        index
    }

    #[test]
    fn retry_carries_on_at_once_from_the_page_that_failed() {
        let mut index = failed_on_the_second_page();

        index.retry();

        assert_eq!(index.state(), IndexState::Loading { tasks: 1 });
        assert_eq!(asked_at(&mut index, 30_000), Some((1, AT_ONCE)));
    }

    #[test]
    fn the_walk_retried_goes_on_to_the_end() {
        let mut index = failed_on_the_second_page();
        index.retry();
        index.next_request(at(30_000));

        index.apply_page(last_page(vec![task("Write docs", 10)]));

        assert_eq!(index.state(), IndexState::Complete);
        assert_eq!(names(&index), ["Fix login", "Write docs"]);
    }

    #[test]
    fn retry_leaves_a_walk_that_goes_on_at_its_pace() {
        let mut index = index();
        index.next_request(at(0));
        index.apply_page(page(vec![task("Fix login", 20)]));

        index.retry();

        assert_eq!(
            asked_at(&mut index, 100),
            Some((1, Duration::from_millis(1_400)))
        );
    }

    #[test]
    fn retry_leaves_a_complete_index_complete() {
        let mut index = index();
        index.apply_page(last_page(vec![task("Fix login", 20)]));

        index.retry();

        assert_eq!(index.state(), IndexState::Complete);
        assert_eq!(asked_at(&mut index, 0), None);
    }

    /// An index whose second page, asked for at 1.5 s, met the rate limit at 1.7 s.
    fn rate_limited_on_the_second_page(reset_at: Option<u64>) -> TaskIndex {
        let mut index = index();
        index.next_request(at(0));
        index.apply_page(page(vec![task("Fix login", 20)]));
        index.next_request(at(1_500));
        let rate_limited = Error::RateLimited {
            reset_at: reset_at.map(at),
        };
        index.page_failed(&rate_limited, at(1_700));
        index
    }

    #[test]
    fn a_rate_limit_waits_for_the_reset_time_then_asks_for_the_same_page() {
        let mut index = rate_limited_on_the_second_page(Some(30_000));

        assert_eq!(index.state(), IndexState::Loading { tasks: 1 });
        assert_eq!(
            asked_at(&mut index, 1_800),
            Some((1, Duration::from_millis(28_200)))
        );
    }

    #[test]
    fn the_walk_resumed_after_a_rate_limit_goes_on_at_its_pace() {
        let mut index = rate_limited_on_the_second_page(Some(30_000));
        index.next_request(at(1_800));

        index.apply_page(page(vec![task("Write docs", 10)]));

        assert_eq!(names(&index), ["Fix login", "Write docs"]);
        assert_eq!(
            asked_at(&mut index, 30_400),
            Some((2, Duration::from_millis(1_100)))
        );
    }

    #[test]
    fn a_rate_limit_without_a_reset_time_waits_a_minute() {
        let mut index = rate_limited_on_the_second_page(None);

        assert_eq!(
            asked_at(&mut index, 1_700),
            Some((1, Duration::from_secs(60)))
        );
    }

    #[test]
    fn a_reset_time_already_past_keeps_the_pace_of_the_walk() {
        let mut index = rate_limited_on_the_second_page(Some(1_000));

        assert_eq!(
            asked_at(&mut index, 1_700),
            Some((1, Duration::from_millis(1_500)))
        );
    }

    #[test]
    fn switching_workspace_walks_again_after_a_walk_that_failed() {
        let mut index = failed_on_the_second_page();

        index.show_workspace(Some("444"));

        assert_eq!(index.state(), IndexState::Loading { tasks: 0 });
        assert_eq!(asked_at(&mut index, 0), Some((0, AT_ONCE)));
    }

    /// `count` Tasks named `{prefix} {number}`, each updated a millisecond before the one
    /// before it, the first at `updated`.
    fn tasks(prefix: &str, count: u64, updated: u64) -> Vec<WorkspaceTask> {
        (0..count)
            .map(|number| task(&format!("{prefix} {number}"), updated - number))
            .collect()
    }

    #[test]
    fn keeps_the_tasks_most_recently_updated_first_whatever_the_order_of_the_pages() {
        let mut index = index();
        let undated = WorkspaceTask {
            updated_at: None,
            ..task("Undated", 0)
        };

        index.apply_page(page(vec![task("Old", 10), undated, task("New", 30)]));
        index.apply_page(page(vec![task("Middle", 20)]));

        assert_eq!(names(&index), ["New", "Middle", "Old", "Undated"]);
    }

    #[test]
    fn a_task_a_later_page_gives_again_replaces_the_one_it_was() {
        let mut index = index();
        index.apply_page(page(vec![task("a", 30), task("b", 10)]));

        // A Task that changes while the walk goes on moves to the first page, and pushes one
        // already seen onto the next page.
        let renamed = WorkspaceTask {
            name: "b renamed".to_owned(),
            ..task("b", 20)
        };
        index.apply_page(page(vec![renamed, task("c", 5)]));

        assert_eq!(names(&index), ["a", "b renamed", "c"]);
    }

    #[test]
    fn a_closed_task_is_left_out() {
        let mut index = index();
        let at_kind = |name: &str, kind| {
            let mut task = task(name, 10);
            task.status.kind = kind;
            task
        };

        index.apply_page(page(vec![
            at_kind("Closed", StatusKind::Closed),
            at_kind("Done", StatusKind::Done),
            at_kind("Open", StatusKind::Open),
        ]));

        assert_eq!(names(&index), ["Done", "Open"]);
    }

    #[test]
    fn the_walk_goes_on_until_ten_thousand_tasks_then_ends() {
        let mut index = index();
        for page_number in 0..99 {
            index.apply_page(page(tasks(&format!("Page {page_number}"), 100, 1_000_000)));
        }
        assert_eq!(index.tasks().len(), 9_900);
        assert_eq!(asked_at(&mut index, 0).map(|(page, _)| page), Some(99));

        index.apply_page(page(tasks("Page 99", 100, 1_000_000)));

        assert_eq!(index.tasks().len(), 10_000);
        assert_eq!(asked_at(&mut index, 600_000), None);
    }

    #[test]
    fn tells_it_is_loading_and_how_many_tasks_are_in_while_the_walk_goes_on() {
        let mut index = index();
        assert_eq!(index.state(), IndexState::Loading { tasks: 0 });

        index.apply_page(page(vec![task("Fix login", 20), task("Write docs", 10)]));

        assert_eq!(index.state(), IndexState::Loading { tasks: 2 });
    }

    #[test]
    fn is_complete_once_the_last_page_is_in() {
        let mut index = index();

        index.apply_page(last_page(vec![task("Fix login", 20)]));

        assert_eq!(index.state(), IndexState::Complete);
    }

    #[test]
    fn is_partial_when_the_walk_stopped_at_ten_thousand_tasks() {
        let mut index = index();
        for page_number in 0..100 {
            index.apply_page(page(tasks(&format!("Page {page_number}"), 100, 1_000_000)));
        }

        assert_eq!(index.state(), IndexState::Partial);
    }

    #[test]
    fn is_complete_when_the_last_page_brings_the_ten_thousandth_task() {
        let mut index = index();
        for page_number in 0..99 {
            index.apply_page(page(tasks(&format!("Page {page_number}"), 100, 1_000_000)));
        }

        index.apply_page(last_page(tasks("Page 99", 100, 1_000_000)));

        assert_eq!(index.state(), IndexState::Complete);
    }

    #[test]
    fn has_nothing_to_load_while_no_workspace_is_shown() {
        let index = TaskIndex::default();

        assert_eq!(index.state(), IndexState::Complete);
    }

    #[test]
    fn keeps_the_ten_thousand_tasks_most_recently_updated() {
        let mut index = index();
        index.apply_page(page(tasks("Recent", 9_950, 1_000_000)));

        index.apply_page(page(tasks("Older", 100, 100)));

        assert_eq!(index.tasks().len(), 10_000);
        let last = index.tasks().last().map(|task| task.task().name.as_str());
        assert_eq!(last, Some("Older 49"));
    }

    #[test]
    fn a_task_keeps_what_it_is_found_by_folded() {
        let mut index = index();
        let with_custom_id = WorkspaceTask {
            custom_id: Some("NW-142".to_owned()),
            ..task("R\u{e9}sum\u{e9} FINAL", 20)
        };

        index.apply_page(page(vec![with_custom_id, task("Write docs", 10)]));

        let folded: Vec<(&str, Option<&str>)> = index
            .tasks()
            .iter()
            .map(|task| (task.folded_name(), task.folded_custom_id()))
            .collect();
        assert_eq!(
            folded,
            [("resume final", Some("nw-142")), ("write docs", None)]
        );
    }

    #[test]
    fn switching_workspace_drops_the_tasks_and_walks_again_from_the_first_page() {
        let mut index = index();
        index.next_request(at(0));
        index.apply_page(page(vec![task("Fix login", 20)]));
        index.next_request(at(1_500));

        let changed = index.show_workspace(Some("444"));

        assert!(changed);
        assert_eq!(index.workspace_id(), Some("444"));
        assert_eq!(names(&index), [] as [&str; 0]);
        assert_eq!(asked_at(&mut index, 1_600), Some((0, AT_ONCE)));
    }

    #[test]
    fn switching_workspace_walks_again_after_a_walk_that_ended() {
        let mut index = index();
        index.apply_page(last_page(vec![task("Fix login", 20)]));

        index.show_workspace(Some("444"));

        assert_eq!(asked_at(&mut index, 0), Some((0, AT_ONCE)));
    }

    #[test]
    fn the_end_of_the_session_drops_the_tasks_and_ends_the_walk() {
        let mut index = index();
        index.next_request(at(0));
        index.apply_page(page(vec![task("Fix login", 20)]));

        let changed = index.show_workspace(None);

        assert!(changed);
        assert_eq!(index.workspace_id(), None);
        assert_eq!(names(&index), [] as [&str; 0]);
        assert_eq!(asked_at(&mut index, 1_500), None);
    }

    #[test]
    fn the_workspace_already_shown_keeps_its_tasks_and_its_walk() {
        let mut index = index();
        index.next_request(at(0));
        index.apply_page(page(vec![task("Fix login", 20)]));

        let changed = index.show_workspace(Some("333"));

        assert!(!changed);
        assert_eq!(names(&index), ["Fix login"]);
        assert_eq!(
            asked_at(&mut index, 100),
            Some((1, Duration::from_millis(1_400)))
        );
    }

    /// The instant the delta started at `millis` asks from, and the page it asks for.
    fn delta_at(index: &mut TaskIndex, millis: u64) -> Option<(SystemTime, u32)> {
        index
            .start_delta(at(millis))
            .map(|DeltaRequest { since, page }| (since, page))
    }

    /// An index whose walk asked for its first page at 1 000 ms, and loaded `tasks` on it.
    fn walked(tasks: Vec<WorkspaceTask>) -> TaskIndex {
        let mut index = index();
        index.next_request(at(1_000));
        index.apply_page(last_page(tasks));
        index
    }

    fn list(id: &str, name: &str) -> List {
        List {
            id: id.to_owned(),
            name: name.to_owned(),
            color: None,
        }
    }

    #[test]
    fn a_delta_asks_for_nothing_before_the_walk_has_asked_for_a_page() {
        let mut index = index();

        assert_eq!(delta_at(&mut index, 5_000), None);
    }

    #[test]
    fn a_delta_asks_for_the_tasks_updated_since_the_walk_started() {
        let mut index = walked(vec![task("Fix login", 20)]);

        assert_eq!(delta_at(&mut index, 90_000), Some((at(1_000), 0)));
    }

    #[test]
    fn a_task_created_since_the_last_pass_is_found() {
        let mut index = walked(vec![task("Fix login", 20)]);
        index.start_delta(at(90_000));

        index.apply_delta(last_page(vec![task("Write docs", 80_000)]));

        assert_eq!(names(&index), ["Write docs", "Fix login"]);
    }

    #[test]
    fn a_task_renamed_is_found_under_its_new_name_only() {
        let mut index = walked(vec![task("Fix login", 20), task("Write docs", 10)]);
        index.start_delta(at(90_000));
        let renamed = WorkspaceTask {
            name: "Fix SSO login".to_owned(),
            ..task("Fix login", 80_000)
        };

        index.apply_delta(last_page(vec![renamed]));

        let folded: Vec<&str> = index
            .tasks()
            .iter()
            .map(|task| task.folded_name())
            .collect();
        assert_eq!(folded, ["fix sso login", "write docs"]);
    }

    #[test]
    fn a_task_moved_to_another_list_shows_its_new_list() {
        let mut index = walked(vec![task("Fix login", 20)]);
        index.start_delta(at(90_000));
        let moved = WorkspaceTask {
            list: list("901", "Backlog"),
            ..task("Fix login", 80_000)
        };

        index.apply_delta(last_page(vec![moved]));

        let lists: Vec<&List> = index.tasks().iter().map(|task| &task.task().list).collect();
        assert_eq!(lists, [&list("901", "Backlog")]);
    }

    #[test]
    fn a_task_closed_since_the_last_pass_leaves_the_index() {
        let mut index = walked(vec![task("Fix login", 20), task("Write docs", 10)]);
        index.start_delta(at(90_000));
        let mut closed = task("Fix login", 80_000);
        closed.status.kind = StatusKind::Closed;

        index.apply_delta(last_page(vec![closed]));

        assert_eq!(names(&index), ["Write docs"]);
    }

    #[test]
    fn a_task_archived_since_the_last_pass_leaves_the_index() {
        let mut index = walked(vec![task("Fix login", 20), task("Write docs", 10)]);
        index.start_delta(at(90_000));

        index.apply_delta(WorkspaceTasksPage {
            tasks: vec![task("Plan sprint", 80_000)],
            archived_task_ids: vec!["Fix login".to_owned()],
            is_last: true,
        });

        assert_eq!(names(&index), ["Plan sprint", "Write docs"]);
    }

    #[test]
    fn a_delta_that_brings_nothing_the_index_does_not_hold_leaves_its_revision() {
        let mut index = walked(vec![task("Fix login", 20), task("Write docs", 10)]);
        let revision = index.revision();
        index.start_delta(at(90_000));
        let mut closed = task("Never seen", 80_000);
        closed.status.kind = StatusKind::Closed;

        index.apply_delta(WorkspaceTasksPage {
            tasks: vec![task("Fix login", 20), closed],
            archived_task_ids: vec!["Archived long ago".to_owned()],
            is_last: true,
        });

        assert_eq!(index.revision(), revision);
    }

    #[test]
    fn a_delta_that_changes_a_task_moves_the_revision() {
        let mut index = walked(vec![task("Fix login", 20)]);
        let revision = index.revision();
        index.start_delta(at(90_000));

        index.apply_delta(last_page(vec![task("Fix login", 80_000)]));

        assert_ne!(index.revision(), revision);
    }

    #[test]
    fn a_task_that_is_gone_moves_the_revision() {
        let mut index = walked(vec![task("Fix login", 20)]);
        let revision = index.revision();

        index.drop_gone_task("Fix login");

        assert_ne!(index.revision(), revision);
    }

    #[test]
    fn the_next_delta_asks_from_the_start_of_the_last_one_answered() {
        let mut index = walked(vec![task("Fix login", 20)]);
        index.start_delta(at(90_000));
        index.apply_delta(last_page(Vec::new()));

        assert_eq!(delta_at(&mut index, 200_000), Some((at(90_000), 0)));
    }

    #[test]
    fn a_delta_never_answered_leaves_the_tasks_and_the_next_asks_from_the_same_instant() {
        let mut index = walked(vec![task("Fix login", 20)]);
        // The request fails: nothing is applied.
        index.start_delta(at(90_000));

        assert_eq!(delta_at(&mut index, 200_000), Some((at(1_000), 0)));
        assert_eq!(names(&index), ["Fix login"]);
    }

    #[test]
    fn a_full_page_of_a_delta_asks_for_the_next_page_from_the_same_instant() {
        let mut index = walked(vec![task("Fix login", 20)]);
        index.start_delta(at(90_000));

        let next = index.apply_delta(page(tasks("Changed", 100, 80_000)));

        assert_eq!(
            next.map(|DeltaRequest { since, page }| (since, page)),
            Some((at(1_000), 1))
        );
        assert_eq!(index.tasks().len(), 101);
    }

    #[test]
    fn a_delta_ends_on_its_last_page_and_only_then_moves_the_last_pass() {
        let mut index = walked(vec![task("Fix login", 20)]);
        index.start_delta(at(90_000));
        index.apply_delta(page(tasks("Changed", 100, 80_000)));

        let next = index.apply_delta(last_page(vec![task("Write docs", 30)]));

        assert_eq!(next, None);
        assert_eq!(delta_at(&mut index, 200_000), Some((at(90_000), 0)));
    }

    #[test]
    fn an_answer_to_a_delta_that_was_replaced_is_left_out() {
        let mut index = walked(vec![task("Fix login", 20)]);
        index.start_delta(at(90_000));
        index.show_workspace(Some("444"));

        let next = index.apply_delta(last_page(vec![task("Write docs", 80_000)]));

        assert_eq!(next, None);
        assert_eq!(names(&index), [] as [&str; 0]);
    }

    #[test]
    fn switching_workspace_forgets_the_last_pass() {
        let mut index = walked(vec![task("Fix login", 20)]);

        index.show_workspace(Some("444"));

        assert_eq!(delta_at(&mut index, 90_000), None);
    }

    #[test]
    fn a_task_that_is_gone_leaves_the_index() {
        let mut index = walked(vec![task("Fix login", 20), task("Write docs", 10)]);

        index.drop_gone_task("Fix login");

        assert_eq!(names(&index), ["Write docs"]);
    }

    #[test]
    fn a_task_that_is_gone_is_not_brought_back_by_a_delta_that_does_not_give_it() {
        let mut index = walked(vec![task("Fix login", 20), task("Write docs", 10)]);
        index.drop_gone_task("Fix login");
        index.start_delta(at(90_000));

        index.apply_delta(last_page(vec![task("Plan sprint", 80_000)]));

        assert_eq!(names(&index), ["Plan sprint", "Write docs"]);
    }
}
