//! The Status history of the selected Task: read once it opens, and again once its Status
//! changes, here or in ClickUp. A Task opened again shows its history at once while it is read
//! again. A history ClickUp does not give, such as in a Workspace that does not record the time
//! in Status, reads as empty: the activity shows without it.

use std::collections::HashMap;

use clickup::StatusVisit;
use gpui_kit::Task;

#[derive(Default)]
pub(super) struct StatusHistoryRead {
    /// The Task whose history `visits` holds or is read for.
    task_id: Option<String>,
    /// The Status the Task was at when its history was last asked for.
    asked_at: Option<String>,
    /// The history of the Task, once it is read or recalled.
    visits: Option<Vec<StatusVisit>>,
    /// The read in flight. Another Task replaces it, which discards the older answer.
    read: Option<Task<()>>,
    /// The histories of the Tasks read before, by their id.
    recalled: HashMap<String, Vec<StatusVisit>>,
}

impl StatusHistoryRead {
    /// The history of the Task `task_id`, once read or recalled.
    pub(super) fn of(&self, task_id: &str) -> Option<&[StatusVisit]> {
        if self.task_id.as_deref() != Some(task_id) {
            return None;
        }
        self.visits.as_deref()
    }

    /// Whether the history of the Task `task_id`, now at the Status `status`, should be read:
    /// it is another Task than the one last read, or its Status changed since, and no read is in
    /// flight for it.
    pub(super) fn needs_read(&self, task_id: &str, status: &str) -> bool {
        if self.task_id.as_deref() != Some(task_id) {
            return true;
        }
        self.read.is_none() && self.asked_at.as_deref() != Some(status)
    }

    /// Notes that `read` reads the history of the Task `task_id`, at the Status `status`.
    /// Another Task shows its history as last read meanwhile, if it was.
    pub(super) fn start(&mut self, task_id: &str, status: &str, read: Task<()>) {
        if self.task_id.as_deref() != Some(task_id) {
            self.visits = self.recalled.get(task_id).cloned();
            self.task_id = Some(task_id.to_owned());
        }
        self.asked_at = Some(status.to_owned());
        self.read = Some(read);
    }

    /// Takes in `visits`, the history of the Task `task_id`, and returns whether it shows
    /// something else. An answer for another Task than the one read now changes nothing.
    pub(super) fn finish(&mut self, task_id: &str, visits: Vec<StatusVisit>) -> bool {
        if self.task_id.as_deref() != Some(task_id) {
            return false;
        }
        self.read = None;
        let changed = self.visits.as_ref() != Some(&visits);
        self.recalled.insert(task_id.to_owned(), visits.clone());
        self.visits = Some(visits);
        changed
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::*;

    fn visit(status: &str, minutes: u64) -> StatusVisit {
        StatusVisit {
            status: status.to_owned(),
            color: None,
            since: SystemTime::UNIX_EPOCH + Duration::from_secs(minutes * 60),
        }
    }

    /// A history read for the Task `task_id` at `status`, answered with `visits`.
    fn read(task_id: &str, status: &str, visits: Vec<StatusVisit>) -> StatusHistoryRead {
        let mut history = StatusHistoryRead::default();
        history.start(task_id, status, Task::ready(()));
        history.finish(task_id, visits);
        history
    }

    #[test]
    fn a_task_never_read_needs_its_history_read() {
        let history = StatusHistoryRead::default();

        assert!(history.needs_read("a", "open"));
    }

    #[test]
    fn a_task_read_at_its_status_needs_no_other_read() {
        let history = read("a", "open", vec![visit("open", 0)]);

        assert!(!history.needs_read("a", "open"));
    }

    #[test]
    fn a_task_whose_status_changed_since_its_read_needs_another() {
        let history = read("a", "open", vec![visit("open", 0)]);

        assert!(history.needs_read("a", "done"));
    }

    #[test]
    fn a_task_whose_read_is_in_flight_needs_no_other() {
        let mut history = StatusHistoryRead::default();
        history.start("a", "open", Task::ready(()));

        assert!(!history.needs_read("a", "done"));
    }

    #[test]
    fn a_task_opened_again_shows_its_history_while_it_is_read_again() {
        let mut history = read("a", "open", vec![visit("open", 0)]);
        history.start("b", "open", Task::ready(()));
        history.finish("b", Vec::new());

        history.start("a", "open", Task::ready(()));

        assert_eq!(history.of("a"), Some([visit("open", 0)].as_slice()));
    }

    #[test]
    fn the_answer_for_a_task_no_longer_read_changes_nothing() {
        let mut history = StatusHistoryRead::default();
        history.start("a", "open", Task::ready(()));
        history.start("b", "open", Task::ready(()));

        let changed = history.finish("a", vec![visit("open", 0)]);

        assert_eq!((changed, history.of("b")), (false, None));
    }

    #[test]
    fn the_same_history_read_again_shows_nothing_else() {
        let mut history = read("a", "open", vec![visit("open", 0)]);
        history.start("a", "done", Task::ready(()));

        assert!(!history.finish("a", vec![visit("open", 0)]));
    }
}
