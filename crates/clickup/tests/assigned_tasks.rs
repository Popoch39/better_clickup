//! The operation behind Home: one page of the Tasks of a Workspace assigned to a user, driven
//! through the public client against a simulated ClickUp.

mod common;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use clickup::{
    AssignedTask, AssignedTasksPage, Error, List, Priority, Status, StatusKind, TaskFolder, User,
};
use serde_json::json;
use wiremock::matchers::{header, method, path, query_param, query_param_is_missing};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

/// Answers only the documented request: page `page` of the Tasks of Workspace 333 assigned to
/// the user 183, Subtasks included. Closed Tasks are left out by what ClickUp does unless asked,
/// and the endpoint takes no `archived` parameter.
async fn respond_to_assigned_tasks_request(
    server: &MockServer,
    page: u32,
    response: ResponseTemplate,
) {
    Mock::given(method("GET"))
        .and(path("/v2/team/333/task"))
        .and(query_param("page", page.to_string()))
        .and(query_param("assignees[]", "183"))
        .and(query_param("subtasks", "true"))
        .and(query_param_is_missing("include_closed"))
        .and(query_param_is_missing("archived"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(response)
        .mount(server)
        .await;
}

fn ok(body: serde_json::Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

/// The instant `millis` milliseconds after the Unix epoch.
fn at_millis(millis: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_millis(millis)
}

#[tokio::test]
async fn returns_what_home_sorts_and_draws_a_task_by() {
    let server = MockServer::start().await;
    // A Task as the reference shows one, cut to a few of the fields Home does not need.
    let page = json!({"tasks": [{
        "id": "9hx",
        "custom_id": "NW-151",
        "custom_item_id": 0,
        "name": "Fix avatar flicker on hover",
        "text_content": "The avatar flickers.",
        "status": {
            "id": "p7001234_FxGmgrnk",
            "status": "in progress",
            "color": "#d3d3d3",
            "orderindex": 1,
            "type": "custom"
        },
        "orderindex": "1.00000000000000000000000000000000",
        "date_created": "1567780450202",
        "date_updated": "1567780450202",
        "archived": false,
        "creator": {"id": 183, "username": "Alex Johnson"},
        "assignees": [{
            "id": 183,
            "username": "Sam Okafor",
            "color": "#7b68ee",
            "initials": "SO",
            "email": "sam@example.com",
            "profilePicture": null
        }],
        "tags": [],
        "parent": "8hw",
        "top_level_parent": "8hw",
        "priority": {"color": "#f50000", "id": "1", "orderindex": "1", "priority": "urgent"},
        "due_date": "1508369194377",
        "due_date_time": true,
        "team_id": "333",
        "list": {"id": "15505202", "name": "Sprint Backlog", "access": true},
        "project": {"id": "6992470", "name": "Mobile Squad", "hidden": false, "access": true},
        "folder": {"id": "6992470", "name": "Mobile Squad", "hidden": false, "access": true},
        "space": {"id": "7002367"}
    }]});
    respond_to_assigned_tasks_request(&server, 0, ok(page)).await;

    let page = client_for(&server).assigned_tasks("333", "183", 0).await;

    let expected = AssignedTasksPage {
        tasks: vec![AssignedTask {
            id: "9hx".to_owned(),
            custom_id: Some("NW-151".to_owned()),
            name: "Fix avatar flicker on hover".to_owned(),
            status: Status {
                name: "in progress".to_owned(),
                color: Some("#d3d3d3".to_owned()),
                kind: StatusKind::Custom,
            },
            priority: Some(Priority::Urgent),
            due_date: Some(at_millis(1_508_369_194_377)),
            due_date_has_time: true,
            list: List {
                id: "15505202".to_owned(),
                name: "Sprint Backlog".to_owned(),
                color: None,
            },
            folder: Some(TaskFolder {
                id: "6992470".to_owned(),
                name: "Mobile Squad".to_owned(),
            }),
            space_id: Some("7002367".to_owned()),
            parent_id: Some("8hw".to_owned()),
            top_level_parent_id: Some("8hw".to_owned()),
            parent_name: None,
            assignees: vec![User {
                id: "183".to_owned(),
                username: "Sam Okafor".to_owned(),
                initials: Some("SO".to_owned()),
                color: Some("#7b68ee".to_owned()),
                avatar_url: None,
            }],
            updated_at: Some(at_millis(1_567_780_450_202)),
        }],
        is_last: true,
    };
    assert_eq!(page.ok(), Some(expected));
}

/// A Task as ClickUp sends it, cut to what Home reads: at an open Status, with no priority, no
/// Due date and no assignee, in the List 900 "Sprint 14" of the Folder 457 "Desktop app", in the
/// Space 790.
fn wire_task(id: &str) -> serde_json::Value {
    json!({
        "id": id,
        "custom_id": null,
        "name": format!("Task {id}"),
        "status": {"status": "to do", "color": "#87909e", "type": "open", "orderindex": 0},
        "priority": null,
        "due_date": null,
        "date_updated": "1765411200000",
        "archived": false,
        "parent": null,
        "assignees": [],
        "list": {"id": "900", "name": "Sprint 14", "access": true},
        "folder": {"id": "457", "name": "Desktop app", "hidden": false, "access": true},
        "space": {"id": "790"},
    })
}

/// `task` with the field `field` replaced.
fn with(mut task: serde_json::Value, field: &str, value: serde_json::Value) -> serde_json::Value {
    task[field] = value;
    task
}

/// What [`wire_task`] maps to.
fn task(id: &str) -> AssignedTask {
    AssignedTask {
        id: id.to_owned(),
        custom_id: None,
        name: format!("Task {id}"),
        status: Status {
            name: "to do".to_owned(),
            color: Some("#87909e".to_owned()),
            kind: StatusKind::Open,
        },
        priority: None,
        due_date: None,
        due_date_has_time: false,
        list: List {
            id: "900".to_owned(),
            name: "Sprint 14".to_owned(),
            color: None,
        },
        folder: Some(TaskFolder {
            id: "457".to_owned(),
            name: "Desktop app".to_owned(),
        }),
        space_id: Some("790".to_owned()),
        parent_id: None,
        top_level_parent_id: None,
        parent_name: None,
        assignees: Vec::new(),
        updated_at: Some(at_millis(1_765_411_200_000)),
    }
}

fn task_ids(page: &AssignedTasksPage) -> Vec<&str> {
    page.tasks.iter().map(|task| task.id.as_str()).collect()
}

/// The outcome of asking for the page `page` of the Tasks of Workspace 333 assigned to the user
/// 183, answered with `response`.
async fn page_answered(page: u32, response: ResponseTemplate) -> Result<AssignedTasksPage, Error> {
    let server = MockServer::start().await;
    respond_to_assigned_tasks_request(&server, page, response).await;
    client_for(&server).assigned_tasks("333", "183", page).await
}

/// The page 0 of the Tasks of Workspace 333 assigned to the user 183, answered with `body`.
async fn first_page_of(body: serde_json::Value) -> AssignedTasksPage {
    page_answered(0, ok(body)).await.expect("the page loads")
}

/// The page 0, answered with `tasks`.
async fn first_page(tasks: serde_json::Value) -> AssignedTasksPage {
    first_page_of(json!({"tasks": tasks})).await
}

#[tokio::test]
async fn asks_for_the_page_it_is_given() {
    let page = page_answered(7, ok(json!({"tasks": [wire_task("a")]}))).await;

    let page = page.expect("the page loads");
    assert_eq!(task_ids(&page), ["a"]);
}

#[tokio::test]
async fn leaves_out_the_archived_tasks() {
    let tasks = json!([
        wire_task("a"),
        with(wire_task("b"), "archived", json!(true)),
        wire_task("c"),
    ]);

    let page = first_page(tasks).await;

    assert_eq!(task_ids(&page), ["a", "c"]);
}

#[tokio::test]
async fn keeps_the_subtasks_with_their_parent() {
    let tasks = json!([wire_task("a"), with(wire_task("b"), "parent", json!("a"))]);

    let page = first_page(tasks).await;

    let subtask = AssignedTask {
        parent_id: Some("a".to_owned()),
        ..task("b")
    };
    assert_eq!(page.tasks, [task("a"), subtask]);
}

#[tokio::test]
async fn keeps_the_top_level_parent_of_a_subtask_of_a_subtask() {
    let nested = with(
        with(wire_task("c"), "parent", json!("b")),
        "top_level_parent",
        json!("a"),
    );

    let page = first_page(json!([nested])).await;

    let expected = AssignedTask {
        parent_id: Some("b".to_owned()),
        top_level_parent_id: Some("a".to_owned()),
        ..task("c")
    };
    assert_eq!(page.tasks, [expected]);
}

#[tokio::test]
async fn reads_the_status_kind_and_colour_of_a_done_task() {
    let done = json!({"status": "shipped", "color": "#008844", "type": "done", "orderindex": 3});

    let page = first_page(json!([with(wire_task("a"), "status", done)])).await;

    let expected = AssignedTask {
        status: Status {
            name: "shipped".to_owned(),
            color: Some("#008844".to_owned()),
            kind: StatusKind::Done,
        },
        ..task("a")
    };
    assert_eq!(page.tasks, [expected]);
}

#[tokio::test]
async fn reads_a_due_date_without_a_time_of_day() {
    let page = first_page(json!([
        with(wire_task("a"), "due_date", json!("1765411200000")),
        with(
            with(wire_task("b"), "due_date", json!(1_765_411_200_000_u64)),
            "due_date_time",
            json!(false),
        ),
    ]))
    .await;

    let due = Some(at_millis(1_765_411_200_000));
    let without_time = |id| AssignedTask {
        due_date: due,
        ..task(id)
    };
    assert_eq!(page.tasks, [without_time("a"), without_time("b")]);
}

#[tokio::test]
async fn reads_the_priority_as_a_level_or_as_a_named_object() {
    // The reference types the priority as an integer here, and shows an object in its example.
    let page = first_page(json!([
        with(wire_task("a"), "priority", json!(2)),
        with(
            wire_task("b"),
            "priority",
            json!({"priority": "low", "color": "#d8d8d8"})
        ),
    ]))
    .await;

    let priorities: Vec<_> = page.tasks.iter().map(|task| task.priority).collect();
    assert_eq!(priorities, [Some(Priority::High), Some(Priority::Low)]);
}

#[tokio::test]
async fn a_task_of_a_folderless_list_sits_in_no_folder() {
    // ClickUp gives a folderless List a hidden Folder, which is not one to show.
    let hidden = json!({"id": "458", "name": "hidden", "hidden": true, "access": true});

    let page = first_page(json!([with(wire_task("a"), "folder", hidden)])).await;

    let expected = AssignedTask {
        folder: None,
        ..task("a")
    };
    assert_eq!(page.tasks, [expected]);
}

#[tokio::test]
async fn reads_a_task_that_says_no_more_than_what_it_is_and_where_it_sits() {
    let bare = json!({
        "id": 9001,
        "name": "Bare",
        "status": {"status": "to do"},
        "list": {"id": 900, "name": "Sprint 14"},
    });

    let page = first_page(json!([bare])).await;

    let expected = AssignedTask {
        id: "9001".to_owned(),
        custom_id: None,
        name: "Bare".to_owned(),
        status: Status {
            name: "to do".to_owned(),
            color: None,
            kind: StatusKind::Custom,
        },
        priority: None,
        due_date: None,
        due_date_has_time: false,
        list: List {
            id: "900".to_owned(),
            name: "Sprint 14".to_owned(),
            color: None,
        },
        folder: None,
        space_id: None,
        parent_id: None,
        top_level_parent_id: None,
        parent_name: None,
        assignees: Vec::new(),
        updated_at: None,
    };
    assert_eq!(page.tasks, [expected]);
}

#[tokio::test]
async fn reads_null_fields_as_missing_ones() {
    let fields = [
        "custom_id",
        "priority",
        "due_date",
        "due_date_time",
        "date_updated",
        "folder",
        "space",
        "parent",
        "assignees",
        "archived",
    ];
    let nulls = fields
        .into_iter()
        .fold(wire_task("a"), |task, field| with(task, field, json!(null)));

    let page = first_page(json!([nulls])).await;

    let expected = AssignedTask {
        folder: None,
        space_id: None,
        updated_at: None,
        ..task("a")
    };
    assert_eq!(page.tasks, [expected]);
}

#[tokio::test]
async fn leaves_out_what_it_cannot_read_of_the_fields_home_can_do_without() {
    let odd_assignees = json!([{"id": 183, "username": "Sam Okafor"}, {"nobody": true}, 7]);
    let tasks = json!([
        with(wire_task("a"), "priority", json!("soon")),
        with(wire_task("b"), "priority", json!(9)),
        with(wire_task("c"), "assignees", json!("nobody")),
        with(wire_task("d"), "assignees", odd_assignees),
        with(wire_task("e"), "due_date_time", json!("yes")),
        with(wire_task("f"), "unknown_field", json!({"any": ["shape"]})),
    ]);

    let page = first_page(tasks).await;

    let sam = User {
        id: "183".to_owned(),
        username: "Sam Okafor".to_owned(),
        initials: None,
        color: None,
        avatar_url: None,
    };
    let assigned_to_sam = AssignedTask {
        assignees: vec![sam],
        ..task("d")
    };
    assert_eq!(
        page.tasks,
        [
            task("a"),
            task("b"),
            task("c"),
            assigned_to_sam,
            task("e"),
            task("f")
        ]
    );
}

#[tokio::test]
async fn a_task_that_does_not_say_where_it_sits_fails_the_page() {
    let task = json!({"id": "a", "name": "Task a", "status": {"status": "to do"}});

    let page = page_answered(0, ok(json!({"tasks": [task]}))).await;

    assert!(matches!(page, Err(Error::Decode(_))), "{page:?}");
}

/// A page of `count` Tasks.
fn tasks(count: usize) -> Vec<serde_json::Value> {
    (0..count)
        .map(|number| wire_task(&number.to_string()))
        .collect()
}

#[tokio::test]
async fn a_full_page_is_not_the_last_one() {
    let page = first_page_of(json!({"tasks": tasks(100)})).await;

    assert_eq!(page.tasks.len(), 100);
    assert!(!page.is_last);
}

#[tokio::test]
async fn a_short_page_is_the_last_one_whatever_it_says() {
    let silent = first_page_of(json!({"tasks": tasks(99)})).await;
    let denying = first_page_of(json!({"tasks": tasks(99), "last_page": false})).await;

    assert!(silent.is_last);
    assert!(denying.is_last);
}

#[tokio::test]
async fn an_empty_page_is_the_last_one() {
    let empty = first_page_of(json!({"tasks": []})).await;
    let without_tasks = first_page_of(json!({})).await;

    assert_eq!(empty.tasks, []);
    assert!(empty.is_last);
    assert!(without_tasks.is_last);
}

#[tokio::test]
async fn a_full_page_that_says_it_is_the_last_one_is() {
    let page = first_page_of(json!({"tasks": tasks(100), "last_page": true})).await;

    assert!(page.is_last);
}

#[tokio::test]
async fn a_full_page_is_not_the_last_one_for_the_archived_tasks_it_leaves_out() {
    let mut tasks = tasks(100);
    tasks[40] = with(wire_task("archived"), "archived", json!(true));

    let page = first_page_of(json!({"tasks": tasks})).await;

    assert_eq!(page.tasks.len(), 99);
    assert!(!page.is_last);
}

#[tokio::test]
async fn a_rate_limit_fails_with_the_time_it_resets_at() {
    let reset_at = UNIX_EPOCH + Duration::from_secs(1_765_387_200);
    let response = ResponseTemplate::new(429).insert_header("X-RateLimit-Reset", "1765387200");

    let page = page_answered(0, response).await;

    assert!(
        matches!(page, Err(Error::RateLimited { reset_at: Some(at) }) if at == reset_at),
        "{page:?}"
    );
}

#[tokio::test]
async fn a_credential_clickup_refuses_fails_as_unauthorized() {
    let response = ResponseTemplate::new(401)
        .set_body_json(json!({"err": "Token invalid", "ECODE": "OAUTH_025"}));

    let page = page_answered(0, response).await;

    assert!(matches!(page, Err(Error::Unauthorized)), "{page:?}");
}

#[tokio::test]
async fn another_failing_status_fails_with_what_clickup_says() {
    let response = ResponseTemplate::new(403)
        .set_body_json(json!({"err": "Team not authorized", "ECODE": "OAUTH_023"}));

    let page = page_answered(0, response).await;

    assert!(
        matches!(
            &page,
            Err(Error::Api { status: 403, message: Some(message), code: Some(code) })
                if message == "Team not authorized" && code == "OAUTH_023"
        ),
        "{page:?}"
    );
}
