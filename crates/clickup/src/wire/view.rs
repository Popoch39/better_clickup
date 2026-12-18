//! Payloads of the views of a List: the columns of its List view.

use serde::Deserialize;

use crate::model::{ColumnField, ListColumn, ListColumns};

/// The field key of the column of the names, which ClickUp lists among the others.
const NAME_FIELD: &str = "name";
/// The prefix of the field key of a Custom Field column, before the id of the field.
const CUSTOM_FIELD_PREFIX: &str = "cf_";

/// Body of `GET /v2/list/{list_id}/view`: the views of the List, and the views every List has,
/// of which the List view is read.
#[derive(Deserialize)]
pub(crate) struct ViewsEnvelope {
    #[serde(default)]
    views: Vec<WireView>,
    /// Read loosely: ClickUp sends `null` for a required view a List does not have.
    #[serde(default)]
    required_views: Option<serde_json::Value>,
}

impl ViewsEnvelope {
    /// The columns of the List view of the List: its required List view, or else its first view
    /// of the kind; none when it has no List view that sets columns.
    pub(crate) fn list_columns(self) -> Option<ListColumns> {
        let required = self
            .required_views
            .and_then(|mut views| views.get_mut("list").map(serde_json::Value::take))
            .and_then(|view| serde_json::from_value::<WireView>(view).ok());
        let view = required.filter(WireView::has_columns).or_else(|| {
            self.views
                .into_iter()
                .find(|view| view.is_list() && view.has_columns())
        })?;
        view.columns.map(WireColumns::into_list_columns)
    }
}

#[derive(Deserialize)]
struct WireView {
    #[serde(rename = "type")]
    kind: Option<String>,
    columns: Option<WireColumns>,
}

impl WireView {
    fn is_list(&self) -> bool {
        self.kind.as_deref() == Some("list")
    }

    fn has_columns(&self) -> bool {
        self.columns
            .as_ref()
            .is_some_and(|columns| !columns.fields.is_empty())
    }
}

#[derive(Deserialize)]
struct WireColumns {
    #[serde(default)]
    fields: Vec<WireColumn>,
}

impl WireColumns {
    /// The columns shown, in their order, and the width of the names.
    fn into_list_columns(mut self) -> ListColumns {
        // Stable, so columns without a place keep the order ClickUp sent them in.
        self.fields.sort_by(|a, b| {
            a.idx
                .unwrap_or(f64::MAX)
                .total_cmp(&b.idx.unwrap_or(f64::MAX))
        });
        let name_width = self
            .fields
            .iter()
            .find(|column| column.field == NAME_FIELD)
            .and_then(|column| column.width);
        let columns = self
            .fields
            .into_iter()
            .filter(|column| !column.hidden)
            .filter_map(WireColumn::into_list_column)
            .collect();
        ListColumns {
            name_width,
            columns,
        }
    }
}

#[derive(Deserialize)]
struct WireColumn {
    field: String,
    #[serde(default)]
    hidden: bool,
    idx: Option<f64>,
    width: Option<f32>,
    name: Option<String>,
}

/// The width of a column that does not say.
const DEFAULT_WIDTH: f32 = 100.;

impl WireColumn {
    /// The column, unless it shows what this client does not.
    fn into_list_column(self) -> Option<ListColumn> {
        Some(ListColumn {
            field: column_field(&self.field)?,
            width: self.width.unwrap_or(DEFAULT_WIDTH),
            title: self.name.filter(|name| !name.trim().is_empty()),
        })
    }
}

/// What the column of field key `key` shows, as ClickUp names it, in either case it uses;
/// none for a field this client does not show.
fn column_field(key: &str) -> Option<ColumnField> {
    if let Some(id) = key.strip_prefix(CUSTOM_FIELD_PREFIX) {
        return Some(ColumnField::CustomField(id.to_owned()));
    }
    let field = match key {
        "assignee" | "assignees" => ColumnField::Assignees,
        "priority" => ColumnField::Priority,
        "dueDate" | "due_date" => ColumnField::DueDate,
        "startDate" | "start_date" => ColumnField::StartDate,
        "dateCreated" | "date_created" => ColumnField::DateCreated,
        "dateUpdated" | "date_updated" => ColumnField::DateUpdated,
        "dateClosed" | "date_closed" => ColumnField::DateClosed,
        "dateDone" | "date_done" => ColumnField::DateDone,
        "status" => ColumnField::Status,
        "id" | "customId" | "custom_id" => ColumnField::TaskId,
        "timeEstimate" | "time_estimate" => ColumnField::TimeEstimate,
        "timeLogged" | "time_logged" | "timeSpent" | "time_spent" => ColumnField::TimeTracked,
        "pointsEstimate" | "points" => ColumnField::SprintPoints,
        "tag" | "tags" => ColumnField::Tags,
        _ => return None,
    };
    Some(field)
}
