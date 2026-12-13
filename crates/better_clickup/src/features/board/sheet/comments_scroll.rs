//! The Comments of the sheet scroll on their own, under a height the window sets, while the
//! composer stays under them. They open on the newest Comment, at the bottom, and follow each one
//! that arrives, whether the user posted it or it came from ClickUp.

use gpui_kit::{
    App, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, ScrollHandle,
    StatefulInteractiveElement as _, Styled as _, div,
};

use crate::features::board::state::{Board, CommentsState};
use crate::features::board::task_detail::comment_list;

/// Names the list of the Comments to the tests that measure it.
pub(super) const COMMENTS_SELECTOR: &str = "task-sheet-comments";

/// Where the list of the Comments is scrolled, and which Comments it last followed.
pub(super) struct CommentsScroll {
    handle: ScrollHandle,
    /// The Task whose Comments were last seen, and how many of them were loaded.
    seen: Option<(String, usize)>,
}

impl CommentsScroll {
    pub(super) fn new() -> Self {
        Self {
            handle: ScrollHandle::new(),
            seen: None,
        }
    }

    /// Scrolls to the newest Comment when another Task shows or when Comments were added; a
    /// deleted one leaves the list where the user scrolled it.
    pub(super) fn follow(&mut self, board: &Board) {
        let Some(task_id) = board.selected_task_id() else {
            self.seen = None;
            return;
        };
        let count = match board.comments() {
            CommentsState::Loaded(comments) => comments.len(),
            CommentsState::Loading | CommentsState::Failed(_) => 0,
        };
        let grew = match &self.seen {
            Some((seen_task, seen_count)) => seen_task != task_id || count > *seen_count,
            None => true,
        };
        if grew {
            self.handle.scroll_to_bottom();
        }
        let unchanged = self
            .seen
            .as_ref()
            .is_some_and(|(seen_task, seen_count)| seen_task == task_id && *seen_count == count);
        if !unchanged {
            self.seen = Some((task_id.to_owned(), count));
        }
    }

    /// The Comments of `board`, scrolling once they are taller than `max_height`.
    pub(super) fn list(
        &self,
        board: &Entity<Board>,
        max_height: Pixels,
        cx: &App,
    ) -> impl IntoElement + use<> {
        div()
            .id("task-sheet-comments")
            .max_h(max_height)
            .overflow_y_scroll()
            .track_scroll(&self.handle)
            .debug_selector(|| COMMENTS_SELECTOR.to_owned())
            .child(comment_list(board, cx))
    }
}
