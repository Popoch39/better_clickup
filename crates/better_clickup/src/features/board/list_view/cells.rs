//! The cells of a row of the List view after the name of its Task, one per column: what the Task
//! holds in the field of the column, read once as the row is built, then drawn on its column. The
//! assignees, the priority, the dates and the Custom Fields this client changes open their menu
//! from the cell, as ClickUp does.

use std::time::{Duration, SystemTime};

use clickup::{
    ColumnField, CustomField, FieldChoice, FieldKind, FieldValue, Priority, Status, Task, User,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{
    AnyElement, Div, ElementId, Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, div, px, rgb,
};
use jiff::civil::Date;

use super::columns::{Column, ColumnWidth};
use super::grid::column_cell;
use crate::components::{HoverSurface, status_dot};
use crate::features::board::due_date::{DueDate, DueTone, day_label, local_date};
use crate::features::board::state::Board;
use crate::features::board::task_detail::{
    AssigneeMenu, AssigneeTrigger, DatesMenu, EditTarget, FieldEditor, PriorityMenu,
    PriorityTrigger, choice_badge, field_value,
};
use crate::features::board::task_parts::{TagLabel, tag_labels, tag_pill};
use crate::format::{duration_label, number_label, status_label};
use crate::theme::metrics::RADIUS_SMALL;
use crate::theme::palette::{colors, status_color};
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

/// What a cell shows of an empty field, as ClickUp does.
const EMPTY: &str = "–";
/// The room around a value that opens its menu, which the pointer fills without moving it.
const VALUE_PADDING: f32 = 4.;
const VALUE_HEIGHT: f32 = 28.;
/// How far the flag's square reaches left of its column, so that the flag lines up with the
/// column's title.
const FLAG_INSET: f32 = 5.5;
const CHECK_SIZE: f32 = 15.;
const TAG_GAP: f32 = 4.;

/// What a Task holds in the field of one column.
pub enum CellValue {
    Assignees(Vec<User>),
    Priority(Option<Priority>),
    /// The due date, in the colour of how pressing it is.
    DueDate(Option<DueDate>),
    /// The start date, which opens the date picker as the due date does.
    StartDate(Option<SharedString>),
    /// A date the Task only shows: when it was created, updated, closed or done.
    Date(Option<SharedString>),
    Status(Status),
    /// A figure or an id, in the data face.
    Data(Option<SharedString>),
    Tags(Vec<TagLabel>),
    CustomField(CustomField),
}

/// What `task`, at `status`, holds in the field of `column` on `today`.
pub fn cell_value(column: &Column, task: &Task, status: &Status, today: Date) -> CellValue {
    let done = status.is_done();
    let day = |instant: Option<SystemTime>| {
        local_date(instant?).map(|day| SharedString::from(day_label(day, today)))
    };
    let duration = |duration: Option<Duration>| duration.map(|d| duration_label(d).into());
    match &column.field {
        ColumnField::Assignees => CellValue::Assignees(task.assignees.clone()),
        ColumnField::Priority => CellValue::Priority(task.priority),
        ColumnField::DueDate => {
            CellValue::DueDate(task.due_date.and_then(|due| DueDate::new(due, done, today)))
        }
        ColumnField::StartDate => CellValue::StartDate(day(task.start_date)),
        ColumnField::DateCreated => CellValue::Date(day(task.created_at)),
        ColumnField::DateUpdated => CellValue::Date(day(task.updated_at)),
        ColumnField::DateClosed => CellValue::Date(day(task.closed_at)),
        ColumnField::DateDone => CellValue::Date(day(task.done_at)),
        ColumnField::Status => CellValue::Status(status.clone()),
        ColumnField::TaskId => CellValue::Data(Some(
            task.custom_id
                .clone()
                .unwrap_or_else(|| task.id.clone())
                .into(),
        )),
        ColumnField::TimeEstimate => CellValue::Data(duration(task.time_estimate)),
        ColumnField::TimeTracked => CellValue::Data(duration(task.time_spent)),
        ColumnField::SprintPoints => {
            CellValue::Data(task.points.map(|points| number_label(points).into()))
        }
        ColumnField::Tags => CellValue::Tags(tag_labels(task)),
        ColumnField::CustomField(id) => task
            .custom_fields
            .iter()
            .find(|field| field.id == *id)
            .cloned()
            .map_or(CellValue::Data(None), CellValue::CustomField),
    }
}

/// What the cells of one row share as they are drawn.
pub struct CellContext<'a> {
    pub task_id: &'a SharedString,
    pub board: &'a Entity<Board>,
    /// Whether the row is under the pointer or its Task open, which shows the flag of no
    /// priority.
    pub lit: bool,
    /// The fill of the row, which rings the avatars.
    pub ring: Hsla,
    /// Whether the Task is done, which mutes its dates.
    pub done: bool,
    pub today: Date,
}

impl CellContext<'_> {
    /// The id of the part `name` of the row, among those of the other rows.
    fn part_id(&self, name: &str) -> SharedString {
        SharedString::from(format!("list-{name}-{}", self.task_id))
    }

    fn target(&self) -> EditTarget {
        EditTarget::task(self.board, self.task_id)
    }
}

/// The cell of `value`, `width` wide.
pub fn cell_element(value: CellValue, width: ColumnWidth, context: &CellContext) -> Div {
    let content = match value {
        CellValue::Assignees(assignees) => assignees_value(&assignees, context),
        CellValue::Priority(priority) => priority_value(priority, context),
        CellValue::DueDate(due) => {
            let (label, color, weight) = due_look(due.as_ref(), context.done);
            dates_value("due", label, color, weight, context)
        }
        CellValue::StartDate(start) => dates_value(
            "start",
            start,
            colors().text_strong,
            FontWeight::NORMAL,
            context,
        ),
        CellValue::Date(day) => text(day, colors().text_strong).into_any_element(),
        CellValue::Status(status) => status_value(&status),
        CellValue::Data(data) => text(data, colors().text_strong)
            .data_font()
            .into_any_element(),
        CellValue::Tags(tags) => tags_value(&tags),
        CellValue::CustomField(field) => custom_field_cell(&field, context),
    };
    column_cell(width)
        .flex()
        .items_center()
        .min_w_0()
        .text_size(px(SMALL_TEXT_SIZE))
        .child(content)
}

/// `value` in `color`, cut short with an ellipsis; a dash when there is none.
fn text(value: Option<SharedString>, color: u32) -> Div {
    let (value, color) = match value {
        Some(value) => (value, color),
        None => (SharedString::from(EMPTY), colors().muted),
    };
    div()
        .min_w_0()
        .truncate()
        .text_color(rgb(color))
        .child(value)
}

/// The avatars of the assignees, ringed in the row's fill, which open the assignee menu.
fn assignees_value(assignees: &[User], context: &CellContext) -> AnyElement {
    let trigger = AssigneeTrigger::row(context.part_id("assignees"), assignees, context.ring);
    AssigneeMenu::new(
        context.part_id("assignee-menu"),
        context.board,
        context.target(),
        trigger,
    )
    .into_any_element()
}

/// The flag of the priority and its name, which open the priority menu. A Task of no priority
/// shows a faint flag only while the row is lit.
fn priority_value(priority: Option<Priority>, context: &CellContext) -> AnyElement {
    let trigger = PriorityTrigger::new(context.part_id("priority"), priority)
        .revealed(context.lit)
        .labeled(true);
    let menu = PriorityMenu::new(context.part_id("priority-menu"), context.target(), trigger);
    // The flag sits where the column's title starts: its square reaches out to the left.
    div().ml(px(-FLAG_INSET)).child(menu).into_any_element()
}

/// How a due date reads in its column: as the design marks only today's, a Task due tomorrow
/// reads plain here.
fn due_look(due: Option<&DueDate>, done: bool) -> (Option<SharedString>, u32, FontWeight) {
    let Some(due) = due else {
        return (None, colors().muted, FontWeight::NORMAL);
    };
    let (color, weight) = match due.tone {
        DueTone::Overdue => (colors().danger, FontWeight::SEMIBOLD),
        DueTone::Soon if due.is_today => (colors().due_soon_text, FontWeight::SEMIBOLD),
        DueTone::Soon | DueTone::Neutral if done => (colors().muted, FontWeight::NORMAL),
        DueTone::Soon | DueTone::Neutral => (colors().text_strong, FontWeight::NORMAL),
    };
    (Some(due.short_label.clone()), color, weight)
}

/// A date of the Task that opens the date picker, named `name` among the parts of the row.
fn dates_value(
    name: &str,
    label: Option<SharedString>,
    color: u32,
    weight: FontWeight,
    context: &CellContext,
) -> AnyElement {
    let trigger =
        value_trigger(context.part_id(name)).child(text(label, color).font_weight(weight));
    shrinkable(DatesMenu::new(
        context.part_id(&format!("{name}-menu")),
        context.target(),
        trigger,
    ))
}

/// The dot of the Status in its colour, and its name.
fn status_value(status: &Status) -> AnyElement {
    h_flex()
        .min_w_0()
        .items_center()
        .gap(px(6.))
        .child(status_dot(status_color(status.color.as_deref())))
        .child(text(
            Some(status_label(&status.name).into()),
            colors().text_strong,
        ))
        .into_any_element()
}

/// The tags as pills, those that do not fit cut off at the edge of the column.
fn tags_value(tags: &[TagLabel]) -> AnyElement {
    if tags.is_empty() {
        return text(None, colors().muted).into_any_element();
    }
    h_flex()
        .min_w_0()
        .overflow_hidden()
        .gap(px(TAG_GAP))
        .children(tags.iter().map(tag_pill))
        .into_any_element()
}

/// What the Task holds in the Custom Field `field`, which opens its editor when this client
/// changes it.
fn custom_field_cell(field: &CustomField, context: &CellContext) -> AnyElement {
    let value = custom_value(field, context.today);
    if !FieldEditor::edits(field) {
        return value;
    }
    let id = SharedString::from(format!("list-field-{}-{}", context.task_id, field.id));
    let trigger = value_trigger(id.clone()).child(value);
    let editor = FieldEditor::new(id, context.board, context.task_id, field, trigger)
        .map_or_else(|| div().into_any_element(), IntoElement::into_any_element);
    shrinkable(editor)
}

/// The value of a Custom Field as a cell shows it: a box ticked or not alone, a dash for an empty
/// field.
fn custom_value(field: &CustomField, today: Date) -> AnyElement {
    match (&field.value, &field.kind) {
        (Some(FieldValue::Checkbox(ticked)), _) => checkbox(*ticked),
        (None, FieldKind::Checkbox) => checkbox(false),
        (Some(FieldValue::Choices(choices)), _) => choices_line(choices),
        (Some(value), _) => div()
            .debug_selector(|| "list-field-value".into())
            .min_w_0()
            .overflow_hidden()
            .text_color(rgb(colors().text_strong))
            .child(field_value(value, today))
            .into_any_element(),
        (None, _) => text(None, colors().muted).into_any_element(),
    }
}

/// The options picked, on one line as the row is one line high, those that do not fit cut off
/// at the edge of the column, as the tags are.
fn choices_line(choices: &[FieldChoice]) -> AnyElement {
    h_flex()
        .debug_selector(|| "list-field-value".into())
        .min_w_0()
        .overflow_hidden()
        .gap(px(TAG_GAP))
        .children(choices.iter().map(choice_badge))
        .into_any_element()
}

fn checkbox(ticked: bool) -> AnyElement {
    let (icon, color) = if ticked {
        (IconName::SquareCheck, colors().accent)
    } else {
        (IconName::Square, colors().muted)
    };
    Icon::new(icon)
        .size(px(CHECK_SIZE))
        .text_color(rgb(color))
        .into_any_element()
}

/// `element` as a part of its cell that gives up room down to nothing, so that the value in it is
/// cut short at the edge of the column rather than spilling over the next one.
fn shrinkable(element: impl IntoElement) -> AnyElement {
    div().min_w_0().child(element).into_any_element()
}

/// A value of the row that opens its menu, with room around it that the pointer fills, laid
/// over the gap so that the value stays on its column.
fn value_trigger(id: impl Into<ElementId>) -> HoverSurface {
    HoverSurface::new(id, px(RADIUS_SMALL))
        .flex()
        .min_w_0()
        .items_center()
        .h(px(VALUE_HEIGHT))
        .px(px(VALUE_PADDING))
        .mx(px(-VALUE_PADDING))
}

#[cfg(test)]
mod tests {
    use clickup::{BoardContent, FieldChoice, StatusKind};
    use gpui_kit::{Context, Pixels, Render, Size, TestAppContext, Window, black, div};
    use jiff::civil::date;

    use super::*;
    use crate::features::board::fixtures::{status_of_kind as status, task};
    use crate::features::board::state::loaded_board;

    /// The cell of the Custom Field `field` of the Task `a`, on a column `width` wide.
    struct FieldCell {
        board: Entity<Board>,
        field: CustomField,
        width: ColumnWidth,
    }

    impl Render for FieldCell {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let task_id = SharedString::from("a");
            let context = CellContext {
                task_id: &task_id,
                board: &self.board,
                lit: false,
                ring: black(),
                done: false,
                today: date(2026, 12, 18),
            };
            let value = CellValue::CustomField(self.field.clone());
            div()
                .flex()
                .w(px(800.))
                .child(cell_element(value, self.width, &context))
        }
    }

    /// The size of what shows of the value of `field` in its cell, on a column `width` wide,
    /// and the size of the element `selector` in it.
    fn sizes(
        field: CustomField,
        width: ColumnWidth,
        selector: &'static str,
    ) -> (Size<Pixels>, Size<Pixels>) {
        let mut cx = TestAppContext::single();
        cx.update(gpui_kit::init);
        let board = loaded_board(
            &mut cx,
            BoardContent {
                statuses: vec![status("open", StatusKind::Open)],
                tasks: vec![task("a", "open", 0.)],
            },
        );
        let (_, cx) = cx.add_window_view(|_, _| FieldCell {
            board,
            field,
            width,
        });
        cx.run_until_parked();
        let mut size_of = |selector| cx.debug_bounds(selector).expect(selector).size;
        (size_of("list-field-value"), size_of(selector))
    }

    /// The width of what shows of the value of `field` in its cell, on a column `width` wide,
    /// and the width of the element `selector` in it.
    fn widths(field: CustomField, width: ColumnWidth, selector: &'static str) -> (Pixels, Pixels) {
        let (shown, element) = sizes(field, width, selector);
        (shown.width, element.width)
    }

    fn field(kind: FieldKind, value: FieldValue) -> CustomField {
        CustomField {
            id: "f-env".to_owned(),
            name: "Env.".to_owned(),
            kind,
            value: Some(value),
        }
    }

    #[test]
    fn a_label_shows_whole_in_a_column_wide_enough() {
        let staging = FieldChoice {
            id: "staging".to_owned(),
            name: "STAGING".to_owned(),
            color: Some("#0091ff".to_owned()),
        };
        let labels = field(
            FieldKind::Labels(vec![staging.clone()]),
            FieldValue::Choices(vec![staging]),
        );

        let (shown, badge) = widths(labels, ColumnWidth::growing(300.), "choice-badge");

        assert_eq!(shown, badge);
    }

    #[test]
    fn several_labels_stay_on_one_line_in_a_narrow_column() {
        let choice = |id: &str, name: &str| FieldChoice {
            id: id.to_owned(),
            name: name.to_owned(),
            color: Some("#0091ff".to_owned()),
        };
        let picked = vec![
            choice("orders", "Order management"),
            choice("exhibitor", "Exhibitor space"),
        ];
        let labels = field(
            FieldKind::Labels(picked.clone()),
            FieldValue::Choices(picked),
        );

        let (shown, badge) = sizes(labels, ColumnWidth::fixed(120.), "choice-badge");

        assert_eq!(shown.height, badge.height);
    }

    #[test]
    fn a_long_text_is_cut_short_at_the_edge_of_its_column() {
        let text = field(
            FieldKind::Text,
            FieldValue::Text("a text far longer than its column is wide".to_owned()),
        );

        let (shown, _) = widths(text, ColumnWidth::fixed(100.), "list-field-value");

        assert_eq!(shown, px(100.));
    }
}
