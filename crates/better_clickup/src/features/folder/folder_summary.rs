//! What the header of the Folder page says across its Lists: how many Tasks are overdue, assigned
//! to nobody and done, where they are, and who works in the Folder. Worked out once each time a
//! List of the Folder loads, from the digests of the Lists, rather than on every frame.

use std::cmp::Reverse;
use std::collections::HashSet;

use clickup::User;

use super::digest::ListDigest;

/// How many Lists a note names before it counts the others.
const NAMED_LISTS: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderSummary {
    pub overdue: usize,
    /// Where the overdue Tasks are, such as "2 in Bugs, 1 in Sprint 14".
    pub overdue_note: String,
    pub unassigned: usize,
    /// Out of how many open Tasks, and the List that has the most, such as "of 43 open, 8 in
    /// Backlog".
    pub unassigned_note: String,
    pub done: usize,
    /// Out of how many Tasks, such as "of 52 Tasks".
    pub done_note: String,
    /// Everyone assigned to a Task of the Folder, each once, List after List.
    pub members: Vec<User>,
}

impl FolderSummary {
    /// The summary of the Lists `lists` of a Folder, each by its name with its digest.
    pub fn of<'a>(lists: &[(&'a str, &'a ListDigest)]) -> Self {
        let sum = |count: fn(&ListDigest) -> usize| lists.iter().map(|(_, d)| count(d)).sum();
        let (overdue, unassigned, open, done, total): (usize, usize, usize, usize, usize) = (
            sum(ListDigest::overdue),
            sum(|digest| digest.unassigned),
            sum(ListDigest::open),
            sum(ListDigest::done),
            sum(ListDigest::total),
        );
        Self {
            overdue,
            overdue_note: overdue_note(lists),
            unassigned,
            unassigned_note: unassigned_note(lists, open),
            done,
            done_note: format!("of {total} {}", tasks_word(total)),
            members: members(lists),
        }
    }
}

/// Where the overdue Tasks are, the Lists with the most first.
fn overdue_note(lists: &[(&str, &ListDigest)]) -> String {
    let mut late: Vec<(&str, usize)> = lists
        .iter()
        .map(|(name, digest)| (*name, digest.overdue()))
        .filter(|(_, count)| *count > 0)
        .collect();
    if late.is_empty() {
        return "Nothing past its due date".to_owned();
    }
    late.sort_by_key(|(_, count)| Reverse(*count));
    let mut note = late
        .iter()
        .take(NAMED_LISTS)
        .map(|(name, count)| format!("{count} in {name}"))
        .collect::<Vec<_>>()
        .join(", ");
    let others = late.len().saturating_sub(NAMED_LISTS);
    if others > 0 {
        note.push_str(&format!(" and {others} more {}", lists_word(others)));
    }
    note
}

/// Out of how many `open` Tasks, with the List that has the most assigned to nobody when the
/// Folder has several.
fn unassigned_note(lists: &[(&str, &ListDigest)], open: usize) -> String {
    let most = lists
        .iter()
        .filter(|(_, digest)| digest.unassigned > 0)
        .max_by_key(|(_, digest)| digest.unassigned);
    match most {
        Some((name, digest)) if lists.len() > 1 => {
            format!("of {open} open, {} in {name}", digest.unassigned)
        }
        _ => format!("of {open} open"),
    }
}

fn members(lists: &[(&str, &ListDigest)]) -> Vec<User> {
    let mut seen = HashSet::new();
    lists
        .iter()
        .flat_map(|(_, digest)| &digest.assignees)
        .filter(|user| seen.insert(user.id.as_str()))
        .cloned()
        .collect()
}

fn tasks_word(count: usize) -> &'static str {
    if count == 1 { "Task" } else { "Tasks" }
}

fn lists_word(count: usize) -> &'static str {
    if count == 1 { "List" } else { "Lists" }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::features::folder::digest::tests::{TODAY, assigned, board, due, task, user};

    fn digest(tasks: Vec<clickup::Task>) -> ListDigest {
        ListDigest::of(&board(tasks), TODAY)
    }

    fn late(id: &str) -> clickup::Task {
        due(task(id, "to do"), date(2026, 12, 1))
    }

    #[test]
    fn names_the_lists_with_the_most_overdue_tasks_first() {
        let sprint = digest(vec![late("a")]);
        let bugs = digest(vec![late("b"), late("c")]);

        let summary = FolderSummary::of(&[("Sprint 14", &sprint), ("Bugs", &bugs)]);

        assert_eq!(summary.overdue, 3);
        assert_eq!(summary.overdue_note, "2 in Bugs, 1 in Sprint 14");
    }

    #[test]
    fn counts_the_lists_with_overdue_tasks_past_the_ones_named() {
        let one = digest(vec![late("a")]);

        let summary = FolderSummary::of(&[("A", &one), ("B", &one), ("C", &one)]);

        assert_eq!(summary.overdue_note, "1 in A, 1 in B and 1 more List");
    }

    #[test]
    fn says_when_nothing_is_overdue() {
        let summary = FolderSummary::of(&[("A", &digest(vec![task("a", "to do")]))]);

        assert_eq!(summary.overdue_note, "Nothing past its due date");
    }

    #[test]
    fn names_the_list_with_the_most_tasks_assigned_to_nobody() {
        let sprint = digest(vec![
            assigned(task("a", "to do"), user("1")),
            task("b", "doing"),
        ]);
        let backlog = digest(vec![task("c", "to do"), task("d", "to do")]);

        let summary = FolderSummary::of(&[("Sprint 14", &sprint), ("Backlog", &backlog)]);

        assert_eq!(summary.unassigned, 3);
        assert_eq!(summary.unassigned_note, "of 4 open, 2 in Backlog");
    }

    #[test]
    fn counts_the_done_tasks_out_of_all() {
        let list = digest(vec![task("a", "shipped"), task("b", "to do")]);

        let summary = FolderSummary::of(&[("A", &list)]);

        assert_eq!(
            (summary.done, summary.done_note.as_str()),
            (1, "of 2 Tasks")
        );
    }

    #[test]
    fn lists_every_member_once_across_the_lists() {
        let first = digest(vec![assigned(task("a", "to do"), user("1"))]);
        let second = digest(vec![assigned(
            assigned(task("b", "to do"), user("2")),
            user("1"),
        )]);

        let summary = FolderSummary::of(&[("A", &first), ("B", &second)]);

        let ids: Vec<&str> = summary
            .members
            .iter()
            .map(|user| user.id.as_str())
            .collect();
        assert_eq!(ids, ["1", "2"]);
    }
}
