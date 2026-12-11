//! The Task index: the Tasks of the Workspace shown, kept in memory for the Command palette to
//! search (ADR 0004), and where the walk through the pages that fills it stands. No gpui and no
//! network: what drives the walk hands in the clock and the pages.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use clickup::{StatusKind, WorkspaceTask, WorkspaceTasksPage};

use super::fold::fold;

/// How long the walk leaves between two pages it asks for: about 40 pages a minute, which
/// leaves the rest of the 100 requests a minute of a token to what the user looks at.
const PAGE_INTERVAL: Duration = Duration::from_millis(1_500);
/// How many Tasks the index keeps at most: the walk ends there, with the Tasks updated most
/// recently.
const MAX_TASKS: usize = 10_000;

/// The Tasks of the Workspace shown, as far as the walk has gone.
#[derive(Default)]
pub struct TaskIndex {
    /// The Workspace indexed: the one shown, when there is one.
    workspace_id: Option<String>,
    /// The most recently updated first. Shared one by one, so that a search holds them without
    /// a copy while the walk goes on.
    tasks: Vec<Arc<IndexedTask>>,
    walk: Walk,
}

/// Where the walk through the pages stands.
#[derive(Default)]
enum Walk {
    /// Nothing is left to ask for: there is no Workspace, or the walk has ended.
    #[default]
    Ended,
    Running {
        next_page: u32,
        /// When the last page was asked for, which the next one keeps its distance from.
        last_asked_at: Option<SystemTime>,
    },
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
        self.walk = match workspace_id {
            Some(_) => Walk::Running {
                next_page: 0,
                last_asked_at: None,
            },
            None => Walk::Ended,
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

    /// The page the walk asks for next at `now`, which it is then held to have asked for after
    /// the delay; none once the walk has ended.
    pub fn next_request(&mut self, now: SystemTime) -> Option<PageRequest> {
        let Walk::Running {
            next_page,
            last_asked_at,
        } = &mut self.walk
        else {
            return None;
        };
        let due_at = last_asked_at.map_or(now, |asked_at| asked_at + PAGE_INTERVAL);
        // A clock that went back waits for nothing.
        let delay = due_at.duration_since(now).unwrap_or_default();
        *last_asked_at = Some(now + delay);
        Some(PageRequest {
            page: *next_page,
            delay,
        })
    }

    /// Adds the Tasks of the page the walk asked for. The last page ends the walk, and so does
    /// an index that is full.
    pub fn apply_page(&mut self, page: WorkspaceTasksPage) {
        let WorkspaceTasksPage { tasks, is_last } = page;
        self.add(tasks);
        if is_last || self.tasks.len() >= MAX_TASKS {
            self.walk = Walk::Ended;
        } else if let Walk::Running { next_page, .. } = &mut self.walk {
            *next_page += 1;
        }
    }

    /// Ends the walk on a page that could not be loaded. What was loaded stays.
    pub fn stop_walk(&mut self) {
        self.walk = Walk::Ended;
    }

    /// Adds `tasks`, each in place of the Task the index has under its identifier: a Task that
    /// changes while the walk goes on comes again on a later page. A closed Task is left out,
    /// and past its size the index drops the Tasks updated longest ago.
    fn add(&mut self, tasks: Vec<WorkspaceTask>) {
        let given: HashSet<&str> = tasks.iter().map(|task| task.id.as_str()).collect();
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
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use clickup::{StatusKind, WorkspaceTask};

    use super::{PageRequest, TaskIndex};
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

        index.stop_walk();

        assert_eq!(asked_at(&mut index, 60_000), None);
        assert_eq!(names(&index), ["Fix login"]);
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
}
