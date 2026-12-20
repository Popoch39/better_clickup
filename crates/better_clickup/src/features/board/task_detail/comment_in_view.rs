//! Brings the Comment asked for with a Task, such as from a Notification, into view in the pane
//! that scrolls the activity of the drawer or the sheet: once per request, on the frame after the
//! one that first lays it out.

use gpui_kit::{Context, Entity, ScrollAnchor, ScrollHandle, Window, px};

use crate::features::board::state::Board;

/// How far from its end a pane may be scrolled and still show the newest activity, which sits
/// at the end: about the margin under the last Comment.
const NEWEST_SLACK: f32 = 24.;

/// What a view remembers of the Comments it brought into view.
#[derive(Default)]
pub struct CommentInView {
    /// The request last served, so that each is served once.
    served: Option<u64>,
}

/// The Comment to bring into view, and the anchor its row takes.
#[derive(Clone)]
pub struct CommentAnchor {
    comment_id: String,
    anchor: ScrollAnchor,
}

impl CommentAnchor {
    /// The anchor of the row of the Comment `comment_id`, when it is the one to bring into
    /// view.
    pub(super) fn of(&self, comment_id: &str) -> Option<ScrollAnchor> {
        (self.comment_id == comment_id).then(|| self.anchor.clone())
    }
}

impl CommentInView {
    /// The anchor of the Comment of `board` to bring into view, in the pane `handle` scrolls,
    /// the first time the selected Task shows it: the pane scrolls to it on the next frame, and
    /// the view `cx` draws then again.
    pub fn take_anchor<V: 'static>(
        &mut self,
        board: &Entity<Board>,
        handle: &ScrollHandle,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Option<CommentAnchor> {
        let request = board.read(cx).comment_to_show()?.request;
        if self.served == Some(request) {
            return None;
        }
        self.served = Some(request);
        let comment_id = board.read(cx).comment_to_show()?.comment_id.to_owned();
        let anchor = ScrollAnchor::for_handle(handle.clone());
        // Reads where the row was laid out in this frame, and sets the offset of the pane.
        anchor.scroll_to(window, cx);
        // A cached view draws again only once it is notified: the pane shows its new offset then.
        cx.on_next_frame(window, |_, _, cx| cx.notify());
        Some(CommentAnchor { comment_id, anchor })
    }

    /// Whether the pane `handle` scrolls shows its end, where the newest activity lands. Read
    /// as a Notification comes, from where the pane was last laid out: no work per frame.
    pub fn shows_newest(handle: &ScrollHandle) -> bool {
        -handle.offset().y >= handle.max_offset().y - px(NEWEST_SLACK)
    }

    /// Whether the Comment asked for is held in view, so that the pane does not follow the
    /// newest activity away from it.
    pub fn holds(board: &Board) -> bool {
        board.comment_to_show().is_some()
    }
}
