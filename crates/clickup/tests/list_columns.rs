//! Reading the columns of the List view of a List, driven through the public client against a
//! simulated ClickUp.

mod common;

use clickup::{ColumnField, ListColumn, ListColumns};
use serde_json::{Value, json};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

/// Answers the read of the views of the List `900` with `body`, and reads its columns.
async fn columns_answered(body: Value) -> Option<ListColumns> {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/list/900/view"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .expect(1)
        .mount(&server)
        .await;
    client_for(&server)
        .list_columns("900")
        .await
        .expect("the views are read")
}

fn column(field: ColumnField, width: f32) -> ListColumn {
    ListColumn {
        field,
        width,
        title: None,
    }
}

#[tokio::test]
async fn reads_the_shown_columns_of_the_list_view_in_their_order() {
    let columns = columns_answered(json!({
        "views": [{
            "id": "3c-107",
            "type": "list",
            "columns": {"fields": [
                {"field": "dateCreated", "idx": 3, "width": 100, "hidden": false, "name": null},
                {"field": "dueDate", "idx": 0, "width": 100, "hidden": true, "name": null},
                {"field": "priority", "idx": 1, "width": 80, "hidden": false, "name": null},
                {"field": "cf_5beca509", "idx": 2, "width": 102, "hidden": false, "name": "Env."},
                {"field": "latestComment", "idx": 4, "width": 116, "hidden": false},
                {"field": "name", "idx": 5, "width": 736, "hidden": true},
            ]},
        }],
    }))
    .await;

    let expected = ListColumns {
        name_width: Some(736.),
        columns: vec![
            column(ColumnField::Priority, 80.),
            ListColumn {
                title: Some("Env.".to_owned()),
                ..column(ColumnField::CustomField("5beca509".to_owned()), 102.)
            },
            column(ColumnField::DateCreated, 100.),
        ],
    };
    assert_eq!(columns, Some(expected));
}

#[tokio::test]
async fn prefers_the_required_list_view_to_the_others() {
    let view = |field: &str| {
        json!({"type": "list", "columns": {"fields": [
            {"field": field, "idx": 0, "width": 90, "hidden": false},
        ]}})
    };
    let columns = columns_answered(json!({
        "views": [view("priority")],
        "required_views": {"list": view("assignee"), "board": null},
    }))
    .await;

    let fields: Vec<ColumnField> = columns
        .map(|columns| {
            columns
                .columns
                .into_iter()
                .map(|column| column.field)
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(fields, [ColumnField::Assignees]);
}

#[tokio::test]
async fn a_list_without_a_list_view_has_no_columns() {
    let columns = columns_answered(json!({
        "views": [{"type": "board", "columns": {"fields": [
            {"field": "priority", "idx": 0, "width": 90, "hidden": false},
        ]}}],
    }))
    .await;

    assert_eq!(columns, None);
}
