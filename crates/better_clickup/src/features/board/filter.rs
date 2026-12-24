//! Which Tasks the Filter of the open List keeps, the same in the Board view and the List view:
//! a Task is kept when its name holds the search, whatever the case and the accents, and it meets
//! every criterion switched on: Assigned to me, those picked in the Filter menu, then Overdue. Among
//! the criteria picked about one property, such as two tags, meeting one is enough. A Task created
//! since the Filter last changed is kept whatever it says.

use std::collections::HashMap;
use std::rc::Rc;

use clickup::{BoardContent, Task};
use jiff::civil::Date;

use crate::features::board::due_date::{DueTone, task_due_tone};
use crate::features::board::task_edit::is_assigned;
use crate::fold::fold;
use crate::session::Filter;

/// The names of the Tasks of a board folded as the search matches them, by the id of their Task:
/// folded once per change of the board, rather than each name on each keystroke.
#[derive(Default)]
pub struct FoldedNames(HashMap<String, String>);

impl FoldedNames {
    pub fn of(content: &BoardContent) -> Self {
        Self(
            content
                .tasks
                .iter()
                .map(|task| (task.id.clone(), fold(&task.name)))
                .collect(),
        )
    }
}

/// The Filter of a List, applied to its Tasks on `today` for the Authorized User `user_id`.
#[derive(Clone)]
pub struct TaskFilter<'a> {
    filter: &'a Filter,
    user_id: &'a str,
    today: Date,
    /// The names of the Tasks of the board already folded; a name it lacks is folded as it is
    /// matched.
    folded_names: Option<Rc<FoldedNames>>,
}

impl<'a> TaskFilter<'a> {
    pub fn new(filter: &'a Filter, user_id: &'a str, today: Date) -> Self {
        Self {
            filter,
            user_id,
            today,
            folded_names: None,
        }
    }

    /// Matches the search against `names`, the names of the Tasks already folded.
    pub fn with_folded_names(mut self, names: Rc<FoldedNames>) -> Self {
        self.folded_names = Some(names);
        self
    }

    /// Whether the Filter leaves out any Task.
    pub fn is_active(&self) -> bool {
        !self.filter.folded_search().is_empty()
            || self.filter.assigned_to_me()
            || !self.filter.picked().is_empty()
            || self.filter.overdue_only()
    }

    /// Whether the Filter leaves out every Task of the board `content`, while it is active.
    pub fn keeps_none(&self, content: &BoardContent) -> bool {
        self.is_active()
            && !content
                .tasks
                .iter()
                .any(|task| self.keeps(task, content.is_done(task)))
    }

    /// Whether `task`, at a Status that is `done` or not, is kept.
    pub fn keeps(&self, task: &Task, done: bool) -> bool {
        self.filter.is_exempt(&task.id)
            || (self.meets_all_but_overdue(task)
                && (!self.filter.overdue_only() || is_overdue(task, done, self.today)))
    }

    /// How many Tasks of the board `content` the Filter would keep with Overdue on, whether it
    /// is on or not: what the Overdue toggle counts.
    pub fn overdue_count(&self, content: &BoardContent) -> usize {
        content
            .tasks
            .iter()
            .filter(|task| {
                self.meets_all_but_overdue(task)
                    && is_overdue(task, content.is_done(task), self.today)
            })
            .count()
    }

    /// Whether `task` holds the search, has the Authorized User among its assignees while
    /// Assigned to me is on, its own, not those of its Subtasks, and meets the criteria picked.
    fn meets_all_but_overdue(&self, task: &Task) -> bool {
        let search = self.filter.folded_search();
        let named = search.is_empty() || self.name_holds(task, search);
        named
            && (!self.filter.assigned_to_me() || is_assigned(task, self.user_id))
            && self.meets_picked(task)
    }

    /// Whether `task` meets, for each property criteria are picked about, one of them.
    fn meets_picked(&self, task: &Task) -> bool {
        let picked = self.filter.picked();
        picked.iter().all(|criterion| {
            picked
                .iter()
                .any(|other| other.is_alike(criterion) && other.is_met_by(task))
        })
    }
}

impl TaskFilter<'_> {
    /// Whether the folded name of `task` holds `search`.
    fn name_holds(&self, task: &Task, search: &str) -> bool {
        let folded = self
            .folded_names
            .as_ref()
            .and_then(|names| names.0.get(&task.id));
        match folded {
            Some(name) => name.contains(search),
            None => fold(&task.name).contains(search),
        }
    }
}

/// Whether `task`, at a Status that is `done` or not, is past its due date on `today`.
pub fn is_overdue(task: &Task, done: bool, today: Date) -> bool {
    task_due_tone(task, done, today) == Some(DueTone::Overdue)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use clickup::{Priority, StatusKind, Tag, User};

    use super::*;
    use crate::features::board::due_date::today;
    use crate::features::board::fixtures::{status, status_of_kind, task, user, with_subtasks};
    use crate::session::Criterion;

    const DAY: Duration = Duration::from_secs(24 * 60 * 60);
    /// The id of the Authorized User of the tests.
    const ME: &str = "183";

    fn me() -> User {
        user(ME, "Maya Chen")
    }

    fn someone_else() -> User {
        user("7", "Theo Martin")
    }

    /// A Task named `name`.
    fn named(name: &str) -> Task {
        Task {
            name: name.to_owned(),
            ..task("a", "to do", 0.)
        }
    }

    /// The Task named `name`, due `days_ago` days before now.
    fn named_due(name: &str, days_ago: u32) -> Task {
        Task {
            due_date: Some(SystemTime::now() - DAY * days_ago),
            ..named(name)
        }
    }

    /// The Filter whose search holds `search` as typed.
    fn searching(search: &str) -> Filter {
        let mut filter = Filter::default();
        filter.set_search(search);
        filter
    }

    /// The Filter whose search holds `search`, keeping the Tasks past their due date alone.
    fn overdue_searching(search: &str) -> Filter {
        let mut filter = searching(search);
        filter.toggle_overdue();
        filter
    }

    /// The Filter keeping the Tasks assigned to the Authorized User alone.
    fn assigned_to_me() -> Filter {
        let mut filter = Filter::default();
        filter.toggle_assigned_to_me();
        filter
    }

    /// `task` assigned to `assignees`.
    fn assigned(task: Task, assignees: Vec<User>) -> Task {
        Task { assignees, ..task }
    }

    /// The Filter with `criteria` picked in its menu.
    fn picking(criteria: impl IntoIterator<Item = Criterion>) -> Filter {
        let mut filter = Filter::default();
        for criterion in criteria {
            filter.toggle_criterion(criterion);
        }
        filter
    }

    fn tag(name: &str) -> Tag {
        Tag {
            name: name.to_owned(),
            foreground: None,
            background: None,
        }
    }

    /// A Task that has the tags `names`.
    fn tagged(names: &[&str]) -> Task {
        Task {
            tags: names.iter().map(|name| tag(name)).collect(),
            ..named("Week grid")
        }
    }

    fn of_priority(priority: Option<Priority>) -> Task {
        Task {
            priority,
            ..named("Week grid")
        }
    }

    fn keeps(filter: &Filter, task: &Task) -> bool {
        TaskFilter::new(filter, ME, today()).keeps(task, false)
    }

    /// How many Tasks of a board holding `tasks`, all to do, the Overdue toggle counts under
    /// `filter`.
    fn overdue_counted(filter: &Filter, tasks: Vec<Task>) -> usize {
        let content = BoardContent {
            statuses: vec![status_of_kind("to do", StatusKind::Open)],
            tasks,
        };
        TaskFilter::new(filter, ME, today()).overdue_count(&content)
    }

    /// Whether `filter` keeps none of a board whose Tasks are `tasks`, all to do.
    fn keeps_none(filter: &Filter, tasks: Vec<Task>) -> bool {
        let content = BoardContent {
            statuses: vec![status("to do")],
            tasks,
        };
        TaskFilter::new(filter, ME, today()).keeps_none(&content)
    }

    #[test]
    fn the_search_matches_the_names_folded_ahead_rather_than_folding_them_again() {
        let task = named("Offline sync");
        let folded_ahead = FoldedNames(HashMap::from([(task.id.clone(), "week grid".to_owned())]));
        let filter = searching("week");

        let kept = TaskFilter::new(&filter, ME, today())
            .with_folded_names(Rc::new(folded_ahead))
            .keeps(&task, false);

        assert!(kept);
    }

    #[test]
    fn a_task_created_under_the_filter_is_kept_whatever_the_search() {
        let mut filter = searching("week");
        filter.exempt("a");

        assert!(keeps(&filter, &named("Offline sync")));
    }

    #[test]
    fn a_change_of_the_filter_no_longer_keeps_a_task_created_under_it() {
        let mut filter = searching("week");
        filter.exempt("a");

        filter.set_search("weeks");

        assert!(!keeps(&filter, &named("Offline sync")));
    }

    #[test]
    fn a_search_no_name_holds_keeps_none_of_the_tasks() {
        let tasks = vec![named("Offline sync"), named("Release notes")];

        assert!(keeps_none(&searching("week"), tasks));
    }

    #[test]
    fn a_search_one_name_holds_keeps_some_of_the_tasks() {
        let tasks = vec![named("Offline sync"), named("Week grid")];

        assert!(!keeps_none(&searching("week"), tasks));
    }

    #[test]
    fn an_empty_filter_does_not_count_as_keeping_none_of_an_empty_list() {
        assert!(!keeps_none(&Filter::default(), Vec::new()));
    }

    #[test]
    fn the_search_keeps_a_task_whose_name_holds_it_whatever_the_case() {
        assert!(keeps(&searching("api"), &named("API rate limits")));
    }

    #[test]
    fn the_search_keeps_a_task_whose_name_holds_it_with_accents() {
        assert!(keeps(&searching("echeance"), &named("Échéance du contrat")));
    }

    #[test]
    fn an_accented_search_keeps_a_task_whose_name_has_none() {
        assert!(keeps(&searching("Échéance"), &named("Echeance review")));
    }

    #[test]
    fn the_spaces_around_the_search_are_ignored() {
        assert!(keeps(&searching("  week "), &named("Calendar week grid")));
    }

    #[test]
    fn the_search_leaves_out_a_task_whose_name_does_not_hold_it() {
        assert!(!keeps(&searching("week"), &named("Offline sync")));
    }

    #[test]
    fn a_search_of_spaces_alone_keeps_every_task() {
        assert!(!TaskFilter::new(&searching("   "), ME, today()).is_active());
    }

    #[test]
    fn overdue_and_the_search_keep_a_late_task_that_holds_the_search() {
        assert!(keeps(
            &overdue_searching("week"),
            &named_due("Week grid", 3)
        ));
    }

    #[test]
    fn overdue_and_the_search_leave_out_a_late_task_without_the_search() {
        assert!(!keeps(
            &overdue_searching("week"),
            &named_due("Offline sync", 3)
        ));
    }

    #[test]
    fn overdue_and_the_search_leave_out_a_task_on_time_that_holds_the_search() {
        assert!(!keeps(&overdue_searching("week"), &named("Week grid")));
    }

    #[test]
    fn assigned_to_me_keeps_a_task_the_authorized_user_is_assigned_to() {
        let task = assigned(named("Week grid"), vec![someone_else(), me()]);

        assert!(keeps(&assigned_to_me(), &task));
    }

    #[test]
    fn assigned_to_me_leaves_out_a_task_only_a_subtask_of_which_is_assigned_to_them() {
        let parent = with_subtasks(
            named("Week grid"),
            &[("s", status_of_kind("to do", StatusKind::Open))],
        );
        let mut task = parent;
        task.subtask_list[0].task.assignees = vec![me()];

        assert!(!keeps(&assigned_to_me(), &task));
    }

    #[test]
    fn assigned_to_me_leaves_out_a_task_assigned_to_someone_else() {
        let task = assigned(named("Week grid"), vec![someone_else()]);

        assert!(!keeps(&assigned_to_me(), &task));
    }

    #[test]
    fn assigned_to_me_leaves_out_a_task_assigned_to_nobody() {
        assert!(!keeps(&assigned_to_me(), &named("Week grid")));
    }

    #[test]
    fn assigned_to_me_is_a_filter_that_leaves_tasks_out() {
        assert!(TaskFilter::new(&assigned_to_me(), ME, today()).is_active());
    }

    #[test]
    fn assigned_to_me_and_the_search_leave_out_a_task_of_theirs_without_the_search() {
        let mut filter = assigned_to_me();
        filter.set_search("week");
        let task = assigned(named("Offline sync"), vec![me()]);

        assert!(!keeps(&filter, &task));
    }

    #[test]
    fn assigned_to_me_and_overdue_keep_a_late_task_of_theirs() {
        let mut filter = assigned_to_me();
        filter.toggle_overdue();
        let task = assigned(named_due("Offline sync", 3), vec![me()]);

        assert!(keeps(&filter, &task));
    }

    #[test]
    fn a_picked_criterion_is_a_filter_that_leaves_tasks_out() {
        let filter = picking([Criterion::Tag(None)]);

        assert!(TaskFilter::new(&filter, ME, today()).is_active());
    }

    #[test]
    fn two_picked_priorities_keep_the_tasks_of_either() {
        let filter = picking([
            Criterion::Priority(Some(Priority::Urgent)),
            Criterion::Priority(Some(Priority::High)),
        ]);
        let kept = [
            Some(Priority::Urgent),
            Some(Priority::High),
            Some(Priority::Low),
            None,
        ]
        .map(|priority| keeps(&filter, &of_priority(priority)));

        assert_eq!(kept, [true, true, false, false]);
    }

    #[test]
    fn no_priority_keeps_the_tasks_of_none_alone() {
        let filter = picking([Criterion::Priority(None)]);

        assert!(keeps(&filter, &of_priority(None)));
        assert!(!keeps(&filter, &of_priority(Some(Priority::Low))));
    }

    #[test]
    fn a_picked_assignee_keeps_the_tasks_they_are_among_the_assignees_of() {
        let filter = picking([Criterion::Assignee(Some(someone_else()))]);

        assert!(keeps(
            &filter,
            &assigned(named("a"), vec![me(), someone_else()])
        ));
        assert!(!keeps(&filter, &assigned(named("a"), vec![me()])));
    }

    #[test]
    fn unassigned_keeps_the_tasks_assigned_to_nobody_alone() {
        let filter = picking([Criterion::Assignee(None)]);

        assert!(keeps(&filter, &named("a")));
        assert!(!keeps(&filter, &assigned(named("a"), vec![me()])));
    }

    #[test]
    fn a_picked_tag_keeps_the_tasks_that_have_it_whatever_its_case() {
        let filter = picking([Criterion::Tag(Some(tag("bug")))]);

        assert!(keeps(&filter, &tagged(&["ui", "Bug"])));
        assert!(!keeps(&filter, &tagged(&["ui"])));
    }

    #[test]
    fn criteria_about_two_properties_keep_the_tasks_that_meet_both() {
        let filter = picking([
            Criterion::Tag(Some(tag("bug"))),
            Criterion::Assignee(Some(me())),
        ]);

        assert!(keeps(&filter, &assigned(tagged(&["bug"]), vec![me()])));
        assert!(!keeps(&filter, &tagged(&["bug"])));
        assert!(!keeps(&filter, &assigned(tagged(&["ui"]), vec![me()])));
    }

    #[test]
    fn a_criterion_picked_twice_is_taken_off() {
        let bug = Criterion::Tag(Some(tag("bug")));

        assert_eq!(picking([bug.clone(), bug]), Filter::default());
    }

    #[test]
    fn the_overdue_count_counts_the_late_tasks_the_picked_criteria_keep() {
        let filter = picking([Criterion::Assignee(Some(someone_else()))]);
        let tasks = vec![
            assigned(named_due("Week grid", 3), vec![me()]),
            assigned(named_due("Offline sync", 2), vec![someone_else()]),
        ];

        assert_eq!(overdue_counted(&filter, tasks), 1);
    }

    #[test]
    fn the_overdue_count_counts_every_late_task_while_no_criterion_is_on() {
        let tasks = vec![
            named_due("Week grid", 3),
            named_due("Offline sync", 2),
            named("Release notes"),
        ];

        assert_eq!(overdue_counted(&Filter::default(), tasks), 2);
    }

    #[test]
    fn the_overdue_count_counts_the_late_tasks_the_search_keeps() {
        let tasks = vec![
            named_due("Week grid", 3),
            named_due("Offline sync", 2),
            named("Week numbers"),
        ];

        assert_eq!(overdue_counted(&searching("week"), tasks), 1);
    }

    #[test]
    fn the_overdue_count_counts_the_late_tasks_of_the_authorized_user_under_assigned_to_me() {
        let tasks = vec![
            assigned(named_due("Week grid", 3), vec![me()]),
            assigned(named_due("Offline sync", 2), vec![someone_else()]),
            named_due("Release notes", 1),
            assigned(named("Week numbers"), vec![me()]),
        ];

        assert_eq!(overdue_counted(&assigned_to_me(), tasks), 1);
    }

    #[test]
    fn the_overdue_count_stays_the_same_once_overdue_is_on() {
        let tasks = vec![named_due("Week grid", 3), named("Release notes")];

        assert_eq!(overdue_counted(&overdue_searching(""), tasks), 1);
    }
}
