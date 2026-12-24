//! Which criteria the Filter menu lists for a query: every priority, then the people and the tags
//! the Tasks of the board have, by name, each group ending with the Tasks that have none.

use std::collections::HashSet;

use clickup::{Priority, Tag, Task, User};
use gpui_kit::SharedString;

use crate::features::board::task_parts::priority_label;
use crate::fold::fold;
use crate::session::{Criterion, Filter};

const PRIORITIES: [Priority; 4] = [
    Priority::Urgent,
    Priority::High,
    Priority::Normal,
    Priority::Low,
];

/// A criterion the menu lists, and whether the Filter has it picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownCriterion {
    pub criterion: Criterion,
    pub picked: bool,
}

/// The criteria the menu lists, as of the last change of the board, the Filter or the query.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    criteria: Vec<ShownCriterion>,
    query: SharedString,
}

impl Shown {
    /// The criteria `tasks` can be kept by whose name holds `query`, whatever the case, the
    /// accents and the spaces around it. One that `filter` has picked stays listed once no Task
    /// has it, so that it can be taken off.
    pub fn of(tasks: &[Task], filter: &Filter, query: &str) -> Self {
        let query = query.trim();
        let needle = fold(query);
        let criteria = priorities()
            .chain(assignees(tasks, filter.picked()))
            .chain(tags(tasks, filter.picked()))
            .filter(|criterion| fold(criterion_label(criterion)).contains(&needle))
            .map(|criterion| ShownCriterion {
                picked: filter.is_picked(&criterion),
                criterion,
            })
            .collect();
        Self {
            criteria,
            query: query.to_owned().into(),
        }
    }

    pub fn criteria(&self) -> &[ShownCriterion] {
        &self.criteria
    }

    pub fn query(&self) -> &SharedString {
        &self.query
    }

    pub fn len(&self) -> usize {
        self.criteria.len()
    }

    pub fn get(&self, index: usize) -> Option<&ShownCriterion> {
        self.criteria.get(index)
    }
}

/// What the menu calls `criterion`.
pub fn criterion_label(criterion: &Criterion) -> &str {
    match criterion {
        Criterion::Priority(Some(priority)) => priority_label(*priority),
        Criterion::Priority(None) => "No priority",
        Criterion::Assignee(Some(user)) => &user.username,
        Criterion::Assignee(None) => "Unassigned",
        Criterion::Tag(Some(tag)) => &tag.name,
        Criterion::Tag(None) => "No tag",
    }
}

fn priorities() -> impl Iterator<Item = Criterion> {
    PRIORITIES
        .into_iter()
        .map(Some)
        .chain([None])
        .map(Criterion::Priority)
}

/// The people `tasks` are assigned to and those `picked`, by name, then nobody.
fn assignees(tasks: &[Task], picked: &[Criterion]) -> impl Iterator<Item = Criterion> {
    let picked = picked.iter().filter_map(|criterion| match criterion {
        Criterion::Assignee(user) => user.as_ref(),
        _ => None,
    });
    let mut seen = HashSet::new();
    let mut users: Vec<&User> = tasks
        .iter()
        .flat_map(|task| &task.assignees)
        .chain(picked)
        .filter(|user| seen.insert(user.id.as_str()))
        .collect();
    users.sort_by_cached_key(|user| fold(&user.username));
    let users: Vec<User> = users.into_iter().cloned().collect();
    users
        .into_iter()
        .map(Some)
        .chain([None])
        .map(Criterion::Assignee)
}

/// The tags `tasks` have and those `picked`, by name, then none; nothing at all in a List
/// without tags.
fn tags(tasks: &[Task], picked: &[Criterion]) -> impl Iterator<Item = Criterion> {
    let is_none_picked = picked.contains(&Criterion::Tag(None));
    let picked = picked.iter().filter_map(|criterion| match criterion {
        Criterion::Tag(tag) => tag.as_ref(),
        _ => None,
    });
    let mut seen = HashSet::new();
    let mut tags: Vec<&Tag> = tasks
        .iter()
        .flat_map(|task| &task.tags)
        .chain(picked)
        .filter(|tag| seen.insert(tag.name.to_ascii_lowercase()))
        .collect();
    tags.sort_by_cached_key(|tag| fold(&tag.name));
    let tags: Vec<Tag> = tags.into_iter().cloned().collect();
    let none = (is_none_picked || !tags.is_empty()).then_some(None);
    tags.into_iter().map(Some).chain(none).map(Criterion::Tag)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::board::fixtures::{task, user};

    fn tag(name: &str) -> Tag {
        Tag {
            name: name.to_owned(),
            foreground: None,
            background: None,
        }
    }

    /// Two Tasks: one of Théo and Ada tagged "ui", the other of Ada tagged "bug" and "UI".
    fn tasks() -> Vec<Task> {
        let mut a = task("a", "to do", 0.);
        a.assignees = vec![user("7", "Théo"), user("1", "Ada")];
        a.tags = vec![tag("ui")];
        let mut b = task("b", "to do", 1.);
        b.assignees = vec![user("1", "Ada")];
        b.tags = vec![tag("bug"), tag("UI")];
        vec![a, b]
    }

    fn labels(shown: &Shown) -> Vec<&str> {
        shown
            .criteria()
            .iter()
            .map(|shown| criterion_label(&shown.criterion))
            .collect()
    }

    #[test]
    fn lists_the_priorities_then_the_people_and_the_tags_of_the_tasks_once_each_by_name() {
        let shown = Shown::of(&tasks(), &Filter::default(), "");

        assert_eq!(
            labels(&shown),
            [
                "Urgent",
                "High",
                "Normal",
                "Low",
                "No priority",
                "Ada",
                "Théo",
                "Unassigned",
                "bug",
                "ui",
                "No tag"
            ]
        );
    }

    #[test]
    fn a_list_without_tags_offers_none_to_keep_tasks_by() {
        let shown = Shown::of(&[task("a", "to do", 0.)], &Filter::default(), "tag");

        assert!(labels(&shown).is_empty());
    }

    #[test]
    fn a_query_keeps_the_names_that_hold_it_whatever_the_case_and_the_accents() {
        let shown = Shown::of(&tasks(), &Filter::default(), " THEO ");

        assert_eq!(labels(&shown), ["Théo"]);
    }

    #[test]
    fn a_picked_tag_no_task_has_any_more_stays_listed_as_picked() {
        let mut filter = Filter::default();
        filter.toggle_criterion(Criterion::Tag(Some(tag("gone"))));

        let shown = Shown::of(&tasks(), &filter, "gone");

        assert_eq!(shown.get(0).map(|shown| shown.picked), Some(true));
    }
}
