//! The properties of the Task in the sheet, as ClickUp and the Spatial design lay them: a grid of
//! cells under its name, each a small label with its icon over the value. The Status, the
//! assignees, the dates, the priority, the estimate, the Sprint points and the tags are chips that
//! change them; the time tracked and the time left read only. An empty property says so, unless
//! the board hides empty properties, which the button under the grid turns on and off.

use clickup::{Status, Task};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Div, ElementId, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Styled as _, Window, div, px, rgb,
};

use crate::components::{Button, ButtonKind};
use crate::features::board::state::Board;
use crate::features::board::task_detail::{
    AssigneePicker, DatesPicker, PriorityPicker, Quantity, QuantityPicker, StatusPicker, TagPicker,
    remaining_value, tracked_value,
};
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

const COLUMNS: u16 = 3;
const COLUMN_GAP: f32 = 16.;
const ROW_GAP: f32 = 14.;
const LABEL_ICON_SIZE: f32 = 13.;
/// As high as a chip, so that every value lines up whatever it holds.
const VALUE_MIN_HEIGHT: f32 = 30.;
const TOGGLE_HEIGHT: f32 = 28.;
const TOGGLE_ICON_SIZE: f32 = 14.;

/// A property of the grid: its label, the icon before it, and its value.
struct Property {
    label: &'static str,
    icon: IconName,
    value: AnyElement,
    empty: bool,
}

impl Property {
    fn new(label: &'static str, icon: IconName, value: impl IntoElement, empty: bool) -> Self {
        Self {
            label,
            icon,
            value: value.into_any_element(),
            empty,
        }
    }
}

#[derive(IntoElement)]
pub(super) struct PropertyGrid {
    board: Entity<Board>,
    properties: Vec<Property>,
    /// Whether the board hides empty properties and Custom Fields.
    hides_empty: bool,
    /// Whether the Task has an empty property or Custom Field to hide or show.
    has_empty: bool,
}

impl PropertyGrid {
    /// The properties of `task`, which is at `status` of `board`.
    pub(super) fn new(
        task: &Task,
        status: Option<&Status>,
        board: &Entity<Board>,
        cx: &App,
    ) -> Self {
        let properties = properties(task, status, board);
        let has_empty = properties.iter().any(|property| property.empty)
            || task.custom_fields.iter().any(|field| field.value.is_none());
        Self {
            board: board.clone(),
            properties,
            hides_empty: board.read(cx).hides_empty_fields(),
            has_empty,
        }
    }
}

/// The properties of `task` in the order of the grid, row by row.
fn properties(task: &Task, status: Option<&Status>, board: &Entity<Board>) -> Vec<Property> {
    let done = status.is_some_and(Status::is_done);
    let no_dates = task.start_date.is_none() && task.due_date.is_none();
    vec![
        Property::new(
            "Status",
            IconName::CircleDot,
            StatusPicker::new(board, task, status),
            false,
        ),
        Property::new(
            "Assignees",
            IconName::Users,
            AssigneePicker::new(board, task),
            task.assignees.is_empty(),
        ),
        Property::new(
            "Dates",
            IconName::Calendar,
            DatesPicker::new(board, task, done),
            no_dates,
        ),
        Property::new(
            "Priority",
            IconName::Flag,
            PriorityPicker::new(board, task),
            task.priority.is_none(),
        ),
        Property::new(
            "Time estimate",
            IconName::Hourglass,
            QuantityPicker::new(board, task, Quantity::Estimate),
            task.time_estimate.is_none(),
        ),
        Property::new(
            "Sprint points",
            IconName::Gauge,
            QuantityPicker::new(board, task, Quantity::Points),
            task.points.is_none(),
        ),
        Property::new(
            "Time tracked",
            IconName::Timer,
            tracked_value(task),
            task.time_spent.is_none(),
        ),
        Property::new(
            "Time remaining",
            IconName::Clock,
            remaining_value(task),
            task.time_estimate.is_none(),
        ),
        Property::new(
            "Tags",
            IconName::Tag,
            TagPicker::new(board, task),
            task.tags.is_empty(),
        ),
    ]
}

impl RenderOnce for PropertyGrid {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let hides_empty = self.hides_empty;
        let grid = div()
            .grid()
            .grid_cols(COLUMNS)
            .gap_x(px(COLUMN_GAP))
            .gap_y(px(ROW_GAP))
            .children(
                self.properties
                    .into_iter()
                    .filter(|property| !(hides_empty && property.empty))
                    .map(cell),
            );
        // The grid lays its cells again as empty ones leave or come back: it fades in anew.
        let grid = fade_in(
            grid,
            ElementId::NamedInteger("task-property-grid".into(), u64::from(hides_empty)),
        );
        v_flex()
            .gap(px(10.))
            .child(grid)
            .when(self.has_empty, |column| {
                column.child(empty_fields_toggle(&self.board, hides_empty))
            })
    }
}

/// Name the cells of the estimate and of the Sprint points to the tests that look for them.
#[cfg(test)]
pub(super) const ESTIMATE_SELECTOR: &str = "task-property-Time estimate";
#[cfg(test)]
pub(super) const POINTS_SELECTOR: &str = "task-property-Sprint points";

/// A cell of the grid: the label of `property` over its value.
fn cell(property: Property) -> Div {
    let selector = format!("task-property-{}", property.label);
    let label = h_flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .child(Icon::new(property.icon).size(px(LABEL_ICON_SIZE)))
        .child(property.label);
    let value = h_flex()
        .min_w_0()
        .min_h(px(VALUE_MIN_HEIGHT))
        .items_center()
        .child(property.value);
    v_flex()
        .min_w_0()
        .gap(px(6.))
        .debug_selector(move || selector)
        .child(label)
        .child(value)
}

/// The button that hides the empty properties and Custom Fields of every Task, or shows them.
fn empty_fields_toggle(board: &Entity<Board>, hides_empty: bool) -> Div {
    let (label, icon) = if hides_empty {
        ("Show empty fields", IconName::ChevronsUpDown)
    } else {
        ("Hide empty fields", IconName::ChevronsDownUp)
    };
    let board = board.clone();
    let button = Button::new("task-empty-fields-toggle", ButtonKind::Ghost, label)
        .hug()
        .height(TOGGLE_HEIGHT)
        .text_color(rgb(colors().text_secondary))
        .leading(move |_| Icon::new(icon).size(px(TOGGLE_ICON_SIZE)))
        .on_click(move |_, _, cx| {
            board.update(cx, |board, cx| {
                board.set_hides_empty_fields(!hides_empty, cx)
            });
        });
    h_flex().child(button)
}
