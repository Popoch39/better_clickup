//! The Task asked for from outside the Board view, such as from the Command palette, until the
//! board can tell whether its List has it.

use clickup::BoardContent;

use super::entity::BoardState;

/// What the board does about the Task asked for.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Opening {
    /// Nothing for now: the board is loading, failed to load, or no Task was asked for.
    Nothing,
    /// The drawer opens on the Task.
    Open(String),
    /// The board loads again: the Task may have come into the List since the board loaded.
    Reload,
    /// The Task is not in the List of a board loaded since it was asked for.
    Gone(String),
}

/// The Task asked for, while the board it is asked of loads.
#[derive(Default)]
pub(super) struct TaskToOpen {
    task_id: Option<String>,
}

impl TaskToOpen {
    /// Asks for the Task `task_id` of `board` as it stands, in place of the one asked for
    /// before.
    pub(super) fn ask(&mut self, task_id: &str, board: &BoardState) -> Opening {
        self.task_id = None;
        match board {
            BoardState::Loaded(content) if has(content, task_id) => {
                Opening::Open(task_id.to_owned())
            }
            BoardState::Loaded(_) => {
                self.task_id = Some(task_id.to_owned());
                Opening::Reload
            }
            BoardState::Loading => {
                self.task_id = Some(task_id.to_owned());
                Opening::Nothing
            }
            BoardState::Failed(_) => Opening::Nothing,
        }
    }

    /// What becomes of the Task asked for, now that the board has loaded as `board` tells.
    pub(super) fn board_loaded(&mut self, board: &BoardState) -> Opening {
        let Some(task_id) = self.task_id.take() else {
            return Opening::Nothing;
        };
        match board {
            BoardState::Loaded(content) if has(content, &task_id) => Opening::Open(task_id),
            BoardState::Loaded(_) => Opening::Gone(task_id),
            BoardState::Loading => {
                self.task_id = Some(task_id);
                Opening::Nothing
            }
            BoardState::Failed(_) => Opening::Nothing,
        }
    }
}

/// Whether the List of the board holds the Task `task_id`.
fn has(content: &BoardContent, task_id: &str) -> bool {
    content.tasks.iter().any(|task| task.id == task_id)
}

#[cfg(test)]
mod tests {
    use clickup::{BoardContent, Error};

    use super::{Opening, TaskToOpen};
    use crate::features::board::fixtures::{status, task};
    use crate::features::board::state::BoardState;

    /// A loaded board whose List holds the Tasks `task_ids`.
    fn loaded(task_ids: &[&str]) -> BoardState {
        BoardState::Loaded(BoardContent {
            statuses: vec![status("to do")],
            tasks: task_ids.iter().map(|id| task(id, "to do", 1.)).collect(),
        })
    }

    fn opened(task_id: &str) -> Opening {
        Opening::Open(task_id.to_owned())
    }

    #[test]
    fn a_task_the_loaded_board_has_opens_at_once() {
        let mut to_open = TaskToOpen::default();

        let opening = to_open.ask("a", &loaded(&["a", "b"]));

        assert_eq!(opening, opened("a"));
    }

    #[test]
    fn a_task_asked_for_while_the_board_loads_opens_once_it_has_loaded() {
        let mut to_open = TaskToOpen::default();
        assert_eq!(to_open.ask("a", &BoardState::Loading), Opening::Nothing);

        let opening = to_open.board_loaded(&loaded(&["a"]));

        assert_eq!(opening, opened("a"));
    }

    #[test]
    fn a_task_the_loaded_board_does_not_have_loads_the_board_again() {
        let mut to_open = TaskToOpen::default();

        let opening = to_open.ask("new", &loaded(&["a"]));

        assert_eq!(opening, Opening::Reload);
    }

    #[test]
    fn a_task_that_came_into_the_list_since_the_board_loaded_opens_once_it_has_loaded_again() {
        let mut to_open = TaskToOpen::default();
        to_open.ask("new", &loaded(&["a"]));

        let opening = to_open.board_loaded(&loaded(&["a", "new"]));

        assert_eq!(opening, opened("new"));
    }

    #[test]
    fn a_task_still_absent_from_the_board_loaded_again_is_gone() {
        let mut to_open = TaskToOpen::default();
        to_open.ask("gone", &loaded(&["a"]));

        let opening = to_open.board_loaded(&loaded(&["a"]));

        assert_eq!(opening, Opening::Gone("gone".to_owned()));
    }

    #[test]
    fn a_task_absent_from_the_board_that_loaded_after_it_was_asked_for_is_gone() {
        let mut to_open = TaskToOpen::default();
        to_open.ask("gone", &BoardState::Loading);

        let opening = to_open.board_loaded(&loaded(&["a"]));

        assert_eq!(opening, Opening::Gone("gone".to_owned()));
    }

    #[test]
    fn nothing_opens_on_a_board_that_failed_to_load() {
        let mut to_open = TaskToOpen::default();
        to_open.ask("a", &BoardState::Loading);

        let opening = to_open.board_loaded(&BoardState::Failed(Error::Unauthorized));

        assert_eq!(opening, Opening::Nothing);
    }

    #[test]
    fn a_board_that_loads_again_by_itself_opens_nothing_once_the_task_was_handled() {
        let mut to_open = TaskToOpen::default();
        to_open.ask("a", &BoardState::Loading);
        to_open.board_loaded(&loaded(&["a"]));

        let opening = to_open.board_loaded(&loaded(&["a"]));

        assert_eq!(opening, Opening::Nothing);
    }
}
