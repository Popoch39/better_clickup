//! The Tasks of a board grouped by Status, in the order the columns show them.

use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use clickup::{BoardContent, Status, Task};

/// The Tasks of the board at the Status `status`, in board order, as its column shows them.
#[cfg(test)]
pub fn tasks_at<'a>(content: &'a BoardContent, status: &Status) -> Vec<&'a Task> {
    content
        .tasks
        .iter()
        .filter(|task| task.status == status.name)
        .collect()
}

/// A card of a column: a Task at its Status, or one that has just left the board from it.
pub struct ColumnCard<'a> {
    pub task: &'a Task,
    /// Where the Task is among the Tasks of the board; none for a Task leaving it.
    pub place: Option<usize>,
}

/// The cards of the column of the Status `status`: its Tasks in board order, with the Tasks
/// `departures` that left from it at the place they had.
pub fn cards_at<'a>(
    content: &'a BoardContent,
    departures: &'a [Task],
    status: &Status,
) -> Vec<ColumnCard<'a>> {
    let mut cards: Vec<ColumnCard<'a>> = content
        .tasks
        .iter()
        .enumerate()
        .filter(|(_, task)| task.status == status.name)
        .map(|(place, task)| ColumnCard {
            task,
            place: Some(place),
        })
        .collect();
    for task in departures.iter().filter(|task| task.status == status.name) {
        let place = cards.partition_point(|card| card.task.order_index <= task.order_index);
        cards.insert(place, ColumnCard { task, place: None });
    }
    cards
}

/// A card of a column as the column keeps it from one change of the board to the next, so that
/// a frame of the column does not go through the whole board again.
#[derive(Clone, Debug)]
pub enum CardSlot {
    /// The Task `task_id`, at the Status, at `place` among the Tasks of the board when the
    /// column last read it.
    Shown { task_id: Arc<str>, place: usize },
    /// A Task that has just left the board, as the board had it, while its card folds away.
    Leaving(Rc<Task>),
}

impl CardSlot {
    pub fn task_id(&self) -> &str {
        match self {
            Self::Shown { task_id, .. } => task_id,
            Self::Leaving(task) => &task.id,
        }
    }

    /// Whether the two slots hold the same card: the same Task, leaving or not. A card that
    /// stays keeps the height measured for it.
    fn same_card(&self, other: &Self) -> bool {
        self.task_id() == other.task_id()
            && matches!(self, Self::Leaving(_)) == matches!(other, Self::Leaving(_))
    }
}

/// The slots of the cards of the column of the Status `status`, as [`cards_at`] gives them.
pub fn card_slots(content: &BoardContent, departures: &[Task], status: &Status) -> Vec<CardSlot> {
    cards_at(content, departures, status)
        .into_iter()
        .map(|card| match card.place {
            Some(place) => CardSlot::Shown {
                task_id: card.task.id.as_str().into(),
                place,
            },
            None => CardSlot::Leaving(Rc::new(card.task.clone())),
        })
        .collect()
}

/// What changed from the cards `old` to the cards `new`: the range of `old` that gave way, and
/// how many cards came in its place. None when the column holds the same cards.
pub fn changed_cards(old: &[CardSlot], new: &[CardSlot]) -> Option<(Range<usize>, usize)> {
    let same = |(old, new): &(&CardSlot, &CardSlot)| old.same_card(new);
    let before = old.iter().zip(new).take_while(same).count();
    if before == old.len() && before == new.len() {
        return None;
    }
    let after = old[before..]
        .iter()
        .rev()
        .zip(new[before..].iter().rev())
        .take_while(same)
        .count();
    Some((before..old.len() - after, new.len() - before - after))
}

/// Puts `task` among the Tasks of the board at the place of its order index. The board is in
/// order index order; a Task at the same index as others comes after them, as ClickUp lists Tasks
/// of equal index in the order they come.
pub fn insert_in_order(content: &mut BoardContent, task: Task) {
    let place = content
        .tasks
        .partition_point(|shown| shown.order_index <= task.order_index);
    content.tasks.insert(place, task);
}

/// The Tasks at one Status, as one column shows them.
#[cfg(test)]
pub struct TasksAtStatus<'a> {
    pub status: &'a Status,
    pub tasks: Vec<&'a Task>,
}

/// One entry per Status of the board, in its order, each with the Tasks at it in board order.
/// A Status no Task is at keeps its entry, so that its column shows.
#[cfg(test)]
pub fn tasks_by_status(content: &BoardContent) -> Vec<TasksAtStatus<'_>> {
    content
        .statuses
        .iter()
        .map(|status| TasksAtStatus {
            status,
            tasks: tasks_at(content, status),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::board::fixtures::{status, task};

    /// Each column as its Status name and the ids of its Tasks.
    fn summary(content: &BoardContent) -> Vec<(&str, Vec<&str>)> {
        tasks_by_status(content)
            .into_iter()
            .map(|column| {
                let ids = column.tasks.iter().map(|task| task.id.as_str()).collect();
                (column.status.name.as_str(), ids)
            })
            .collect()
    }

    #[test]
    fn gives_each_status_its_tasks_in_board_order() {
        let content = BoardContent {
            statuses: vec![status("to do"), status("in progress"), status("done")],
            tasks: vec![
                task("a", "done", 1.),
                task("b", "to do", 2.),
                task("c", "done", 3.),
                task("d", "in progress", 4.),
                task("e", "to do", 5.),
            ],
        };

        let expected = vec![
            ("to do", vec!["b", "e"]),
            ("in progress", vec!["d"]),
            ("done", vec!["a", "c"]),
        ];
        assert_eq!(summary(&content), expected);
    }

    #[test]
    fn puts_the_tasks_leaving_a_column_at_their_place_among_its_tasks() {
        let content = BoardContent {
            statuses: vec![status("to do"), status("in progress")],
            tasks: vec![task("a", "to do", 1.), task("c", "to do", 3.)],
        };
        let departures = [task("b", "to do", 2.), task("x", "in progress", 4.)];

        let cards: Vec<(&str, bool)> = cards_at(&content, &departures, &content.statuses[0])
            .iter()
            .map(|card| (card.task.id.as_str(), card.place.is_none()))
            .collect();

        assert_eq!(cards, [("a", false), ("b", true), ("c", false)]);
    }

    #[test]
    fn keeps_the_statuses_no_task_is_at() {
        let content = BoardContent {
            statuses: vec![status("to do"), status("in progress"), status("done")],
            tasks: vec![task("a", "in progress", 1.)],
        };

        let expected = vec![
            ("to do", vec![]),
            ("in progress", vec!["a"]),
            ("done", vec![]),
        ];
        assert_eq!(summary(&content), expected);
    }

    fn shown(ids: &[&str]) -> Vec<CardSlot> {
        ids.iter()
            .enumerate()
            .map(|(place, id)| CardSlot::Shown {
                task_id: (*id).into(),
                place,
            })
            .collect()
    }

    #[test]
    fn the_same_cards_change_nothing() {
        assert_eq!(
            changed_cards(&shown(&["a", "b"]), &shown(&["a", "b"])),
            None
        );
    }

    #[test]
    fn a_card_that_came_is_the_only_one_to_measure() {
        let changed = changed_cards(&shown(&["a", "b", "c"]), &shown(&["a", "x", "b", "c"]));

        assert_eq!(changed, Some((1..1, 1)));
    }

    #[test]
    fn a_card_that_left_gives_way_alone() {
        let changed = changed_cards(&shown(&["a", "b", "c"]), &shown(&["a", "c"]));

        assert_eq!(changed, Some((1..2, 0)));
    }

    #[test]
    fn a_card_that_starts_to_leave_is_another_card() {
        let mut leaving = shown(&["a", "b", "c"]);
        leaving[1] = CardSlot::Leaving(Rc::new(task("b", "to do", 2.)));

        assert_eq!(
            changed_cards(&shown(&["a", "b", "c"]), &leaving),
            Some((1..2, 1))
        );
    }
}
