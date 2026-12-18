//! Applying a Remote change, as a cycle of the Refresh reads it, to what the board shows: the
//! Tasks updated since the last read, the whole board, or the newest Comments of the open Task.
//! Each tells what it touched, so that only the columns and the drawer showing it draw again.

use std::collections::{BTreeSet, HashMap};

use clickup::{BoardContent, Comment, Task};

use super::columns::insert_in_order;

/// What applying a Remote change touched.
#[derive(Debug, Default, PartialEq)]
pub struct Touched {
    /// The Statuses whose columns show something else.
    pub statuses: BTreeSet<String>,
    /// The Tasks that changed, came or left.
    pub tasks: BTreeSet<String>,
    /// The Tasks that came to a column: new on the board, or at another Status.
    pub arrived: BTreeSet<String>,
    /// The Tasks that left the board, as the board had them.
    pub left: Vec<Task>,
    /// Whether the Statuses of the board changed, so that its columns are not the same.
    pub columns: bool,
    /// Whether a Task is at a Status the board does not have, which only the whole board brings.
    pub needs_board: bool,
}

impl Touched {
    /// Notes that `task` changed, came or left, in the column of its Status.
    fn note(&mut self, task: &Task) {
        self.statuses.insert(task.status.clone());
        self.tasks.insert(task.id.clone());
    }

    /// Notes that `task` left the board, from the column of its Status.
    fn note_departure(&mut self, task: Task) {
        self.note(&task);
        self.left.push(task);
    }

    /// Notes that `task` came to the column of its Status from `before`, where the board had
    /// it, if it had.
    fn note_arrival(&mut self, before: Option<&Task>, task: &Task) {
        if before.is_none_or(|before| before.status != task.status) {
            self.arrived.insert(task.id.clone());
        }
    }
}

/// Puts each Task of `updated`, the Tasks of the List updated since the last read, on the board
/// in place of the one it has, or as a new one at the place of its order index. A Task the
/// Refresh `ignored` stays as the board has it.
pub fn apply_updated_tasks(
    content: &mut BoardContent,
    updated: Vec<Task>,
    ignored: impl Fn(&str) -> bool,
) -> Touched {
    let mut touched = Touched::default();
    for task in updated.into_iter().filter(|task| !ignored(&task.id)) {
        if content.status_of(&task).is_none() {
            touched.needs_board = true;
        }
        apply_task(content, task, &mut touched);
    }
    touched
}

/// Puts `task` on the board, in place of the one it has, keeping its Subtasks, which ClickUp
/// does not send with an updated Task.
fn apply_task(content: &mut BoardContent, mut task: Task, touched: &mut Touched) {
    if let Some(place) = content.tasks.iter().position(|shown| shown.id == task.id) {
        let shown = &content.tasks[place];
        task.subtasks = shown.subtasks;
        task.subtask_list.clone_from(&shown.subtask_list);
        if *shown == task {
            return;
        }
        touched.note(shown);
        touched.note(&task);
        touched.note_arrival(Some(shown), &task);
        if shown.order_index == task.order_index {
            content.tasks[place] = task;
            return;
        }
        content.tasks.remove(place);
    } else {
        touched.note_arrival(None, &task);
    }
    touched.note(&task);
    insert_in_order(content, task);
}

/// The ids of the Tasks of `fresh`, read again from ClickUp, that changed since the board read
/// them: the board has another time of their last change, or does not have them. A Task the
/// Refresh reads again unchanged, as the reads overlap, is not among them.
pub fn changed_since_read<'a>(content: &BoardContent, fresh: &'a [Task]) -> Vec<&'a str> {
    let shown: HashMap<&str, &Task> = by_id(content);
    fresh
        .iter()
        .filter(|task| {
            shown
                .get(task.id.as_str())
                .is_none_or(|shown| shown.updated_at != task.updated_at)
        })
        .map(|task| task.id.as_str())
        .collect()
}

/// Replaces the board with `fresh`, the whole board as ClickUp has it. A Task the Refresh
/// `ignored` stays as the board has it, or away when the board has not.
pub fn apply_board(
    content: &mut BoardContent,
    mut fresh: BoardContent,
    ignored: impl Fn(&str) -> bool,
) -> Touched {
    fresh.tasks.retain(|task| !ignored(&task.id));
    for task in content.tasks.iter().filter(|task| ignored(&task.id)) {
        insert_in_order(&mut fresh, task.clone());
    }
    let touched = difference(content, &fresh);
    *content = fresh;
    touched
}

/// What differs from the board `shown` to the board `fresh`.
fn difference(shown: &BoardContent, fresh: &BoardContent) -> Touched {
    let mut touched = Touched::default();
    let shown_tasks: HashMap<&str, &Task> = by_id(shown);
    let fresh_tasks: HashMap<&str, &Task> = by_id(fresh);
    for task in &fresh.tasks {
        match shown_tasks.get(task.id.as_str()) {
            Some(before) if *before == task => {}
            Some(before) => {
                touched.note(before);
                touched.note(task);
                touched.note_arrival(Some(before), task);
            }
            None => {
                touched.note(task);
                touched.note_arrival(None, task);
            }
        }
    }
    for task in &shown.tasks {
        if !fresh_tasks.contains_key(task.id.as_str()) {
            touched.note_departure(task.clone());
        }
    }
    if shown.statuses != fresh.statuses {
        touched.columns = true;
        let changed = fresh
            .statuses
            .iter()
            .filter(|status| !shown.statuses.contains(status));
        touched
            .statuses
            .extend(changed.map(|status| status.name.clone()));
    }
    touched
}

fn by_id(content: &BoardContent) -> HashMap<&str, &Task> {
    content
        .tasks
        .iter()
        .map(|task| (task.id.as_str(), task))
        .collect()
}

/// Puts `newest`, the newest page of Comments oldest first, after the Comments shown that are
/// older than all of them, and returns whether that changed anything. A Comment of the page
/// edited or deleted since shows so; older ones stay as they are.
pub fn apply_newest_comments(comments: &mut Vec<Comment>, newest: Vec<Comment>) -> bool {
    let older = newest.first().map_or(0, |oldest| {
        comments
            .iter()
            .take_while(|comment| comment.date < oldest.date)
            .count()
    });
    if comments[older..] == newest[..] {
        return false;
    }
    comments.truncate(older);
    comments.extend(newest);
    true
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use clickup::SubtaskProgress;

    use super::*;
    use crate::features::board::fixtures::{status, task, user};

    /// A board of two Statuses: "a" and "c" to do, "b" in progress.
    fn board() -> BoardContent {
        BoardContent {
            statuses: vec![status("to do"), status("in progress")],
            tasks: vec![
                task("a", "to do", 1.),
                task("b", "in progress", 2.),
                task("c", "to do", 3.),
            ],
        }
    }

    fn ids(content: &BoardContent) -> Vec<&str> {
        content.tasks.iter().map(|task| task.id.as_str()).collect()
    }

    fn names(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    fn none_ignored(_: &str) -> bool {
        false
    }

    /// The Task `id` of the board, last changed `seconds` after the epoch.
    fn changed_at(id: &str, status: &str, order_index: f64, seconds: u64) -> Task {
        Task {
            updated_at: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)),
            created_at: None,
            creator: None,
            closed_at: None,
            done_at: None,
            ..task(id, status, order_index)
        }
    }

    #[test]
    fn a_task_read_again_with_another_time_of_change_changed_since_read() {
        let mut content = board();
        content.tasks[0] = changed_at("a", "to do", 1., 10);

        let fresh = [changed_at("a", "to do", 1., 20)];

        assert_eq!(changed_since_read(&content, &fresh), ["a"]);
    }

    #[test]
    fn a_task_read_again_with_the_same_time_of_change_did_not_change_since_read() {
        let mut content = board();
        content.tasks[0] = changed_at("a", "to do", 1., 10);

        let fresh = [changed_at("a", "to do", 1., 10)];

        assert!(changed_since_read(&content, &fresh).is_empty());
    }

    #[test]
    fn a_task_the_board_does_not_have_changed_since_read() {
        let fresh = [changed_at("n", "to do", 9., 10)];

        assert_eq!(changed_since_read(&board(), &fresh), ["n"]);
    }

    #[test]
    fn replaces_a_task_updated_remotely_and_touches_its_column() {
        let mut content = board();
        let renamed = Task {
            name: "Renamed".to_owned(),
            ..task("c", "to do", 3.)
        };

        let touched = apply_updated_tasks(&mut content, vec![renamed.clone()], none_ignored);

        assert_eq!(content.tasks[2], renamed);
        let expected = Touched {
            statuses: names(&["to do"]),
            tasks: names(&["c"]),
            ..Touched::default()
        };
        assert_eq!(touched, expected);
    }

    #[test]
    fn moves_a_task_moved_remotely_to_its_new_column_and_touches_both() {
        let mut content = board();

        let touched = apply_updated_tasks(
            &mut content,
            vec![task("a", "in progress", 4.)],
            none_ignored,
        );

        assert_eq!(ids(&content), ["b", "c", "a"]);
        assert_eq!(touched.statuses, names(&["to do", "in progress"]));
    }

    #[test]
    fn adds_a_task_created_remotely_at_the_place_of_its_order_index() {
        let mut content = board();

        let touched =
            apply_updated_tasks(&mut content, vec![task("n", "to do", 1.5)], none_ignored);

        assert_eq!(ids(&content), ["a", "n", "b", "c"]);
        assert_eq!(touched.tasks, names(&["n"]));
    }

    #[test]
    fn touches_nothing_for_a_task_that_did_not_change() {
        let mut content = board();

        let touched = apply_updated_tasks(
            &mut content,
            vec![task("b", "in progress", 2.)],
            none_ignored,
        );

        assert_eq!(touched, Touched::default());
        assert_eq!(content, board());
    }

    #[test]
    fn keeps_the_subtask_progress_clickup_does_not_send_with_an_updated_task() {
        let progress = SubtaskProgress { total: 4, done: 1 };
        let mut content = board();
        content.tasks[1].subtasks = progress;

        let touched = apply_updated_tasks(
            &mut content,
            vec![task("b", "in progress", 2.)],
            none_ignored,
        );

        assert_eq!(touched, Touched::default());
        assert_eq!(content.tasks[1].subtasks, progress);
    }

    #[test]
    fn leaves_an_ignored_task_as_the_board_has_it() {
        let mut content = board();

        let touched = apply_updated_tasks(
            &mut content,
            vec![task("a", "in progress", 1.)],
            |task_id| task_id == "a",
        );

        assert_eq!(touched, Touched::default());
        assert_eq!(content, board());
    }

    #[test]
    fn asks_for_the_whole_board_for_a_task_at_a_status_the_board_does_not_have() {
        let mut content = board();

        let touched =
            apply_updated_tasks(&mut content, vec![task("a", "review", 1.)], none_ignored);

        assert!(touched.needs_board);
    }

    #[test]
    fn tells_that_a_task_created_remotely_arrived() {
        let mut content = board();

        let touched =
            apply_updated_tasks(&mut content, vec![task("n", "to do", 1.5)], none_ignored);

        assert_eq!(touched.arrived, names(&["n"]));
    }

    #[test]
    fn tells_that_a_task_moved_remotely_arrived_in_its_new_column() {
        let mut content = board();

        let touched = apply_updated_tasks(
            &mut content,
            vec![task("a", "in progress", 1.)],
            none_ignored,
        );

        assert_eq!(touched.arrived, names(&["a"]));
    }

    #[test]
    fn tells_no_arrival_for_a_task_edited_in_its_column() {
        let mut content = board();
        let renamed = Task {
            name: "Renamed".to_owned(),
            ..task("a", "to do", 1.)
        };

        let touched = apply_updated_tasks(&mut content, vec![renamed], none_ignored);

        assert_eq!(touched.arrived, names(&[]));
    }

    #[test]
    fn tells_the_tasks_that_arrived_in_the_whole_board() {
        let mut content = board();
        let mut fresh = board();
        fresh.tasks[0].status = "in progress".to_owned();
        fresh.tasks[2].name = "Renamed".to_owned();
        fresh.tasks.push(task("n", "to do", 9.));

        let touched = apply_board(&mut content, fresh, none_ignored);

        assert_eq!(touched.arrived, names(&["a", "n"]));
    }

    #[test]
    fn removes_a_task_the_whole_board_no_longer_has_and_touches_its_column() {
        let mut content = board();
        let mut fresh = board();
        fresh.tasks.remove(1);

        let touched = apply_board(&mut content, fresh.clone(), none_ignored);

        assert_eq!(content, fresh);
        let expected = Touched {
            statuses: names(&["in progress"]),
            tasks: names(&["b"]),
            left: vec![task("b", "in progress", 2.)],
            ..Touched::default()
        };
        assert_eq!(touched, expected);
    }

    #[test]
    fn touches_nothing_for_a_whole_board_that_did_not_change() {
        let mut content = board();

        let touched = apply_board(&mut content, board(), none_ignored);

        assert_eq!(touched, Touched::default());
    }

    #[test]
    fn touches_the_columns_when_the_statuses_of_the_whole_board_changed() {
        let mut content = board();
        let fresh = BoardContent {
            statuses: vec![status("to do"), status("in progress"), status("done")],
            ..board()
        };

        let touched = apply_board(&mut content, fresh, none_ignored);

        assert!(touched.columns);
        assert_eq!(touched.statuses, names(&["done"]));
    }

    #[test]
    fn keeps_an_ignored_task_as_the_board_has_it_in_the_whole_board() {
        let mut content = board();
        let mut fresh = board();
        fresh.tasks[0].status = "in progress".to_owned();
        fresh.tasks[2].name = "Renamed".to_owned();

        let touched = apply_board(&mut content, fresh, |task_id| task_id == "a");

        assert_eq!(content.tasks[0], task("a", "to do", 1.));
        assert_eq!(touched.tasks, names(&["c"]));
    }

    #[test]
    fn keeps_an_ignored_task_the_whole_board_no_longer_has() {
        let mut content = board();
        let mut fresh = board();
        fresh.tasks.remove(0);

        let touched = apply_board(&mut content, fresh, |task_id| task_id == "a");

        assert_eq!(content, board());
        assert_eq!(touched, Touched::default());
    }

    /// The Comment numbered `number`: Comments with greater numbers are newer.
    fn comment(number: u64) -> Comment {
        Comment {
            id: format!("c{number}"),
            author: user("1", "Maya"),
            date: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(number * 60)),
            text: format!("Comment {number}"),
            reply_count: 0,
            mentions: Vec::new(),
            assignment: None,
            images: Vec::new(),
        }
    }

    fn comments(numbers: std::ops::RangeInclusive<u64>) -> Vec<Comment> {
        numbers.map(comment).collect()
    }

    #[test]
    fn adds_the_newest_comments_after_the_older_ones() {
        let mut shown = comments(1..=30);

        let changed = apply_newest_comments(&mut shown, comments(7..=31));

        assert!(changed);
        assert_eq!(shown, comments(1..=31));
    }

    #[test]
    fn changes_nothing_when_the_newest_comments_are_those_shown() {
        let mut shown = comments(1..=30);

        let changed = apply_newest_comments(&mut shown, comments(6..=30));

        assert!(!changed);
        assert_eq!(shown, comments(1..=30));
    }

    #[test]
    fn replaces_a_comment_edited_among_the_newest() {
        let mut shown = comments(1..=3);
        let mut newest = comments(1..=3);
        newest[2].text = "Edited".to_owned();

        let changed = apply_newest_comments(&mut shown, newest.clone());

        assert!(changed);
        assert_eq!(shown, newest);
    }

    #[test]
    fn removes_a_comment_deleted_among_the_newest() {
        let mut shown = comments(1..=3);
        let newest = vec![comment(1), comment(3)];

        apply_newest_comments(&mut shown, newest.clone());

        assert_eq!(shown, newest);
    }

    #[test]
    fn removes_every_comment_when_the_task_has_none_left() {
        let mut shown = comments(1..=3);

        let changed = apply_newest_comments(&mut shown, Vec::new());

        assert!(changed);
        assert_eq!(shown, []);
    }
}
