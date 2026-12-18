//! The columns of the List view after the names of the Tasks: those the user set in ClickUp for
//! the List, or the view's own while ClickUp sets none, each with its title and width.

use clickup::{BoardContent, ColumnField, CustomField, FieldKind, ListColumns};
use gpui_kit::SharedString;

/// How wide the names are when ClickUp does not say.
const DEFAULT_NAME_WIDTH: f32 = 560.;
/// How narrow the names get before the columns after them are cut off at the edge of the panel.
pub const NAME_MIN_WIDTH: f32 = 200.;
/// How narrow a column gets, whatever ClickUp says.
const MIN_WIDTH: f32 = 56.;
/// How wide a column of checkboxes gets at most: its box and its title need no more.
const CHECKBOX_MAX_WIDTH: f32 = 80.;
/// How narrow a column of words (a text, a dropdown, labels, tags) gets, so that a pill fits.
const WORDS_MIN_WIDTH: f32 = 120.;

/// How wide a column is: its width, and whether it takes a share of the room the row leaves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColumnWidth {
    pub base: f32,
    pub grows: bool,
}

impl ColumnWidth {
    /// A column `base` wide.
    pub fn fixed(base: f32) -> Self {
        Self { base, grows: false }
    }

    /// A column at least `base` wide, which takes a share of the room the row leaves.
    pub fn growing(base: f32) -> Self {
        Self { base, grows: true }
    }
}

/// A column after the names: what it shows of each Task, its title and its width.
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub field: ColumnField,
    pub title: SharedString,
    pub width: ColumnWidth,
}

/// How the List view lays out its rows: the width of the names, then the columns.
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnLayout {
    pub name_width: f32,
    pub columns: Vec<Column>,
}

impl ColumnLayout {
    /// Whether a column shows `field`.
    pub fn shows(&self, field: &ColumnField) -> bool {
        self.columns.iter().any(|column| column.field == *field)
    }
}

/// The view's own columns: the assignees, the due date and the priority.
impl Default for ColumnLayout {
    fn default() -> Self {
        let column = |field: ColumnField, width: f32| Column {
            title: builtin_title(&field).unwrap_or_default().into(),
            field,
            width: ColumnWidth::fixed(width),
        };
        Self {
            name_width: DEFAULT_NAME_WIDTH,
            columns: vec![
                column(ColumnField::Assignees, 112.),
                column(ColumnField::DueDate, 104.),
                column(ColumnField::Priority, 104.),
            ],
        }
    }
}

/// The layout of the rows of the board `content`: the columns of `view`, the List view the
/// user set in ClickUp, or the view's own without one. A Custom Field no Task of the board holds
/// has no name to show, and is left out. A column of checkboxes stays narrow, and the columns of
/// words share the room the row leaves.
pub fn column_layout(view: Option<&ListColumns>, content: &BoardContent) -> ColumnLayout {
    let Some(view) = view else {
        return ColumnLayout::default();
    };
    let columns = view
        .columns
        .iter()
        .filter_map(|column| {
            let held = held_field(&column.field, content);
            let title = match &column.title {
                Some(title) => SharedString::from(title.clone()),
                None => field_title(&column.field, held)?,
            };
            Some(Column {
                field: column.field.clone(),
                title,
                width: column_width(&column.field, held, column.width),
            })
        })
        .collect();
    ColumnLayout {
        name_width: view
            .name_width
            .unwrap_or(DEFAULT_NAME_WIDTH)
            .max(NAME_MIN_WIDTH),
        columns,
    }
}

/// The Custom Field a column of `field` shows, as a Task of the board `content` holds it.
fn held_field<'a>(field: &ColumnField, content: &'a BoardContent) -> Option<&'a CustomField> {
    let ColumnField::CustomField(id) = field else {
        return None;
    };
    content
        .tasks
        .iter()
        .flat_map(|task| &task.custom_fields)
        .find(|custom_field| custom_field.id == *id)
}

/// The title of a column of `field`, as ClickUp names it: a Custom Field by the name of `held`.
fn field_title(field: &ColumnField, held: Option<&CustomField>) -> Option<SharedString> {
    match field {
        ColumnField::CustomField(_) => held.map(|custom_field| custom_field.name.clone().into()),
        _ => builtin_title(field).map(SharedString::from),
    }
}

/// How wide a column of `field` is, ClickUp drawing it `clickup_width` wide: a column of
/// checkboxes no wider than its box and title, a column of words at least as wide as a pill and
/// growing into the room the row leaves, any other as ClickUp draws it.
fn column_width(
    field: &ColumnField,
    held: Option<&CustomField>,
    clickup_width: f32,
) -> ColumnWidth {
    let kind = held.map(|custom_field| &custom_field.kind);
    match (field, kind) {
        (ColumnField::CustomField(_), Some(FieldKind::Checkbox)) => {
            ColumnWidth::fixed(clickup_width.clamp(MIN_WIDTH, CHECKBOX_MAX_WIDTH))
        }
        (ColumnField::Tags, _)
        | (
            ColumnField::CustomField(_),
            Some(FieldKind::Text | FieldKind::Dropdown(_) | FieldKind::Labels(_)),
        ) => ColumnWidth::growing(clickup_width.max(WORDS_MIN_WIDTH)),
        _ => ColumnWidth::fixed(clickup_width.max(MIN_WIDTH)),
    }
}

/// The title ClickUp gives a column of a field of every Task.
fn builtin_title(field: &ColumnField) -> Option<&'static str> {
    let title = match field {
        ColumnField::Assignees => "Assignee",
        ColumnField::Priority => "Priority",
        ColumnField::DueDate => "Due date",
        ColumnField::StartDate => "Start date",
        ColumnField::DateCreated => "Date created",
        ColumnField::DateUpdated => "Date updated",
        ColumnField::DateClosed => "Date closed",
        ColumnField::DateDone => "Date done",
        ColumnField::Status => "Status",
        ColumnField::TaskId => "Task ID",
        ColumnField::TimeEstimate => "Time estimate",
        ColumnField::TimeTracked => "Time tracked",
        ColumnField::SprintPoints => "Sprint points",
        ColumnField::Tags => "Tags",
        ColumnField::CustomField(_) => return None,
    };
    Some(title)
}

#[cfg(test)]
mod tests {
    use clickup::{CustomField, FieldKind, ListColumn, StatusKind, Task};

    use super::*;
    use crate::features::board::fixtures::{status_of_kind as status, task};

    /// A board of one Task, which holds the Custom Fields `Env.`, a text, and `Confirmed`, a
    /// checkbox.
    fn board() -> BoardContent {
        let field = |id: &str, name: &str, kind: FieldKind| CustomField {
            id: id.to_owned(),
            name: name.to_owned(),
            kind,
            value: None,
        };
        BoardContent {
            statuses: vec![status("open", StatusKind::Open)],
            tasks: vec![Task {
                custom_fields: vec![
                    field("f-env", "Env.", FieldKind::Text),
                    field("f-confirmed", "Confirmed", FieldKind::Checkbox),
                ],
                ..task("a", "open", 0.)
            }],
        }
    }

    /// The width of the only column of `field`, ClickUp drawing it `width` wide.
    fn width_of(field: ColumnField, width: f32) -> ColumnWidth {
        let view = ListColumns {
            name_width: None,
            columns: vec![column(field, width)],
        };
        column_layout(Some(&view), &board()).columns[0].width
    }

    fn column(field: ColumnField, width: f32) -> ListColumn {
        ListColumn {
            field,
            width,
            title: None,
        }
    }

    /// The titles of the columns of `layout`, in their order.
    fn titles(layout: &ColumnLayout) -> Vec<&str> {
        layout
            .columns
            .iter()
            .map(|column| column.title.as_ref())
            .collect()
    }

    #[test]
    fn without_columns_from_clickup_the_view_shows_its_own() {
        let layout = column_layout(None, &board());

        assert_eq!(titles(&layout), ["Assignee", "Due date", "Priority"]);
    }

    #[test]
    fn names_each_column_as_clickup_does_and_a_custom_field_by_its_name() {
        let view = ListColumns {
            name_width: Some(736.),
            columns: vec![
                column(ColumnField::Priority, 80.),
                column(ColumnField::CustomField("f-env".to_owned()), 102.),
                column(ColumnField::DateCreated, 100.),
            ],
        };

        let layout = column_layout(Some(&view), &board());

        assert_eq!(titles(&layout), ["Priority", "Env.", "Date created"]);
    }

    #[test]
    fn keeps_the_title_the_user_gave_a_column() {
        let view = ListColumns {
            name_width: None,
            columns: vec![ListColumn {
                title: Some("Owner".to_owned()),
                ..column(ColumnField::Assignees, 80.)
            }],
        };

        let layout = column_layout(Some(&view), &board());

        assert_eq!(titles(&layout), ["Owner"]);
    }

    #[test]
    fn leaves_out_a_custom_field_no_task_holds() {
        let view = ListColumns {
            name_width: None,
            columns: vec![column(ColumnField::CustomField("gone".to_owned()), 90.)],
        };

        let layout = column_layout(Some(&view), &board());

        assert!(layout.columns.is_empty());
    }

    #[test]
    fn a_column_of_checkboxes_stays_narrow() {
        let width = width_of(ColumnField::CustomField("f-confirmed".to_owned()), 200.);

        assert_eq!(width, ColumnWidth::fixed(CHECKBOX_MAX_WIDTH));
    }

    #[test]
    fn a_column_of_words_fits_a_pill_and_grows_into_the_room_left() {
        let width = width_of(ColumnField::CustomField("f-env".to_owned()), 80.);

        assert_eq!(width, ColumnWidth::growing(WORDS_MIN_WIDTH));
    }

    #[test]
    fn a_column_of_dates_keeps_the_width_clickup_gives_it() {
        let width = width_of(ColumnField::DateCreated, 100.);

        assert_eq!(width, ColumnWidth::fixed(100.));
    }

    #[test]
    fn takes_the_width_clickup_gives_the_names() {
        let view = ListColumns {
            name_width: Some(736.),
            columns: Vec::new(),
        };

        assert_eq!(column_layout(Some(&view), &board()).name_width, 736.);
    }
}
