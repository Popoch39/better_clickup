//! The Subtasks of a Task, one row each, as the Spatial sheet lists them: the ring of the Status
//! of the Subtask, and its name, faded and struck through once it is done. A row eases under the
//! pointer and opens its Subtask in place of the Task.

use clickup::{Status, Subtask};
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Div, ElementId, Entity, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div, px, rgb,
};

use crate::components::HoverSurface;
use crate::features::board::state::Board;
use crate::features::board::task_parts::status_ring;
use crate::theme::metrics::RADIUS_SMALL;
use crate::theme::palette::colors;

const ROW_HEIGHT: f32 = 32.;
const ROW_GAP: f32 = 2.;
const CHEVRON_SIZE: f32 = 14.;

/// The rows of the Subtasks of a Task.
#[derive(IntoElement)]
pub struct SubtaskList {
    board: Entity<Board>,
    rows: Vec<SubtaskRow>,
}

impl SubtaskList {
    /// The rows of `subtasks`, which open on `board`; none for a Task without Subtasks.
    pub fn of(subtasks: &[Subtask], board: &Entity<Board>) -> Option<Self> {
        (!subtasks.is_empty()).then(|| Self {
            board: board.clone(),
            rows: subtasks.iter().map(SubtaskRow::new).collect(),
        })
    }
}

impl RenderOnce for SubtaskList {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let board = self.board;
        v_flex()
            .gap(px(ROW_GAP))
            .children(self.rows.into_iter().map(|row| row.row(&board)))
    }
}

/// What a row shows of a Subtask.
struct SubtaskRow {
    task_id: SharedString,
    name: SharedString,
    status: Status,
}

impl SubtaskRow {
    fn new(subtask: &Subtask) -> Self {
        Self {
            task_id: subtask.task.id.clone().into(),
            name: subtask.task.name.clone().into(),
            status: subtask.status.clone(),
        }
    }

    /// The ring, the name, then a chevron that tells the row opens, on a surface that opens the
    /// Subtask.
    fn row(self, board: &Entity<Board>) -> HoverSurface {
        let done = self.status.is_done();
        let name = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_color(rgb(if done {
                colors().muted
            } else {
                colors().text_strong
            }))
            .when(done, Div::line_through)
            .child(self.name);
        let chevron = Icon::new(IconName::ChevronRight)
            .size(px(CHEVRON_SIZE))
            .text_color(rgb(colors().muted));
        let id = ElementId::from(SharedString::from(format!("subtask-row-{}", self.task_id)));
        let (board, task_id) = (board.clone(), self.task_id);
        HoverSurface::new(id, px(RADIUS_SMALL))
            .flex()
            .items_center()
            .gap(px(10.))
            .min_h(px(ROW_HEIGHT))
            .px(px(8.))
            .on_click(move |_, _, cx| {
                board.update(cx, |board, cx| board.select_task(&task_id, cx));
            })
            .child(status_ring(&self.status))
            .child(name)
            .child(chevron)
    }
}
