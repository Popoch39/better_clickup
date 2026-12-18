//! The Tasks the user checked in the List view, to change them all at once from the bulk bar. A
//! Task stays checked as it moves from one group to another, and is forgotten once it leaves the
//! board.

use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;

/// How many of the Tasks of a group are checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupCheck {
    None,
    Some,
    All,
}

#[derive(Default)]
pub struct TaskChecks {
    checked: BTreeSet<String>,
    /// The checked Tasks as a list, made again at each change: the bulk bar reads it on every
    /// frame it draws.
    ids: Rc<[String]>,
}

impl TaskChecks {
    pub fn contains(&self, task_id: &str) -> bool {
        self.checked.contains(task_id)
    }

    /// The ids of the checked Tasks.
    pub fn ids(&self) -> Rc<[String]> {
        self.ids.clone()
    }

    /// Checks the Task `task_id`, or unchecks it when it is checked.
    pub fn toggle(&mut self, task_id: &str) {
        if !self.checked.remove(task_id) {
            self.checked.insert(task_id.to_owned());
        }
        self.list_again();
    }

    /// Checks every Task of `task_ids` when `checked`, unchecks them otherwise. Returns
    /// whether that changed anything.
    pub fn set<'a>(&mut self, task_ids: impl IntoIterator<Item = &'a str>, checked: bool) -> bool {
        let mut changed = false;
        for task_id in task_ids {
            changed |= if checked {
                self.checked.insert(task_id.to_owned())
            } else {
                self.checked.remove(task_id)
            };
        }
        if changed {
            self.list_again();
        }
        changed
    }

    /// Unchecks every Task, and returns whether any was checked.
    pub fn clear(&mut self) -> bool {
        if self.checked.is_empty() {
            return false;
        }
        self.checked.clear();
        self.list_again();
        true
    }

    /// How many of `task_ids`, the Tasks of a group, are checked: none for an empty group.
    pub fn of_group(&self, task_ids: &[Arc<str>]) -> GroupCheck {
        if self.checked.is_empty() {
            return GroupCheck::None;
        }
        let checked = task_ids
            .iter()
            .filter(|task_id| self.contains(task_id))
            .count();
        match checked {
            0 => GroupCheck::None,
            count if count == task_ids.len() => GroupCheck::All,
            _ => GroupCheck::Some,
        }
    }

    fn list_again(&mut self) {
        self.ids = self.checked.iter().cloned().collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(ids: &[&str]) -> Vec<Arc<str>> {
        ids.iter().map(|&id| Arc::from(id)).collect()
    }

    #[test]
    fn toggling_a_task_checks_it_then_unchecks_it() {
        let mut checks = TaskChecks::default();

        checks.toggle("a");
        assert!(checks.contains("a"));

        checks.toggle("a");
        assert!(!checks.contains("a"));
    }

    #[test]
    fn the_ids_follow_the_checks() {
        let mut checks = TaskChecks::default();

        checks.set(["b", "a"], true);
        checks.toggle("b");

        assert_eq!(&*checks.ids(), ["a"]);
    }

    #[test]
    fn checking_a_group_checks_each_of_its_tasks_once() {
        let mut checks = TaskChecks::default();
        checks.toggle("a");

        checks.set(["a", "b"], true);

        assert_eq!(checks.ids().len(), 2);
    }

    #[test]
    fn checking_what_is_already_checked_changes_nothing() {
        let mut checks = TaskChecks::default();
        checks.set(["a"], true);

        assert!(!checks.set(["a"], true));
    }

    #[test]
    fn clearing_unchecks_every_task() {
        let mut checks = TaskChecks::default();
        checks.set(["a", "b"], true);

        checks.clear();

        assert!(checks.ids().is_empty());
    }

    #[test]
    fn a_group_is_partly_checked_while_some_of_its_tasks_are() {
        let mut checks = TaskChecks::default();
        checks.toggle("a");

        assert_eq!(checks.of_group(&group(&["a", "b"])), GroupCheck::Some);
    }

    #[test]
    fn a_group_is_checked_once_all_its_tasks_are() {
        let mut checks = TaskChecks::default();
        checks.set(["a", "b"], true);

        assert_eq!(checks.of_group(&group(&["a", "b"])), GroupCheck::All);
    }

    #[test]
    fn an_empty_group_is_not_checked() {
        let checks = TaskChecks::default();

        assert_eq!(checks.of_group(&[]), GroupCheck::None);
    }
}
