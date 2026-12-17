//! What the columns of a board read of it once per render, to draw their cards and wire them:
//! the card being dragged and where it would drop, the cards that have just landed, and the card
//! whose Task the drawer shows, and the Attachments the covers of the cards come from.

use gpui_kit::{App, Entity, FocusHandle};

use clickup::Task;

use super::card_cover::Cover;
use super::state::{AttachmentReads, Board, Landing};

pub struct CardContext<'a> {
    pub board: &'a Entity<Board>,
    /// The Board view takes the keyboard focus as a card is opened or starts to drag, so that
    /// Escape reaches it.
    pub focus: &'a FocusHandle,
    /// The Task whose card is being dragged.
    pub dragged_task_id: Option<&'a str>,
    /// The Status of the column a drop would move the dragged Task to.
    pub drop_target: Option<&'a str>,
    pub landings: &'a [Landing],
    /// The Task whose summary the drawer shows.
    pub selected_task_id: Option<&'a str>,
    /// The Attachments of the Tasks, as far as they are read.
    pub attachments: &'a AttachmentReads,
    /// The Status whose field for a new Task is open.
    pub draft_status: Option<&'a str>,
}

impl<'a> CardContext<'a> {
    pub fn read(board: &'a Entity<Board>, focus: &'a FocusHandle, cx: &'a App) -> Self {
        let state = board.read(cx);
        // The board keeps the last drag after it ends outside any column: only gpui knows
        // whether one is going on.
        let dragging = cx.has_active_drag();
        Self {
            board,
            focus,
            dragged_task_id: state.dragged_task_id().filter(|_| dragging),
            drop_target: state.drop_target().filter(|_| dragging),
            landings: state.landings(),
            selected_task_id: state.selected_task_id(),
            attachments: state.attachments(),
            draft_status: state.draft_status(),
        }
    }

    /// The cover of the card of `task`: none until its Attachments are read, or without an
    /// image among them.
    pub fn cover_of(&self, task: &Task) -> Option<Cover> {
        let attachments = self.attachments.of(&task.id)?;
        Cover::of(attachments, self.attachments.is_fresh(&task.id))
    }
}
