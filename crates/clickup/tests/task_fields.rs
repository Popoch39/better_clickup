//! The time estimate, the tracked time, the Sprint points, the tags and the Custom Fields of a
//! Task, driven through the public client against a simulated ClickUp.

mod common;

use std::time::{Duration, SystemTime};

use clickup::{FieldChoice, FieldInput, FieldKind, FieldValue, Tag, Task, User};
use serde_json::{Value, json};
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

fn ok(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

/// The Task `abc` of the List 900 as ClickUp sends it, with `fields` laid over it.
fn wire_task(fields: Value) -> Value {
    let mut task = json!({
        "id": "abc",
        "name": "Write the release notes",
        "status": {"status": "to do", "color": "#87909e", "type": "open", "orderindex": 0},
        "orderindex": "1.00000",
        "parent": null,
        "archived": false,
        "list": {"id": "900"},
    });
    if let (Some(task), Some(fields)) = (task.as_object_mut(), fields.as_object()) {
        task.extend(fields.clone());
    }
    task
}

/// The Task `abc` read with `fields` laid over it.
async fn read_task(fields: Value) -> Task {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/task/abc"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(ok(wire_task(fields)))
        .mount(&server)
        .await;
    client_for(&server)
        .task_in_list("900", "abc")
        .await
        .expect("the Task reads")
        .expect("the Task is in the List")
}

/// The value of the Custom Field `name` of `task`.
fn field_value<'a>(task: &'a Task, name: &str) -> Option<&'a FieldValue> {
    task.custom_fields
        .iter()
        .find(|field| field.name == name)?
        .value
        .as_ref()
}

#[tokio::test]
async fn reads_the_estimate_and_the_tracked_time_in_milliseconds_as_string_or_number() {
    let task = read_task(json!({"time_estimate": "8640000", "time_spent": 1_800_000})).await;

    assert_eq!(
        (task.time_estimate, task.time_spent),
        (
            Some(Duration::from_secs(8_640)),
            Some(Duration::from_secs(1_800))
        )
    );
}

#[tokio::test]
async fn no_time_tracked_reads_as_none() {
    let task = read_task(json!({"time_estimate": null, "time_spent": 0})).await;

    assert_eq!((task.time_estimate, task.time_spent), (None, None));
}

#[tokio::test]
async fn reads_the_points_and_the_space() {
    let task = read_task(json!({"points": 3.5, "space": {"id": "7002367"}})).await;

    assert_eq!(
        (task.points, task.space_id.as_deref()),
        (Some(3.5), Some("7002367"))
    );
}

/// The Custom Fields most tests of their values read, one of each kind.
fn custom_fields() -> Value {
    json!({"custom_fields": [
        {"id": "f1", "name": "Stage", "type": "drop_down", "value": 1,
         "type_config": {"options": [
            {"id": "o1", "name": "Draft", "color": "#aaaaaa", "orderindex": 0},
            {"id": "o2", "name": "Review", "color": "#ff0000", "orderindex": 1},
         ]}},
        {"id": "f2", "name": "Areas", "type": "labels", "value": ["l2"],
         "type_config": {"options": [
            {"id": "l1", "label": "Sync", "color": null},
            {"id": "l2", "label": "Offline", "color": "#00ff00"},
         ]}},
        {"id": "f3", "name": "Size", "type": "number", "value": "8"},
        {"id": "f4", "name": "Budget", "type": "currency", "value": 12.5,
         "type_config": {"currency_type": "EUR"}},
        {"id": "f5", "name": "Shipped", "type": "checkbox", "value": "true"},
        {"id": "f6", "name": "Reviewer", "type": "users",
         "value": [{"id": 183, "username": "Maya Chen", "initials": "MC"}]},
        {"id": "f7", "name": "Launch", "type": "date", "value": "1765411200000"},
        {"id": "f8", "name": "Notes", "type": "short_text"},
        {"id": "f9", "name": "Quality", "type": "emoji", "value": 3, "type_config": {"count": 4}},
        {"id": "f10", "name": "Done", "type": "manual_progress", "value": {"percent_completed": 40}},
        {"name": "No id", "type": "short_text", "value": "lost"},
    ]})
}

#[tokio::test]
async fn reads_the_option_of_a_dropdown_by_its_place() {
    let task = read_task(custom_fields()).await;

    let review = FieldChoice {
        id: "o2".to_owned(),
        name: "Review".to_owned(),
        color: Some("#ff0000".to_owned()),
    };
    assert_eq!(
        field_value(&task, "Stage"),
        Some(&FieldValue::Choices(vec![review]))
    );
}

#[tokio::test]
async fn reads_the_labels_picked_by_their_ids() {
    let task = read_task(custom_fields()).await;

    let offline = FieldChoice {
        id: "l2".to_owned(),
        name: "Offline".to_owned(),
        color: Some("#00ff00".to_owned()),
    };
    assert_eq!(
        field_value(&task, "Areas"),
        Some(&FieldValue::Choices(vec![offline]))
    );
}

#[tokio::test]
async fn reads_numbers_money_checkboxes_dates_ratings_and_progress() {
    let task = read_task(custom_fields()).await;

    let launch = SystemTime::UNIX_EPOCH + Duration::from_millis(1_765_411_200_000);
    let values = ["Size", "Budget", "Shipped", "Launch", "Quality", "Done"]
        .map(|name| field_value(&task, name).cloned());
    assert_eq!(
        values,
        [
            Some(FieldValue::Number(8.)),
            Some(FieldValue::Money {
                amount: 12.5,
                currency: "EUR".to_owned()
            }),
            Some(FieldValue::Checkbox(true)),
            Some(FieldValue::Date(launch)),
            Some(FieldValue::Rating {
                given: 3,
                out_of: 4
            }),
            Some(FieldValue::Progress(40.)),
        ]
    );
}

#[tokio::test]
async fn reads_the_people_picked() {
    let task = read_task(custom_fields()).await;

    let maya = User {
        id: "183".to_owned(),
        username: "Maya Chen".to_owned(),
        initials: Some("MC".to_owned()),
        color: None,
        avatar_url: None,
    };
    assert_eq!(
        field_value(&task, "Reviewer"),
        Some(&FieldValue::People(vec![maya]))
    );
}

#[tokio::test]
async fn keeps_an_empty_field_and_leaves_out_one_that_does_not_read() {
    let task = read_task(custom_fields()).await;

    let names: Vec<&str> = task
        .custom_fields
        .iter()
        .map(|field| field.name.as_str())
        .collect();
    assert!(names.contains(&"Notes") && !names.contains(&"No id"));
    assert_eq!(field_value(&task, "Notes"), None);
}

/// The kind of the Custom Field `name` of `task`.
fn field_kind<'a>(task: &'a Task, name: &str) -> Option<&'a FieldKind> {
    task.custom_fields
        .iter()
        .find(|field| field.name == name)
        .map(|field| &field.kind)
}

#[tokio::test]
async fn a_dropdown_lists_all_its_options_in_their_order() {
    let task = read_task(custom_fields()).await;

    let names: Vec<&str> = match field_kind(&task, "Stage") {
        Some(FieldKind::Dropdown(choices)) => {
            choices.iter().map(|choice| choice.id.as_str()).collect()
        }
        other => panic!("a dropdown, got {other:?}"),
    };
    assert_eq!(names, ["o1", "o2"]);
}

#[tokio::test]
async fn tells_the_fields_this_client_changes_from_those_it_reads_only() {
    let task = read_task(custom_fields()).await;

    let kinds = ["Size", "Budget", "Shipped", "Notes", "Reviewer", "Launch"]
        .map(|name| field_kind(&task, name).cloned());
    assert_eq!(
        kinds,
        [
            Some(FieldKind::Number),
            Some(FieldKind::Money {
                currency: "EUR".to_owned()
            }),
            Some(FieldKind::Checkbox),
            Some(FieldKind::Text),
            Some(FieldKind::ReadOnly),
            Some(FieldKind::ReadOnly),
        ]
    );
}

/// Answers only a `POST` of the Custom Field `f1` of the Task `abc` with `body`, once.
async fn respond_to_field(server: &MockServer, body: Value) {
    Mock::given(method("POST"))
        .and(path("/v2/task/abc/field/f1"))
        .and(header("Authorization", AUTHORIZATION))
        .and(body_json(body))
        .respond_with(ok(json!({})))
        .expect(1)
        .mount(server)
        .await;
}

#[tokio::test]
async fn sets_a_dropdown_to_the_id_of_its_option() {
    let server = MockServer::start().await;
    respond_to_field(&server, json!({"value": "o2"})).await;

    client_for(&server)
        .set_custom_field("abc", "f1", Some(&FieldInput::Choice("o2".to_owned())))
        .await
        .expect("the field changes");
}

#[tokio::test]
async fn sets_labels_to_the_ids_of_those_picked() {
    let server = MockServer::start().await;
    respond_to_field(&server, json!({"value": ["l1", "l2"]})).await;

    let labels = FieldInput::Labels(vec!["l1".to_owned(), "l2".to_owned()]);
    client_for(&server)
        .set_custom_field("abc", "f1", Some(&labels))
        .await
        .expect("the field changes");
}

#[tokio::test]
async fn sets_text_numbers_and_checkboxes_as_they_are() {
    let server = MockServer::start().await;
    respond_to_field(&server, json!({"value": "Ship it"})).await;
    respond_to_field(&server, json!({"value": 12.5})).await;
    respond_to_field(&server, json!({"value": true})).await;
    let client = client_for(&server);

    for input in [
        FieldInput::Text("Ship it".to_owned()),
        FieldInput::Number(12.5),
        FieldInput::Checkbox(true),
    ] {
        client
            .set_custom_field("abc", "f1", Some(&input))
            .await
            .expect("the field changes");
    }
}

#[tokio::test]
async fn clears_a_field_by_deleting_its_value() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/v2/task/abc/field/f1"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(ok(json!({})))
        .expect(1)
        .mount(&server)
        .await;

    client_for(&server)
        .set_custom_field("abc", "f1", None)
        .await
        .expect("the field clears");
}

/// Answers only a `PUT` of the Task `abc` with `body`, once, with the Task.
async fn respond_to_change(server: &MockServer, body: Value) {
    Mock::given(method("PUT"))
        .and(path("/v2/task/abc"))
        .and(header("Authorization", AUTHORIZATION))
        .and(body_json(body))
        .respond_with(ok(wire_task(json!({}))))
        .expect(1)
        .mount(server)
        .await;
}

#[tokio::test]
async fn sends_the_estimate_in_milliseconds() {
    let server = MockServer::start().await;
    respond_to_change(&server, json!({"time_estimate": 9_000_000})).await;

    client_for(&server)
        .set_time_estimate("abc", Some(Duration::from_secs(9_000)))
        .await
        .expect("the estimate changes");
}

#[tokio::test]
async fn clears_the_estimate_with_null() {
    let server = MockServer::start().await;
    respond_to_change(&server, json!({"time_estimate": null})).await;

    client_for(&server)
        .set_time_estimate("abc", None)
        .await
        .expect("the estimate clears");
}

#[tokio::test]
async fn sends_the_points() {
    let server = MockServer::start().await;
    respond_to_change(&server, json!({"points": 5.0})).await;

    client_for(&server)
        .set_points("abc", Some(5.))
        .await
        .expect("the points change");
}

#[tokio::test]
async fn lists_the_tags_of_a_space_with_their_colours() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/space/7002367/tag"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(ok(json!({"tags": [
            {"name": "bug", "tag_fg": "#ffffff", "tag_bg": "#ea80fc", "creator": 183},
            {"name": "ui"},
        ]})))
        .mount(&server)
        .await;

    let tags = client_for(&server)
        .space_tags("7002367")
        .await
        .expect("the tags read");

    let bug = Tag {
        name: "bug".to_owned(),
        foreground: Some("#ffffff".to_owned()),
        background: Some("#ea80fc".to_owned()),
    };
    let ui = Tag {
        name: "ui".to_owned(),
        foreground: None,
        background: None,
    };
    assert_eq!(tags, [bug, ui]);
}

#[tokio::test]
async fn adds_a_tag_named_with_a_space_and_a_slash_by_its_encoded_name() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v2/task/abc/tag/needs%20review%2Fqa"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(ok(json!({})))
        .expect(1)
        .mount(&server)
        .await;

    client_for(&server)
        .add_tag("abc", "needs review/qa")
        .await
        .expect("the tag is added");
}

#[tokio::test]
async fn removes_a_tag() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/v2/task/abc/tag/bug"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(ok(json!({})))
        .expect(1)
        .mount(&server)
        .await;

    client_for(&server)
        .remove_tag("abc", "bug")
        .await
        .expect("the tag is removed");
}

#[tokio::test]
async fn reads_who_created_the_task() {
    let creator = json!({"id": 183, "username": "Hortense Beurdeley", "color": "#827718", "profilePicture": null});
    let task = read_task(json!({"creator": creator})).await;

    let expected = User {
        id: "183".to_owned(),
        username: "Hortense Beurdeley".to_owned(),
        initials: None,
        color: Some("#827718".to_owned()),
        avatar_url: None,
    };
    assert_eq!(task.creator, Some(expected));
}

#[tokio::test]
async fn a_creator_that_does_not_read_leaves_the_task_whole_without_one() {
    let task = read_task(json!({"creator": {"id": 183, "username": null}})).await;

    assert_eq!(
        (task.name.as_str(), task.creator),
        ("Write the release notes", None)
    );
}
