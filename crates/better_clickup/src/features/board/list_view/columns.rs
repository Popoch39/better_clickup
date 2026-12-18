//! The columns of the List view after the names of the Tasks: those the user set in ClickUp for
//! the List, or the view's own while ClickUp sets none, each with its title and width.

use clickup::{BoardContent, ColumnField, ListColumns};
use gpui_kit::SharedString;

/// How wide the names are when ClickUp does not say.
const DEFAULT_NAME_WIDTH: f32 = 560.;
/// How narrow the names get before the columns after them are cut off at the edge of the panel.
pub const NAME_MIN_WIDTH: f32 = 200.;
/// How narrow a column gets, whatever ClickUp says.
const MIN_WIDTH: f32 = 56.;

/// A column after the names: what it shows of each Task, its title and its width.
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub field: ColumnField,
    pub title: SharedString,
    pub width: f32,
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
            width,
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
/// has no name to show, and is left out.
pub fn column_layout(view: Option<&ListColumns>, content: &BoardContent) -> ColumnLayout {
    let Some(view) = view else {
        return ColumnLayout::default();
    };
    let columns = view
        .columns
        .iter()
        .filter_map(|column| {
            let title = match &column.title {
                Some(title) => SharedString::from(title.clone()),
                None => field_title(&column.field, content)?,
            };
            Some(Column {
                field: column.field.clone(),
                title,
                width: column.width.max(MIN_WIDTH),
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

/// The title of a column of `field`, as ClickUp names it: a Custom Field by its name.
fn field_title(field: &ColumnField, content: &BoardContent) -> Option<SharedString> {
    match field {
        ColumnField::CustomField(id) => content
            .tasks
            .iter()
            .flat_map(|task| &task.custom_fields)
            .find(|custom_field| custom_field.id == *id)
            .map(|custom_field| custom_field.name.clone().into()),
        _ => builtin_title(field).map(SharedString::from),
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

    /// A board of one Task, which holds the Custom Field `Env.`.
    fn board() -> BoardContent {
        let env = CustomField {
            id: "f-env".to_owned(),
            name: "Env.".to_owned(),
            kind: FieldKind::Text,
            value: None,
        };
        BoardContent {
            statuses: vec![status("open", StatusKind::Open)],
            tasks: vec![Task {
                custom_fields: vec![env],
                ..task("a", "open", 0.)
            }],
        }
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
    fn takes_the_width_clickup_gives_the_names() {
        let view = ListColumns {
            name_width: Some(736.),
            columns: Vec::new(),
        };

        assert_eq!(column_layout(Some(&view), &board()).name_width, 736.);
    }
}
