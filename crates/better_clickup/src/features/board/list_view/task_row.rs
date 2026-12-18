//! The row of one Task in the List view, on its columns: the box that checks it for the bulk bar,
//! its check, which opens the menu of the Statuses, its name with its Subtasks,
//! tags and description mark, cut short with an ellipsis past the width ClickUp gives the names,
//! then one cell per column of the List view, and the more button, which eases in at the end of
//! the row under the pointer. The row lights up under the pointer, while its Task is open, and
//! while its menu is open; a checked row takes a tint of the accent.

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
use super::columns::{ColumnLayout, ColumnWidth};
use super::grid::{ROW_HEIGHT, grid_row, name_cell};
use super::row_actions::RowActions;
use super::select_box::SelectBox;
use super::status_check::StatusCheck;
use crate::components::{CheckMark, ClickHandler, PointerState};
use crate::features::board::card_menu::MenuTarget;
use crate::features::board::filter_motion::Presence;
use crate::features::board::state::Board;
use crate::features::board::task_detail::StatusMenu;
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
/// How much of the accent tints a checked row, and a checked row under the pointer.
const CHECKED_TINT: f32 = 0.09;
const CHECKED_LIT_TINT: f32 = 0.14;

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
    cells: Vec<(CellValue, ColumnWidth)>,
    /// The board the cells open their menus on.
    board: Entity<Board>,
    today: Date,
    /// Whether the drawer or the sheet shows the Task.
    selected: bool,
    /// Whether the Task is checked for the bulk bar.
    checked: bool,
    /// How far the group of the row is folded, from 0 (open) to 1 (closed).
    folded: f32,
    /// How the row shows as the Filter moves it in or out.
    presence: Presence,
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
            checked: false,
            folded: 0.,
            presence: Presence::WHOLE,
            on_open: Box::new(|_, _, _| {}),
            on_check: Box::new(|_, _, _| {}),
        }
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Tints the row of a Task checked for the bulk bar, and ticks its box.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Folds the row away with its group, by `folded` from 0 to 1.
    pub fn folded(mut self, folded: f32) -> Self {
        self.folded = folded;
        self
    }

    /// Fades the row, and folds its place, as the Filter moving it in or out says.
    pub fn moved(mut self, presence: Presence) -> Self {
        self.presence = presence;
        self
    }

    /// What opens the Task: a click anywhere on the row but on a part that acts on its own (the
    /// box, the check, a value that opens its menu, the more button).
    pub fn on_open(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open = Box::new(handler);
        self
    }

    /// What its box does: checks the Task, or unchecks it.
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
        #[cfg(test)]
        crate::features::board::draw_count::count_draw();
        let pointer = PointerState::track(&self.id, window, cx);
        let menu_open = window.use_keyed_state((self.id.clone(), "menu-open"), cx, |_, _| false);
        let hovered = pointer.hovered(cx);
        let lit = hovered || self.selected || *menu_open.read(cx);
        let solid = solid_fill(lit, self.checked);
        let fill_target = if lit || self.checked {
            solid
        } else {
            solid.opacity(0.)
        };
        let fill = ease_control((self.id.clone(), "fill"), fill_target, window, cx);
        // The rings of the avatars take the row's fill, as the design's do under the pointer.
        let ring = ease_control((self.id.clone(), "ring"), solid, window, cx);

        let actions = RowActions::new(&self.id, self.menu_target(), menu_open)
            .shown(lit)
            .fill(solid);
        let on_check = self.on_check;
        let select = SelectBox::new(
            ElementId::NamedChild(self.id.clone().into(), "select".into()),
            self.checked.then_some(CheckMark::Tick),
            move |event, window, cx| on_check(event, window, cx),
        )
        .shown(hovered);
        let check = StatusMenu::new(
            SharedString::from(format!("list-status-menu-{}", self.task_id)),
            &self.board,
            &self.task_id,
            StatusCheck::new(&self.task_id, &self.status),
        );
        let on_open = self.on_open;
        let name = TaskName {
            id: ElementId::from(SharedString::from(format!("list-name-{}", self.task_id))),
            name: self.name.clone(),
            done: self.done,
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
        // Folded with its group, and by the Filter.
        let open = (1. - self.folded) * (1. - self.presence.folded);
        pointer
            .attach(grid_row().id(self.id.clone()))
            .relative()
            .flex_none()
            .w_full()
            .h(px(ROW_HEIGHT * open))
            .overflow_hidden()
            .opacity((1. - self.folded) * self.presence.opacity)
            .when(open > 0., |row| {
                row.border_b_1().border_color(rgb(colors().border_soft))
            })
            .bg(fill)
            .cursor_pointer()
            // The parts that act on their own stop the press, so that it does not open the Task.
            .on_click(move |event, window, cx| on_open(event, window, cx))
            .child(select)
            .child(check)
            .child(name_column)
            .children(cells)
            .child(actions)
    }
}

/// The fill of a row once it has eased in: the well under the pointer, a tint of the accent when
/// checked, the surface otherwise. Solid, so that what lies over the end of the row hides the
/// cell under it.
fn solid_fill(lit: bool, checked: bool) -> Hsla {
    let surface: Hsla = rgb(colors().surface).into();
    match (checked, lit) {
        (true, _) => {
            let tint = if lit { CHECKED_LIT_TINT } else { CHECKED_TINT };
            let accent: Hsla = rgb(colors().accent).into();
            surface.blend(accent.opacity(tint))
        }
        (false, true) => rgb(colors().well).into(),
        (false, false) => surface,
    }
}

/// The name, which warms to the link colour under the pointer. It is cut short with an ellipsis
/// when it does not fit.
#[derive(IntoElement)]
struct TaskName {
    id: ElementId,
    name: SharedString,
    done: bool,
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
        pointer
            .attach(div().id(self.id))
            .min_w_0()
            .truncate()
            .font_weight(FontWeight::MEDIUM)
            .text_color(color)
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
