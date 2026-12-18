//! Which Tasks the Filter of the open List keeps, the same in the Board view and the List view:
//! a Task is kept when its name holds the search, whatever the case and the accents, and it meets
//! every criterion switched on.

use clickup::{BoardContent, Status, Task};
use jiff::civil::Date;

use crate::features::board::due_date::{DueTone, task_due_tone};
use crate::fold::fold;
use crate::session::Filter;

/// The Filter of a List, applied to its Tasks on `today`.
#[derive(Clone, Copy)]
pub struct TaskFilter<'a> {
    filter: &'a Filter,
    today: Date,
}

impl<'a> TaskFilter<'a> {
    pub fn new(filter: &'a Filter, today: Date) -> Self {
        Self { filter, today }
    }

    /// Whether the Filter leaves out any Task.
    pub fn is_active(&self) -> bool {
        !self.filter.folded_search().is_empty() || self.filter.overdue_only()
    }

    /// Whether the Filter leaves out every Task of the board `content`, while it is active.
    pub fn keeps_none(&self, content: &BoardContent) -> bool {
        self.is_active()
            && !content.tasks.iter().any(|task| {
                let done = content.status_of(task).is_some_and(Status::is_done);
                self.keeps(task, done)
            })
    }

    /// Whether `task`, at a Status that is `done` or not, is kept.
    pub fn keeps(&self, task: &Task, done: bool) -> bool {
        let search = self.filter.folded_search();
        let named = search.is_empty() || fold(&task.name).contains(search);
        named && (!self.filter.overdue_only() || is_overdue(task, done, self.today))
    }
}

/// Whether `task`, at a Status that is `done` or not, is past its due date on `today`.
pub fn is_overdue(task: &Task, done: bool, today: Date) -> bool {
    task_due_tone(task, done, today) == Some(DueTone::Overdue)
}

/// How many Tasks of the board `content` are past their due date on `today`.
pub fn overdue_count(content: &BoardContent, today: Date) -> usize {
    content
        .tasks
        .iter()
        .filter(|task| {
            let done = content.status_of(task).is_some_and(Status::is_done);
            is_overdue(task, done, today)
        })
        .count()
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::*;
    use crate::features::board::due_date::today;
    use crate::features::board::fixtures::{status, task};

    const DAY: Duration = Duration::from_secs(24 * 60 * 60);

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

    fn keeps(filter: &Filter, task: &Task) -> bool {
        TaskFilter::new(filter, today()).keeps(task, false)
    }

    /// Whether `filter` keeps none of a board whose Tasks are `tasks`, all to do.
    fn keeps_none(filter: &Filter, tasks: Vec<Task>) -> bool {
        let content = BoardContent {
            statuses: vec![status("to do")],
            tasks,
        };
        TaskFilter::new(filter, today()).keeps_none(&content)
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
        assert!(!TaskFilter::new(&searching("   "), today()).is_active());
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
}
