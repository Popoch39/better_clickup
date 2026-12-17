//! The operation behind the Task index: one page of the Tasks of a Workspace, driven through the
//! public client against a simulated ClickUp.

mod common;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use clickup::{Error, List, Status, StatusKind, TaskFolder, WorkspaceTask, WorkspaceTasksPage};
use serde_json::json;
use wiremock::matchers::{header, method, path, query_param, query_param_is_missing};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

/// Answers only the documented request: page `page` of the Tasks of Workspace 333, ordered by
/// update time with the most recently updated first. Closed Tasks and Subtasks are left out by
/// what ClickUp does unless asked, and the endpoint takes no `archived` parameter.
async fn respond_to_tasks_request(server: &MockServer, page: u32, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/v2/team/333/task"))
        .and(query_param("page", page.to_string()))
        .and(query_param("order_by", "updated"))
        .and(query_param("reverse", "false"))
        .and(query_param_is_missing("subtasks"))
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
async fn returns_what_finding_a_task_and_going_to_it_need_and_nothing_else() {
    let server = MockServer::start().await;
    // A Task as the reference shows one, cut to a few of the fields the index does not need.
    let page = json!({"tasks": [{
        "id": "9hx",
        "custom_id": "NW-142",
        "custom_item_id": 0,
        "name": "Fix login bug",
        "text_content": "Users are unable to log in when SSO is enabled.",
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
        "assignees": [],
        "tags": [],
        "parent": null,
        "top_level_parent": null,
        "priority": {"color": "#f50000", "id": "1", "orderindex": "1", "priority": "urgent"},
        "due_date": "1508369194377",
        "team_id": "333",
        "list": {"id": "15505202", "name": "Sprint Backlog", "access": true},
        "project": {"id": "6992470", "name": "Mobile Squad", "hidden": false, "access": true},
        "folder": {"id": "6992470", "name": "Mobile Squad", "hidden": false, "access": true},
        "space": {"id": "7002367"}
    }]});
    respond_to_tasks_request(&server, 0, ok(page)).await;

    let page = client_for(&server).workspace_tasks("333", 0).await;

    let expected = WorkspaceTasksPage {
        tasks: vec![WorkspaceTask {
            id: "9hx".to_owned(),
            custom_id: Some("NW-142".to_owned()),
            name: "Fix login bug".to_owned(),
            status: Status {
                name: "in progress".to_owned(),
                color: Some("#d3d3d3".to_owned()),
                kind: StatusKind::Custom,
            },
            list: List {
                id: "15505202".to_owned(),
                name: "Sprint Backlog".to_owned(),
                color: None,
            },
            folder: Some(TaskFolder {
                id: "6992470".to_owned(),
                name: "Mobile Squad".to_owned(),
            }),
            space_id: "7002367".to_owned(),
            updated_at: Some(at_millis(1_567_780_450_202)),
        }],
        archived_task_ids: Vec::new(),
        is_last: true,
    };
    assert_eq!(page.ok(), Some(expected));
}

/// A Task as ClickUp sends it, cut to what the index reads: in the List 900 "Sprint 14" of the
/// Folder 457 "Desktop app", in the Space 790.
fn wire_task(id: &str) -> serde_json::Value {
    json!({
        "id": id,
        "custom_id": null,
        "name": format!("Task {id}"),
        "status": {"status": "to do", "color": "#87909e", "type": "open", "orderindex": 0},
        "date_updated": "1765411200000",
        "archived": false,
        "parent": null,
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
fn task(id: &str) -> WorkspaceTask {
    WorkspaceTask {
        id: id.to_owned(),
        custom_id: None,
        name: format!("Task {id}"),
        status: Status {
            name: "to do".to_owned(),
            color: Some("#87909e".to_owned()),
            kind: StatusKind::Open,
        },
        list: List {
            id: "900".to_owned(),
            name: "Sprint 14".to_owned(),
            color: None,
        },
        folder: Some(TaskFolder {
            id: "457".to_owned(),
            name: "Desktop app".to_owned(),
        }),
        space_id: "790".to_owned(),
        updated_at: Some(at_millis(1_765_411_200_000)),
    }
}

fn task_ids(page: &WorkspaceTasksPage) -> Vec<&str> {
    page.tasks.iter().map(|task| task.id.as_str()).collect()
}

/// The page 0 of the Tasks of Workspace 333, answered with `tasks`.
async fn first_page(tasks: serde_json::Value) -> WorkspaceTasksPage {
    let server = MockServer::start().await;
    respond_to_tasks_request(&server, 0, ok(json!({"tasks": tasks}))).await;
    client_for(&server)
        .workspace_tasks("333", 0)
        .await
        .expect("the page loads")
}

#[tokio::test]
async fn a_task_of_a_folderless_list_sits_in_no_folder() {
    // ClickUp gives a folderless List a hidden Folder, which is not one to show.
    let hidden = json!({"id": "458", "name": "hidden", "hidden": true, "access": true});

    let page = first_page(json!([with(wire_task("a"), "folder", hidden)])).await;

    let expected = WorkspaceTask {
        folder: None,
        ..task("a")
    };
    assert_eq!(page.tasks, [expected]);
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
async fn leaves_out_the_subtasks() {
    let tasks = json!([wire_task("a"), with(wire_task("b"), "parent", json!("a"))]);

    let page = first_page(tasks).await;

    assert_eq!(task_ids(&page), ["a"]);
}

#[tokio::test]
async fn reads_a_task_that_says_no_more_than_what_it_is_and_where_it_sits() {
    let bare = json!({
        "id": 9001,
        "name": "Bare",
        "status": {"status": "to do"},
        "list": {"id": 900, "name": "Sprint 14"},
        "space": {"id": 790},
    });

    let page = first_page(json!([bare])).await;

    let expected = WorkspaceTask {
        id: "9001".to_owned(),
        custom_id: None,
        name: "Bare".to_owned(),
        status: Status {
            name: "to do".to_owned(),
            color: None,
            kind: StatusKind::Custom,
        },
        list: List {
            id: "900".to_owned(),
            name: "Sprint 14".to_owned(),
            color: None,
        },
        folder: None,
        space_id: "790".to_owned(),
        updated_at: None,
    };
    assert_eq!(page.tasks, [expected]);
}

#[tokio::test]
async fn does_not_read_the_fields_it_does_not_need_whatever_their_shape() {
    // The reference types the priority as an integer here, and shows an object in its example.
    let tasks = json!([
        with(wire_task("a"), "priority", json!(1)),
        with(wire_task("b"), "priority", json!({"priority": "urgent"})),
        with(wire_task("c"), "assignees", json!("nobody")),
    ]);

    let page = first_page(tasks).await;

    assert_eq!(page.tasks, [task("a"), task("b"), task("c")]);
}

/// A page of `count` Tasks.
fn tasks(count: usize) -> Vec<serde_json::Value> {
    (0..count)
        .map(|number| wire_task(&number.to_string()))
        .collect()
}

/// The page 0 of the Tasks of Workspace 333, answered with `body`.
async fn first_page_of(body: serde_json::Value) -> WorkspaceTasksPage {
    let server = MockServer::start().await;
    respond_to_tasks_request(&server, 0, ok(body)).await;
    client_for(&server)
        .workspace_tasks("333", 0)
        .await
        .expect("the page loads")
}

#[tokio::test]
async fn asks_for_the_page_it_is_given() {
    let server = MockServer::start().await;
    respond_to_tasks_request(&server, 7, ok(json!({"tasks": [wire_task("a")]}))).await;

    let page = client_for(&server)
        .workspace_tasks("333", 7)
        .await
        .expect("the page loads");

    assert_eq!(task_ids(&page), ["a"]);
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
async fn an_empty_page_is_the_last_one_whatever_it_says() {
    let silent = first_page_of(json!({"tasks": []})).await;
    let denying = first_page_of(json!({"tasks": [], "last_page": false})).await;
    let without_tasks = first_page_of(json!({})).await;

    assert_eq!(silent.tasks, []);
    assert!(silent.is_last);
    assert!(denying.is_last);
    assert!(without_tasks.is_last);
}

#[tokio::test]
async fn a_full_page_that_says_it_is_the_last_one_is() {
    let page = first_page_of(json!({"tasks": tasks(100), "last_page": true})).await;

    assert!(page.is_last);
}

#[tokio::test]
async fn a_full_page_is_not_the_last_one_for_the_tasks_it_leaves_out() {
    let mut tasks = tasks(100);
    tasks[40] = with(wire_task("archived"), "archived", json!(true));
    tasks[41] = with(wire_task("subtask"), "parent", json!("0"));

    let page = first_page_of(json!({"tasks": tasks})).await;

    assert_eq!(page.tasks.len(), 98);
    assert!(!page.is_last);
}

/// The outcome of asking for the page 0 of the Tasks of Workspace 333, answered with
/// `response`.
async fn first_page_answered(response: ResponseTemplate) -> Result<WorkspaceTasksPage, Error> {
    let server = MockServer::start().await;
    respond_to_tasks_request(&server, 0, response).await;
    client_for(&server).workspace_tasks("333", 0).await
}

#[tokio::test]
async fn a_rate_limit_fails_with_the_time_it_resets_at() {
    let reset_at = UNIX_EPOCH + Duration::from_secs(1_765_387_200);
    let response = ResponseTemplate::new(429).insert_header("X-RateLimit-Reset", "1765387200");

    let page = first_page_answered(response).await;

    assert!(
        matches!(page, Err(Error::RateLimited { reset_at: Some(at) }) if at == reset_at),
        "{page:?}"
    );
}

#[tokio::test]
async fn a_rate_limit_that_does_not_say_when_it_resets_fails_without_a_time() {
    let page = first_page_answered(ResponseTemplate::new(429)).await;

    assert!(
        matches!(page, Err(Error::RateLimited { reset_at: None })),
        "{page:?}"
    );
}

#[tokio::test]
async fn a_credential_clickup_refuses_fails_as_unauthorized() {
    let response = ResponseTemplate::new(401)
        .set_body_json(json!({"err": "Token invalid", "ECODE": "OAUTH_025"}));

    let page = first_page_answered(response).await;

    assert!(matches!(page, Err(Error::Unauthorized)), "{page:?}");
}

#[tokio::test]
async fn another_failing_status_fails_with_what_clickup_says() {
    let response = ResponseTemplate::new(403)
        .set_body_json(json!({"err": "Team not authorized", "ECODE": "OAUTH_023"}));

    let page = first_page_answered(response).await;

    assert!(
        matches!(
            &page,
            Err(Error::Api { status: 403, message: Some(message), code: Some(code) })
                if message == "Team not authorized" && code == "OAUTH_023"
        ),
        "{page:?}"
    );
}

#[tokio::test]
async fn a_task_that_does_not_say_where_it_sits_fails_the_page() {
    let task = json!({"id": "a", "name": "Task a", "status": {"status": "to do"}});

    let page = first_page_answered(ok(json!({"tasks": [task]}))).await;

    assert!(matches!(page, Err(Error::Decode(_))), "{page:?}");
}

/// Answers only the documented request for the Tasks of Workspace 333 updated after the instant
/// 1765411200000 ms, closed ones included: page `page`, ordered as the walk orders them.
async fn respond_to_updated_tasks_request(
    server: &MockServer,
    page: u32,
    response: ResponseTemplate,
) {
    Mock::given(method("GET"))
        .and(path("/v2/team/333/task"))
        .and(query_param("page", page.to_string()))
        .and(query_param("order_by", "updated"))
        .and(query_param("reverse", "false"))
        .and(query_param("date_updated_gt", "1765411200000"))
        .and(query_param("include_closed", "true"))
        .and(query_param_is_missing("subtasks"))
        .and(query_param_is_missing("archived"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(response)
        .mount(server)
        .await;
}

/// The page `page` of the Tasks of Workspace 333 updated after 1765411200000 ms, answered with
/// `response`.
async fn updated_tasks_answered(
    page: u32,
    response: ResponseTemplate,
) -> Result<WorkspaceTasksPage, Error> {
    let server = MockServer::start().await;
    respond_to_updated_tasks_request(&server, page, response).await;
    client_for(&server)
        .workspace_tasks_updated_since("333", at_millis(1_765_411_200_000), page)
        .await
}

#[tokio::test]
async fn asks_for_the_tasks_updated_since_an_instant_closed_ones_included() {
    let closed = with(
        wire_task("b"),
        "status",
        json!({"status": "complete", "color": "#008844", "type": "closed", "orderindex": 3}),
    );

    let page = updated_tasks_answered(0, ok(json!({"tasks": [wire_task("a"), closed]}))).await;

    let expected_closed = WorkspaceTask {
        status: Status {
            name: "complete".to_owned(),
            color: Some("#008844".to_owned()),
            kind: StatusKind::Closed,
        },
        ..task("b")
    };
    let expected = WorkspaceTasksPage {
        tasks: vec![task("a"), expected_closed],
        archived_task_ids: Vec::new(),
        is_last: true,
    };
    assert_eq!(page.ok(), Some(expected));
}

#[tokio::test]
async fn tells_the_tasks_archived_since_an_instant_for_them_to_leave_the_index() {
    let archived_subtask = with(
        with(wire_task("c"), "archived", json!(true)),
        "parent",
        json!("a"),
    );
    let tasks = json!([
        wire_task("a"),
        with(wire_task("b"), "archived", json!(true)),
        archived_subtask,
    ]);

    let page = updated_tasks_answered(0, ok(json!({"tasks": tasks}))).await;

    let page = page.expect("the page loads");
    assert_eq!(task_ids(&page), ["a"]);
    assert_eq!(page.archived_task_ids, ["b"]);
}

#[tokio::test]
async fn asks_for_the_page_of_the_updated_tasks_it_is_given() {
    let page = updated_tasks_answered(2, ok(json!({"tasks": tasks(100)}))).await;

    let page = page.expect("the page loads");
    assert_eq!(page.tasks.len(), 100);
    assert!(!page.is_last);
}

#[tokio::test]
async fn a_rate_limit_on_the_updated_tasks_fails_with_the_time_it_resets_at() {
    let reset_at = UNIX_EPOCH + Duration::from_secs(1_765_387_200);
    let response = ResponseTemplate::new(429).insert_header("X-RateLimit-Reset", "1765387200");

    let page = updated_tasks_answered(0, response).await;

    assert!(
        matches!(page, Err(Error::RateLimited { reset_at: Some(at) }) if at == reset_at),
        "{page:?}"
    );
}
