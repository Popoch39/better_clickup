//! The section of the Attachments of a Task: its title and how many, over the tiles of its files,
//! as many to a row as the width allows. Nothing shows for a Task without any. Attachments that
//! arrive while the section is open fade in.

use gpui_kit::component::h_flex;
use gpui_kit::{
    App, Div, ElementId, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, SharedString, Styled as _, Window, div, px, rgb,
};

use super::tile::AttachmentTile;
use crate::features::board::column::attachments_request;
use crate::features::board::state::Board;
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

/// Names the section to the tests that look for it.
pub const ATTACHMENTS_SELECTOR: &str = "task-attachments";
const GAP: f32 = 10.;

/// The Attachments of one Task.
#[derive(IntoElement)]
pub struct TaskAttachments {
    task_id: SharedString,
    tiles: Vec<AttachmentTile>,
    /// The board that reads the Attachments of the Task, and the Task, while they were not asked
    /// for: a Task opened from the Command palette, whose card never showed.
    request: Option<(Entity<Board>, String)>,
}

impl TaskAttachments {
    /// The Attachments of the Task `task_id` as `board` knows them. None once they are read
    /// and there are none: the section takes no room then.
    pub fn of(task_id: &str, board: &Entity<Board>, cx: &App) -> Option<Self> {
        let reads = board.read(cx).attachments();
        let fresh = reads.is_fresh(task_id);
        let tiles: Vec<AttachmentTile> = reads
            .of(task_id)
            .unwrap_or_default()
            .iter()
            .map(|attachment| AttachmentTile::new(task_id, attachment, fresh, board))
            .collect();
        let asked = reads.is_asked(task_id);
        if tiles.is_empty() && asked && !reads.is_pending(task_id) {
            return None;
        }
        Some(Self {
            task_id: SharedString::from(task_id.to_owned()),
            tiles,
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
        let waiting = self.tiles.is_empty();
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
            .child(heading(self.tiles.len()))
            .child(h_flex().flex_wrap().gap(px(GAP)).children(self.tiles))
            .children(request);
        if *waited.read(cx) {
            fade_in(section, (id, "fade")).into_any_element()
        } else {
            section.into_any_element()
        }
    }
}

/// The title of the section and how many files it holds.
fn heading(count: usize) -> Div {
    h_flex()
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
        )
}
