//! The section of the Attachments of a Task: its title and how many, over the tiles of its files,
//! as many to a row as the width allows, then those of the files being attached. A button beside
//! the title attaches more. Nothing shows for a Task without any. Attachments that arrive while
//! the section is open fade in.

use gpui_kit::component::h_flex;
use gpui_kit::{
    App, Div, ElementId, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, SharedString, Styled as _, Window, div, px, rgb,
};

use super::pending_tile::PendingTile;
use super::tile::AttachmentTile;
use crate::components::{Button, ButtonKind};
use crate::features::board::column::attachments_request;
use crate::features::board::state::Board;
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

/// Names the section to the tests that look for it.
pub const ATTACHMENTS_SELECTOR: &str = "task-attachments";
const GAP: f32 = 10.;
const ATTACH_BUTTON_HEIGHT: f32 = 28.;

/// The Attachments of one Task.
#[derive(IntoElement)]
pub struct TaskAttachments {
    board: Entity<Board>,
    task_id: SharedString,
    tiles: Vec<AttachmentTile>,
    /// The files being attached.
    pending: Vec<PendingTile>,
    /// The board that reads the Attachments of the Task, and the Task, while they were not asked
    /// for: a Task opened from the Command palette, whose card never showed.
    request: Option<(Entity<Board>, String)>,
}

impl TaskAttachments {
    /// The Attachments of the Task `task_id` as `board` knows them. None once they are read
    /// and there are none, nor any being attached: the section takes no room then.
    pub fn of(task_id: &str, board: &Entity<Board>, cx: &App) -> Option<Self> {
        let known = board.read(cx);
        let reads = known.attachments();
        let pending: Vec<PendingTile> = known
            .pending_attachments()
            .of(task_id)
            .map(PendingTile::new)
            .collect();
        let fresh = reads.is_fresh(task_id);
        let tiles: Vec<AttachmentTile> = reads
            .of(task_id)
            .unwrap_or_default()
            .iter()
            .map(|attachment| AttachmentTile::new(task_id, attachment, fresh, board))
            .collect();
        let asked = reads.is_asked(task_id);
        if tiles.is_empty() && pending.is_empty() && asked && !reads.is_pending(task_id) {
            return None;
        }
        Some(Self {
            board: board.clone(),
            task_id: SharedString::from(task_id.to_owned()),
            tiles,
            pending,
            request: (!asked).then(|| (board.clone(), task_id.to_owned())),
        })
    }
}

impl RenderOnce for TaskAttachments {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = ElementId::Name(SharedString::from(format!(
            "task-{}-attachments",
            self.task_id
        )));
        let count = self.tiles.len() + self.pending.len();
        let waiting = count == 0;
        // Only Attachments the section waited for fade in: those known as it opens show at once.
        let waited = window.use_keyed_state((id.clone(), "waited"), cx, |_, _| waiting);
        let request = self
            .request
            .map(|(board, task_id)| attachments_request(board, task_id));
        if waiting {
            // Out of the flow of the sections around it, so that it adds no gap between them.
            return div()
                .absolute()
                .size_0()
                .children(request)
                .into_any_element();
        }
        let section = div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .debug_selector(|| ATTACHMENTS_SELECTOR.to_owned())
            .child(heading(count, attach_button(self.board, self.task_id)))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(GAP))
                    .children(self.tiles)
                    .children(self.pending),
            )
            .children(request);
        if *waited.read(cx) {
            fade_in(section, (id, "fade")).into_any_element()
        } else {
            section.into_any_element()
        }
    }
}

/// The button that attaches files picked in the dialog of the system to the Task `task_id`.
fn attach_button(board: Entity<Board>, task_id: SharedString) -> Button {
    Button::new("task-attachments-add", ButtonKind::Ghost, "Attach")
        .hug()
        .height(ATTACH_BUTTON_HEIGHT)
        .on_click(move |_, _, cx| {
            board.update(cx, |board, cx| board.pick_attachments(&task_id, cx));
        })
}

/// The title of the section and how many files it holds, and the button to `attach` more.
fn heading(count: usize, attach: Button) -> Div {
    let title = h_flex()
        .flex_1()
        .items_center()
        .gap(px(6.))
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .child(div().font_weight(FontWeight::MEDIUM).child("Attachments"))
        .child(
            div()
                .data_font()
                .font_weight(FontWeight::SEMIBOLD)
                .child(count.to_string()),
        );
    h_flex().items_center().child(title).child(attach)
}
