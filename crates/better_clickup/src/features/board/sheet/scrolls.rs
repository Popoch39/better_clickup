//! The two panes of the sheet scroll side by side, never one inside the other: the details of
//! the Task on the left, its Comments on the right over the composer, which stays in sight. Each
//! shows its own scrollbar as it scrolls. Another Task opens with its details at the top and its
//! activity on the newest thing that happened, at the bottom, which it follows as more arrives.

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::v_flex;
use gpui_kit::{
    Div, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, ScrollHandle,
    StatefulInteractiveElement as _, Styled as _, div, point, px,
};

use crate::features::board::state::{Board, CommentsState};
use crate::features::board::task_detail::CommentInView;

/// Where the panes of the sheet are scrolled, and which Comments they last followed.
pub(super) struct SheetScrolls {
    details: ScrollHandle,
    comments: ScrollHandle,
    /// The Task last shown, and how many of its Comments and Statuses were loaded.
    seen: Option<(String, usize)>,
}

impl SheetScrolls {
    pub(super) fn new() -> Self {
        Self {
            details: ScrollHandle::new(),
            comments: ScrollHandle::new(),
            seen: None,
        }
    }

    pub(super) fn details(&self) -> &ScrollHandle {
        &self.details
    }

    pub(super) fn comments(&self) -> &ScrollHandle {
        &self.comments
    }

    /// Brings the details back to the top when another Task shows, and the activity to the
    /// newest thing then and whenever Comments or Statuses were added; a deleted Comment leaves it
    /// where the user scrolled it, and so does a Comment asked for with the Task, which the
    /// activity holds in view instead.
    pub(super) fn follow(&mut self, board: &Board) {
        let Some(task_id) = board.selected_task_id() else {
            self.seen = None;
            return;
        };
        let comments = match board.comments() {
            CommentsState::Loaded(comments) => comments.len(),
            CommentsState::Loading | CommentsState::Failed(_) => 0,
        };
        let count = comments + board.status_history(task_id).map_or(0, <[_]>::len);
        let (other_task, grew) = match &self.seen {
            Some((seen_task, seen_count)) => (seen_task != task_id, count > *seen_count),
            None => (true, false),
        };
        if other_task {
            self.details.set_offset(point(px(0.), px(0.)));
        }
        if (other_task || grew) && !CommentInView::holds(board) {
            self.comments.scroll_to_bottom();
        }
        if other_task || count != self.seen.as_ref().map_or(0, |(_, seen)| *seen) {
            self.seen = Some((task_id.to_owned(), count));
        }
    }
}

/// `content` scrolling with `handle` once it is taller than the room it is given, which it grows
/// to fill, with a scrollbar over its right edge while it scrolls.
pub(super) fn scroll_area(
    id: impl Into<ElementId>,
    handle: &ScrollHandle,
    content: impl IntoElement,
) -> Div {
    let area = div()
        .id(id)
        .flex_grow(1.)
        .flex_shrink(1.)
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(handle)
        .child(content);
    v_flex()
        .relative()
        .min_h_0()
        .child(area)
        .vertical_scrollbar(handle)
}
