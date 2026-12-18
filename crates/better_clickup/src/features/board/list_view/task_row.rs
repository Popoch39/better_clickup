//! The row of one Task in the List view, on its columns: its check, its name with its Subtasks,
//! tags and description mark, cut short with an ellipsis past the width ClickUp gives the names,
//! then one cell per column of the List view, and the more button, which eases in at the end of
//! the row under the pointer. The row lights up under the pointer, while its Task is open, and
//! while its menu is open.

use std::rc::Rc;

use clickup::{ColumnField, Status, SubtaskProgress, Task};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, Div, ElementId, Entity, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, rgb,
};
use jiff::civil::Date;

use super::cells::{CellContext, CellValue, cell_element, cell_value};
use super::columns::ColumnLayout;
use super::grid::{ROW_HEIGHT, grid_row, name_cell};
use super::row_actions::RowActions;
use super::status_check::StatusCheck;
use crate::components::{ClickHandler, PointerState};
use crate::features::board::card_menu::MenuTarget;
use crate::features::board::state::Board;
use crate::features::board::task_parts::{TagLabel, tag_labels, tag_pill};
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;
use crate::theme::typography::Typography as _;

const SUBTASK_ICON_SIZE: f32 = 11.;
const SUBTASK_COUNT_SIZE: f32 = 11.;
const DESCRIPTION_ICON_SIZE: f32 = 13.;
/// The space between the name and what follows it.
const NAME_GAP: f32 = 8.;
const TAG_GAP: f32 = 4.;

#[derive(IntoElement)]
pub struct TaskRow {
    id: ElementId,
    task_id: SharedString,
    /// The id ClickUp shows for the Task: its custom id when the Workspace gives one.
    shown_id: SharedString,
    name: SharedString,
    status: Status,
    done: bool,
    subtasks: SubtaskProgress,
    /// Whether the Task has a description, which a mark after its name tells.
    described: bool,
    /// The tags after the name, unless a column shows them.
    tags: Vec<TagLabel>,
    name_width: f32,
    /// What the Task holds in the field of each column, and the width of the column.
    cells: Vec<(CellValue, f32)>,
    /// The board the cells open their menus on.
    board: Entity<Board>,
    today: Date,
    /// Whether the drawer or the sheet shows the Task.
    selected: bool,
    /// How far the group of the row is folded, from 0 (open) to 1 (closed).
    folded: f32,
    on_open: ClickHandler,
    on_check: ClickHandler,
}

impl TaskRow {
    /// The row of `task` of `board`, at the Status `status`, on the columns of `layout`, as it
    /// reads on `today`.
    pub fn new(
        task: &Task,
        status: &Status,
        board: &Entity<Board>,
        layout: &ColumnLayout,
        today: Date,
    ) -> Self {
        let tags = if layout.shows(&ColumnField::Tags) {
            Vec::new()
        } else {
            tag_labels(task)
        };
        Self {
            id: ElementId::from(SharedString::from(format!("list-row-{}", task.id))),
            task_id: task.id.clone().into(),
            shown_id: task.custom_id.as_ref().unwrap_or(&task.id).clone().into(),
            name: task.name.clone().into(),
            status: status.clone(),
            done: status.is_done(),
            subtasks: task.subtasks,
            described: task.description.is_some(),
            tags,
            name_width: layout.name_width,
            cells: layout
                .columns
                .iter()
                .map(|column| (cell_value(column, task, status, today), column.width))
                .collect(),
            board: board.clone(),
            today,
            selected: false,
            folded: 0.,
            on_open: Box::new(|_, _, _| {}),
            on_check: Box::new(|_, _, _| {}),
        }
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Folds the row away with its group, by `folded` from 0 to 1.
    pub fn folded(mut self, folded: f32) -> Self {
        self.folded = folded;
        self
    }

    /// What opens the Task: its name.
    pub fn on_open(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open = Box::new(handler);
        self
    }

    /// What its check does: marks the Task done, or not done.
    pub fn on_check(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_check = Box::new(handler);
        self
    }

    /// What the menu of the row acts on.
    fn menu_target(&self) -> MenuTarget {
        MenuTarget {
            board: self.board.clone(),
            task_id: self.task_id.clone(),
            shown_id: self.shown_id.clone(),
        }
    }
}

impl RenderOnce for TaskRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pointer = PointerState::track(&self.id, window, cx);
        let menu_open = window.use_keyed_state((self.id.clone(), "menu-open"), cx, |_, _| false);
        let lit = pointer.hovered(cx) || self.selected || *menu_open.read(cx);
        let well: Hsla = rgb(colors().well).into();
        let fill_target = if lit { well } else { well.opacity(0.) };
        let fill = ease_control((self.id.clone(), "fill"), fill_target, window, cx);
        // The rings of the avatars take the row's fill, as the design's do under the pointer.
        let ring_target: Hsla = rgb(if lit { colors().well } else { colors().surface }).into();
        let ring = ease_control((self.id.clone(), "ring"), ring_target, window, cx);

        let actions = RowActions::new(&self.id, self.menu_target(), menu_open).shown(lit);
        let on_check = self.on_check;
        let check = StatusCheck::new(&self.task_id, &self.status, move |event, window, cx| {
            on_check(event, window, cx)
        });
        let on_open = Rc::new(self.on_open);
        let name = TaskName {
            id: ElementId::from(SharedString::from(format!("list-name-{}", self.task_id))),
            name: self.name.clone(),
            done: self.done,
            on_click: Box::new(move |event, window, cx| on_open(event, window, cx)),
        };
        let name_column = NameColumn {
            name,
            subtasks: self.subtasks,
            done: self.done,
            described: self.described,
            tags: &self.tags,
        }
        .element(self.name_width);
        let context = CellContext {
            task_id: &self.task_id,
            board: &self.board,
            lit,
            ring,
            done: self.done,
            today: self.today,
        };
        let cells: Vec<Div> = self
            .cells
            .into_iter()
            .map(|(value, width)| cell_element(value, width, &context))
            .collect();
        let folded = self.folded;
        pointer
            .attach(grid_row().id(self.id.clone()))
            .relative()
            .flex_none()
            .w_full()
            .h(px(ROW_HEIGHT * (1. - folded)))
            .overflow_hidden()
            .opacity(1. - folded)
            .when(folded < 1., |row| {
                row.border_b_1().border_color(rgb(colors().border_soft))
            })
            .bg(fill)
            .child(check)
            .child(name_column)
            .children(cells)
            .child(actions)
    }
}

/// The name, which opens the Task and warms to the link colour under the pointer. It is cut
/// short with an ellipsis when it does not fit.
#[derive(IntoElement)]
struct TaskName {
    id: ElementId,
    name: SharedString,
    done: bool,
    on_click: ClickHandler,
}

impl RenderOnce for TaskName {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pointer = PointerState::track(&self.id, window, cx);
        let rest = if self.done {
            colors().muted
        } else {
            colors().ink
        };
        let target: Hsla = rgb(if pointer.hovered(cx) {
            colors().link_hover
        } else {
            rest
        })
        .into();
        let color = ease_control((self.id.clone(), "color"), target, window, cx);
        let on_click = self.on_click;
        pointer
            .attach(div().id(self.id))
            .min_w_0()
            .truncate()
            .cursor_pointer()
            .font_weight(FontWeight::MEDIUM)
            .text_color(color)
            .on_click(move |event, window, cx| on_click(event, window, cx))
            .child(self.name)
    }
}

/// The column of the name: the name, then how many Subtasks are done, the mark of a
/// description and the tags, as ClickUp follows the name with them.
struct NameColumn<'a> {
    name: TaskName,
    subtasks: SubtaskProgress,
    done: bool,
    described: bool,
    tags: &'a [TagLabel],
}

impl NameColumn<'_> {
    /// The column, `width` wide.
    fn element(self, width: f32) -> Div {
        let description = self.described.then(|| {
            Icon::new(IconName::FileText)
                .size(px(DESCRIPTION_ICON_SIZE))
                .text_color(rgb(colors().muted))
        });
        let tags = (!self.tags.is_empty()).then(|| {
            h_flex()
                .flex_none()
                .gap(px(TAG_GAP))
                .children(self.tags.iter().map(tag_pill))
        });
        name_cell(width).child(
            h_flex()
                .items_center()
                .gap(px(NAME_GAP))
                .min_w_0()
                .child(self.name)
                .children(subtask_pill(self.subtasks, self.done))
                .children(description)
                .children(tags),
        )
    }
}

/// How many Subtasks are done when the Task has some: all of them once the Task is done, as the
/// design counts them.
fn subtask_pill(subtasks: SubtaskProgress, done: bool) -> Option<Div> {
    let subtasks_done = if done { subtasks.total } else { subtasks.done };
    (subtasks.total > 0).then(|| {
        h_flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .pl(px(5.))
            .pr(px(7.))
            .py(px(1.))
            .rounded_full()
            .bg(rgb(colors().background))
            .text_color(rgb(colors().text_secondary))
            .data_font()
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(SUBTASK_COUNT_SIZE))
            .child(Icon::new(IconName::CornerDownRight).size(px(SUBTASK_ICON_SIZE)))
            .child(format!("{subtasks_done}/{}", subtasks.total))
    })
}
