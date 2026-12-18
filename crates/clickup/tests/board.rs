//! The board operation, driven through the public client against a simulated ClickUp.

mod common;

use std::time::{Duration, SystemTime};

use clickup::{
    BoardContent, Error, Priority, Status, StatusKind, SubtaskProgress, Tag, Task, User,
};
use serde_json::json;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

/// Answers only the documented request: List 900, for its Statuses.
async fn respond_to_list_request(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/v2/list/900"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(response)
        .mount(server)
        .await;
}

/// Answers only the documented request: page `page` of the Tasks of List 900, archived ones
/// left out, closed ones and Subtasks included, with their descriptions in Markdown.
async fn respond_to_tasks_request(server: &MockServer, page: u32, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/v2/list/900/task"))
        .and(query_param("archived", "false"))
        .and(query_param("include_closed", "true"))
        .and(query_param("subtasks", "true"))
        .and(query_param("include_markdown_description", "true"))
        .and(query_param("page", page.to_string()))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(response)
        .mount(server)
        .await;
}

fn ok(body: serde_json::Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

fn status(name: &str, color: &str, kind: StatusKind) -> Status {
    Status {
        name: name.to_owned(),
        color: Some(color.to_owned()),
        kind,
    }
}

/// A Task with nothing but its place: no custom id, priority, due date, assignee, tag or
/// Subtask.
fn task(id: &str, name: &str, status: &str, order_index: f64) -> Task {
    Task {
        id: id.to_owned(),
        custom_id: None,
        name: name.to_owned(),
        status: status.to_owned(),
        order_index,
        priority: None,
        start_date: None,
        due_date: None,
        assignees: Vec::new(),
        tags: Vec::new(),
        time_estimate: None,
        time_spent: None,
        points: None,
        space_id: None,
        custom_fields: Vec::new(),
        subtasks: SubtaskProgress::default(),
        subtask_list: Vec::new(),
        checklists: Vec::new(),
        description: None,
        markdown_description: None,
        updated_at: None,
        created_at: None,
        creator: None,
        closed_at: None,
        done_at: None,
    }
}

/// The instant `millis` milliseconds after the Unix epoch.
fn at_millis(millis: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_millis(millis)
}

/// A Task as ClickUp sends it, at the Status `status` of kind `kind`.
fn wire_task(
    id: &str,
    status: &str,
    kind: &str,
    orderindex: serde_json::Value,
) -> serde_json::Value {
    json!({
        "id": id,
        "name": format!("Task {id}"),
        "status": {"status": status, "color": "#87909e", "type": kind, "orderindex": 0},
        "orderindex": orderindex,
        "parent": null,
    })
}

/// A List with no Task: the Tasks request answers one empty last page.
async fn respond_with_no_task(server: &MockServer) {
    respond_to_tasks_request(server, 0, ok(json!({"tasks": [], "last_page": true}))).await;
}

#[tokio::test]
async fn returns_the_statuses_in_their_order_with_their_colour_and_kind() {
    let server = MockServer::start().await;
    let list = json!({"id": "900", "name": "Sprint 14", "statuses": [
        {"status": "done", "color": "#2f9e44", "orderindex": 2, "type": "done"},
        {"status": "to do", "color": "#868b94", "orderindex": 0, "type": "open"},
        {"status": "complete", "color": "#008844", "orderindex": 3, "type": "closed"},
        {"status": "in progress", "color": "#3b5bdb", "orderindex": 1, "type": "custom"},
    ]});
    respond_to_list_request(&server, ok(list)).await;
    respond_with_no_task(&server).await;

    let board = client_for(&server).board_content("900").await;

    let expected = BoardContent {
        statuses: vec![
            status("to do", "#868b94", StatusKind::Open),
            status("in progress", "#3b5bdb", StatusKind::Custom),
            status("done", "#2f9e44", StatusKind::Done),
            status("complete", "#008844", StatusKind::Closed),
        ],
        tasks: Vec::new(),
    };
    assert_eq!(board.ok(), Some(expected));
}

/// A List with the three Statuses most Tasks of these tests are at.
fn list_with_statuses() -> serde_json::Value {
    json!({"id": "900", "statuses": [
        {"status": "to do", "color": "#868b94", "orderindex": 0, "type": "open"},
        {"status": "in progress", "color": "#3b5bdb", "orderindex": 1, "type": "custom"},
        {"status": "done", "color": "#2f9e44", "orderindex": 2, "type": "closed"},
    ]})
}

fn task_names(board: &BoardContent) -> Vec<&str> {
    board.tasks.iter().map(|task| task.name.as_str()).collect()
}

#[tokio::test]
async fn follows_the_pages_of_tasks_until_the_last_one() {
    let server = MockServer::start().await;
    respond_to_list_request(&server, ok(list_with_statuses())).await;
    let first = json!({"tasks": [wire_task("a", "to do", "open", json!(1))], "last_page": false});
    let second = json!({"tasks": [wire_task("b", "to do", "open", json!(2))], "last_page": false});
    let last = json!({"tasks": [wire_task("c", "done", "closed", json!(3))], "last_page": true});
    respond_to_tasks_request(&server, 0, ok(first)).await;
    respond_to_tasks_request(&server, 1, ok(second)).await;
    respond_to_tasks_request(&server, 2, ok(last)).await;

    let board = client_for(&server)
        .board_content("900")
        .await
        .expect("the board loads");

    let requests = server
        .received_requests()
        .await
        .expect("requests are recorded");
    let task_requests = requests
        .iter()
        .filter(|request| request.url.path() == "/v2/list/900/task");
    assert_eq!(task_requests.count(), 3);
    let expected = vec![
        task("a", "Task a", "to do", 1.),
        task("b", "Task b", "to do", 2.),
        task("c", "Task c", "done", 3.),
    ];
    assert_eq!(board.tasks, expected);
}

#[tokio::test]
async fn stops_at_a_short_page_that_does_not_say_whether_it_is_the_last() {
    let server = MockServer::start().await;
    respond_to_list_request(&server, ok(list_with_statuses())).await;
    let page = json!({"tasks": [wire_task("a", "to do", "open", json!(1))]});
    respond_to_tasks_request(&server, 0, ok(page)).await;

    let board = client_for(&server)
        .board_content("900")
        .await
        .expect("the board loads");

    assert_eq!(task_names(&board), ["Task a"]);
}

#[tokio::test]
async fn orders_the_tasks_by_their_order_index_given_as_a_string_or_a_number() {
    let server = MockServer::start().await;
    respond_to_list_request(&server, ok(list_with_statuses())).await;
    let page = json!({"tasks": [
        wire_task("a", "to do", "open", json!("30.00000")),
        wire_task("b", "in progress", "custom", json!(4.5)),
        wire_task("c", "to do", "open", json!("12.50000")),
        wire_task("d", "done", "closed", json!(20)),
    ], "last_page": true});
    respond_to_tasks_request(&server, 0, ok(page)).await;

    let board = client_for(&server)
        .board_content("900")
        .await
        .expect("the board loads");

    assert_eq!(task_names(&board), ["Task b", "Task c", "Task d", "Task a"]);
    assert_eq!(board.tasks[1], task("c", "Task c", "to do", 12.5));
}

#[tokio::test]
async fn leaves_the_subtasks_out_of_the_tasks() {
    let server = MockServer::start().await;
    respond_to_list_request(&server, ok(list_with_statuses())).await;
    let mut subtask = wire_task("b", "done", "closed", json!(2));
    subtask["parent"] = json!("a");
    let page =
        json!({"tasks": [wire_task("a", "to do", "open", json!(1)), subtask], "last_page": true});
    respond_to_tasks_request(&server, 0, ok(page)).await;

    let board = client_for(&server)
        .board_content("900")
        .await
        .expect("the board loads");

    assert_eq!(task_names(&board), ["Task a"]);
}

#[tokio::test]
async fn adds_a_status_at_the_end_for_a_task_at_a_status_the_list_does_not_have() {
    let server = MockServer::start().await;
    respond_to_list_request(&server, ok(list_with_statuses())).await;
    let mut stray = wire_task("b", "blocked", "custom", json!(2));
    stray["status"]["color"] = json!("#e5383b");
    let page =
        json!({"tasks": [wire_task("a", "to do", "open", json!(1)), stray], "last_page": true});
    respond_to_tasks_request(&server, 0, ok(page)).await;

    let board = client_for(&server)
        .board_content("900")
        .await
        .expect("the board loads");

    let names: Vec<&str> = board
        .statuses
        .iter()
        .map(|status| status.name.as_str())
        .collect();
    assert_eq!(names, ["to do", "in progress", "done", "blocked"]);
    assert_eq!(
        board.statuses[3],
        status("blocked", "#e5383b", StatusKind::Custom)
    );
    assert_eq!(board.tasks[1].status, "blocked");
}

#[tokio::test]
async fn reads_an_unknown_kind_of_status_as_custom_and_counts_done_and_closed_as_done() {
    let server = MockServer::start().await;
    let list = json!({"id": "900", "statuses": [
        {"status": "to do", "color": "#868b94", "orderindex": 0, "type": "open"},
        {"status": "waiting", "color": "#7c3aed", "orderindex": 1, "type": "unstarted"},
        {"status": "shipped", "color": "#2f9e44", "orderindex": 2, "type": "done"},
        {"status": "closed", "color": "#008844", "orderindex": 3, "type": "closed"},
    ]});
    respond_to_list_request(&server, ok(list)).await;
    respond_with_no_task(&server).await;

    let board = client_for(&server)
        .board_content("900")
        .await
        .expect("the board loads");

    let kinds: Vec<StatusKind> = board.statuses.iter().map(|status| status.kind).collect();
    assert_eq!(
        kinds,
        [
            StatusKind::Open,
            StatusKind::Custom,
            StatusKind::Done,
            StatusKind::Closed
        ]
    );
    let done: Vec<bool> = board
        .statuses
        .iter()
        .map(|status| status.is_done())
        .collect();
    assert_eq!(done, [false, false, true, true]);
}

#[tokio::test]
async fn returns_the_custom_id_priority_dates_assignees_tags_and_last_change_of_each_task() {
    let server = MockServer::start().await;
    respond_to_list_request(&server, ok(list_with_statuses())).await;
    let mut detailed = wire_task("a", "to do", "open", json!(1));
    detailed["custom_id"] = json!("NW-142");
    detailed["priority"] =
        json!({"id": "2", "priority": "high", "color": "#ffcc00", "orderindex": "2"});
    detailed["start_date"] = json!("1765152000000");
    detailed["due_date"] = json!("1765411200000");
    detailed["date_updated"] = json!("1765300000000");
    detailed["date_created"] = json!("1765100000000");
    detailed["date_done"] = json!("1765350000000");
    detailed["assignees"] = json!([
        {"id": 183, "username": "Maya Chen", "color": "#7b68ee", "initials": "MC",
         "email": "maya@example.com", "profilePicture": "https://example.com/maya.png"},
        {"id": "184", "username": "Theo Martin", "color": null, "initials": "TM",
         "profilePicture": null},
    ]);
    detailed["tags"] = json!([
        {"name": "ux", "tag_fg": "#ffffff", "tag_bg": "#7c3aed", "creator": 183},
        {"name": "api", "tag_fg": "#ffffff", "tag_bg": "#3b5bdb"},
    ]);
    let page = json!({"tasks": [detailed], "last_page": true});
    respond_to_tasks_request(&server, 0, ok(page)).await;

    let board = client_for(&server)
        .board_content("900")
        .await
        .expect("the board loads");

    let expected = Task {
        custom_id: Some("NW-142".to_owned()),
        priority: Some(Priority::High),
        start_date: Some(at_millis(1_765_152_000_000)),
        due_date: Some(at_millis(1_765_411_200_000)),
        assignees: vec![
            User {
                id: "183".to_owned(),
                username: "Maya Chen".to_owned(),
                initials: Some("MC".to_owned()),
                color: Some("#7b68ee".to_owned()),
                avatar_url: Some("https://example.com/maya.png".to_owned()),
            },
            User {
                id: "184".to_owned(),
                username: "Theo Martin".to_owned(),
                initials: Some("TM".to_owned()),
                color: None,
                avatar_url: None,
            },
        ],
        tags: vec![
            Tag {
                name: "ux".to_owned(),
                foreground: Some("#ffffff".to_owned()),
                background: Some("#7c3aed".to_owned()),
            },
            Tag {
                name: "api".to_owned(),
                foreground: Some("#ffffff".to_owned()),
                background: Some("#3b5bdb".to_owned()),
            },
        ],
        updated_at: Some(at_millis(1_765_300_000_000)),
        created_at: Some(at_millis(1_765_100_000_000)),
        creator: None,
        done_at: Some(at_millis(1_765_350_000_000)),
        ..task("a", "Task a", "to do", 1.)
    };
    assert_eq!(board.tasks, [expected]);
}

#[tokio::test]
async fn returns_the_description_of_each_task_as_plain_text_and_none_when_it_is_blank() {
    let server = MockServer::start().await;
    respond_to_list_request(&server, ok(list_with_statuses())).await;
    let described = |id: &str, text_content: serde_json::Value| {
        let mut task = wire_task(id, "to do", "open", json!(1));
        task["description"] = json!("<p>Ignored: the rich text</p>");
        task["text_content"] = text_content;
        task
    };
    let page = json!({"tasks": [
        described("a", json!("Queue edits made offline.\n\nReplay them later.\n")),
        described("b", json!("")),
        described("c", json!(" \n")),
        described("d", json!(null)),
        wire_task("e", "to do", "open", json!(1)),
    ], "last_page": true});
    respond_to_tasks_request(&server, 0, ok(page)).await;

    let board = client_for(&server)
        .board_content("900")
        .await
        .expect("the board loads");

    let descriptions: Vec<Option<&str>> = board
        .tasks
        .iter()
        .map(|task| task.description.as_deref())
        .collect();
    assert_eq!(
        descriptions,
        [
            Some("Queue edits made offline.\n\nReplay them later."),
            None,
            None,
            None,
            None
        ]
    );
}

#[tokio::test]
async fn returns_the_markdown_description_of_each_task_and_none_when_it_is_blank() {
    let server = MockServer::start().await;
    respond_to_list_request(&server, ok(list_with_statuses())).await;
    let described = |id: &str, markdown: serde_json::Value| {
        let mut task = wire_task(id, "to do", "open", json!(1));
        task["markdown_description"] = markdown;
        task
    };
    let page = json!({"tasks": [
        described("a", json!("Queue **edits** made offline.\n")),
        described("b", json!(" \n")),
        wire_task("c", "to do", "open", json!(1)),
    ], "last_page": true});
    respond_to_tasks_request(&server, 0, ok(page)).await;

    let board = client_for(&server)
        .board_content("900")
        .await
        .expect("the board loads");

    let descriptions: Vec<Option<&str>> = board
        .tasks
        .iter()
        .map(|task| task.markdown_description.as_deref())
        .collect();
    assert_eq!(
        descriptions,
        [Some("Queue **edits** made offline."), None, None]
    );
}

#[tokio::test]
async fn reads_the_images_of_a_description_from_its_markdown_each_once() {
    let server = MockServer::start().await;
    respond_to_list_request(&server, ok(list_with_statuses())).await;
    let mut task = wire_task("a", "to do", "open", json!(1));
    task["markdown_description"] = json!(
        "Before\n\n![](https://files.example/a/image.png)\n\
         ![Shot](https://files.example/b/Shot.PNG \"A title\")\n\
         ![](https://files.example/a/image.png)"
    );
    respond_to_tasks_request(&server, 0, ok(json!({"tasks": [task], "last_page": true}))).await;

    let board = client_for(&server)
        .board_content("900")
        .await
        .expect("the board loads");

    let images = board.tasks[0].description_images();
    let read: Vec<(&str, &str, Option<&str>)> = images
        .iter()
        .map(|image| {
            (
                image.url.as_str(),
                image.name.as_str(),
                image.extension.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (
                "https://files.example/a/image.png",
                "image.png",
                Some("png")
            ),
            ("https://files.example/b/Shot.PNG", "Shot.PNG", Some("png")),
        ]
    );
}

#[tokio::test]
async fn reads_each_priority_and_leaves_an_unknown_one_unset() {
    let server = MockServer::start().await;
    respond_to_list_request(&server, ok(list_with_statuses())).await;
    let tasks: Vec<serde_json::Value> = ["urgent", "high", "normal", "low", "someday"]
        .iter()
        .enumerate()
        .map(|(index, priority)| {
            let mut task = wire_task(&index.to_string(), "to do", "open", json!(index));
            task["priority"] = json!({"priority": priority, "color": "#000000"});
            task
        })
        .collect();
    respond_to_tasks_request(&server, 0, ok(json!({"tasks": tasks, "last_page": true}))).await;

    let board = client_for(&server)
        .board_content("900")
        .await
        .expect("the board loads");

    let priorities: Vec<Option<Priority>> = board.tasks.iter().map(|task| task.priority).collect();
    assert_eq!(
        priorities,
        [
            Some(Priority::Urgent),
            Some(Priority::High),
            Some(Priority::Normal),
            Some(Priority::Low),
            None
        ]
    );
}

#[tokio::test]
async fn reads_a_due_date_given_as_a_number() {
    let server = MockServer::start().await;
    respond_to_list_request(&server, ok(list_with_statuses())).await;
    let mut dated = wire_task("a", "to do", "open", json!(1));
    dated["due_date"] = json!(1_765_411_200_000_u64);
    respond_to_tasks_request(&server, 0, ok(json!({"tasks": [dated], "last_page": true}))).await;

    let board = client_for(&server)
        .board_content("900")
        .await
        .expect("the board loads");

    assert_eq!(board.tasks[0].due_date, Some(at_millis(1_765_411_200_000)));
}

/// A Subtask of `parent` as ClickUp sends it, at the Status `status` of kind `kind`.
fn wire_subtask(id: &str, parent: &str, status: &str, kind: &str) -> serde_json::Value {
    let mut subtask = wire_task(id, status, kind, json!(1));
    subtask["parent"] = json!(parent);
    subtask
}

#[tokio::test]
async fn counts_the_subtasks_of_each_task_and_those_at_a_done_or_closed_status() {
    let server = MockServer::start().await;
    let list = json!({"id": "900", "statuses": [
        {"status": "to do", "color": "#868b94", "orderindex": 0, "type": "open"},
        {"status": "shipped", "color": "#2f9e44", "orderindex": 1, "type": "done"},
        {"status": "closed", "color": "#008844", "orderindex": 2, "type": "closed"},
    ]});
    respond_to_list_request(&server, ok(list)).await;
    let first = json!({"tasks": [
        wire_task("a", "to do", "open", json!(1)),
        wire_subtask("a1", "a", "to do", "open"),
        wire_subtask("a2", "a", "shipped", "done"),
        wire_task("b", "to do", "open", json!(2)),
    ], "last_page": false});
    // A Subtask can come on a later page than its parent; a Subtask of a Subtask counts for
    // its own parent only.
    let last = json!({"tasks": [
        wire_subtask("a3", "a", "closed", "closed"),
        wire_subtask("a31", "a3", "shipped", "done"),
        wire_task("c", "to do", "open", json!(3)),
    ], "last_page": true});
    respond_to_tasks_request(&server, 0, ok(first)).await;
    respond_to_tasks_request(&server, 1, ok(last)).await;

    let board = client_for(&server)
        .board_content("900")
        .await
        .expect("the board loads");

    let progress: Vec<(&str, SubtaskProgress)> = board
        .tasks
        .iter()
        .map(|task| (task.id.as_str(), task.subtasks))
        .collect();
    assert_eq!(
        progress,
        [
            ("a", SubtaskProgress { total: 3, done: 2 }),
            ("b", SubtaskProgress { total: 0, done: 0 }),
            ("c", SubtaskProgress { total: 0, done: 0 }),
        ]
    );
}

#[tokio::test]
async fn lists_the_direct_subtasks_of_each_task_in_their_order_with_their_status() {
    let server = MockServer::start().await;
    let list = json!({"id": "900", "statuses": [
        {"status": "to do", "color": "#868b94", "orderindex": 0, "type": "open"},
        {"status": "shipped", "color": "#2f9e44", "orderindex": 1, "type": "done"},
    ]});
    respond_to_list_request(&server, ok(list)).await;
    let mut second = wire_subtask("a2", "a", "shipped", "done");
    second["orderindex"] = json!(2);
    let mut first = wire_subtask("a1", "a", "to do", "open");
    first["orderindex"] = json!(1);
    let tasks = json!({"tasks": [
        wire_task("a", "to do", "open", json!(1)),
        second,
        wire_subtask("a11", "a1", "to do", "open"),
        first,
    ], "last_page": true});
    respond_to_tasks_request(&server, 0, ok(tasks)).await;

    let board = client_for(&server)
        .board_content("900")
        .await
        .expect("the board loads");

    let subtasks: Vec<(&str, &str, bool)> = board.tasks[0]
        .subtask_list
        .iter()
        .map(|subtask| {
            (
                subtask.task.id.as_str(),
                subtask.status.name.as_str(),
                subtask.status.is_done(),
            )
        })
        .collect();
    assert_eq!(subtasks, [("a1", "to do", false), ("a2", "shipped", true)]);
}

#[tokio::test]
async fn tolerates_null_missing_and_unknown_fields() {
    let server = MockServer::start().await;
    let list = json!({"id": 900, "name": "Sprint 14", "folder": {"id": "457"}, "statuses": [
        {"id": "p900_1", "status": "in progress", "color": null, "orderindex": "1"},
        {"status": "to do", "orderindex": 0, "type": "open", "extra": true},
    ], "extra": true});
    respond_to_list_request(&server, ok(list)).await;
    let page = json!({"tasks": [
        {"id": 7, "name": "Without an order", "status": {"status": "to do"}, "custom_id": null,
         "priority": null, "due_date": null, "assignees": [], "tags": [], "extra": true},
        {"id": "8", "name": "Ordered", "status": {"status": "in progress", "type": null},
         "orderindex": "1.00000", "parent": null},
    ], "last_page": true, "extra": true});
    respond_to_tasks_request(&server, 0, ok(page)).await;

    let board = client_for(&server)
        .board_content("900")
        .await
        .expect("the board loads");

    let expected = BoardContent {
        statuses: vec![
            Status {
                name: "to do".to_owned(),
                color: None,
                kind: StatusKind::Open,
            },
            Status {
                name: "in progress".to_owned(),
                color: None,
                kind: StatusKind::Custom,
            },
        ],
        tasks: vec![
            task("8", "Ordered", "in progress", 1.),
            task("7", "Without an order", "to do", f64::INFINITY),
        ],
    };
    assert_eq!(board, expected);
}

#[tokio::test]
async fn fails_when_the_list_cannot_be_read() {
    let server = MockServer::start().await;
    let failure = ResponseTemplate::new(403)
        .set_body_json(json!({"err": "Team not authorized", "ECODE": "OAUTH_023"}));
    respond_to_list_request(&server, failure).await;
    respond_with_no_task(&server).await;

    let board = client_for(&server).board_content("900").await;

    assert!(
        matches!(board, Err(Error::Api { status: 403, .. })),
        "{board:?}"
    );
}

#[tokio::test]
async fn fails_when_a_page_of_tasks_cannot_be_read() {
    let server = MockServer::start().await;
    respond_to_list_request(&server, ok(list_with_statuses())).await;
    let first = json!({"tasks": [wire_task("a", "to do", "open", json!(1))], "last_page": false});
    respond_to_tasks_request(&server, 0, ok(first)).await;
    respond_to_tasks_request(&server, 1, ResponseTemplate::new(429)).await;

    let board = client_for(&server).board_content("900").await;

    assert!(matches!(board, Err(Error::RateLimited { .. })), "{board:?}");
}

#[tokio::test]
async fn reads_the_checklists_of_each_task_in_their_order_with_their_nested_items_under_them() {
    let server = MockServer::start().await;
    respond_to_list_request(&server, ok(list_with_statuses())).await;
    let mut with_checklists = wire_task("a", "to do", "open", json!(1));
    with_checklists["checklists"] = json!([
        {"id": "c2", "name": "Release", "orderindex": 2, "items": []},
        {"id": "c1", "name": "Review", "orderindex": 1, "resolved": 1, "unresolved": 2, "items": [
            {"id": "i2", "name": "Ship", "orderindex": 2, "resolved": false, "children": []},
            {"id": "i1", "name": "Test", "orderindex": 1, "resolved": true, "children": [
                {"id": "i11", "name": "On Linux", "orderindex": 0, "resolved": false},
            ]},
        ]},
    ]);
    let tasks = json!({"tasks": [with_checklists], "last_page": true});
    respond_to_tasks_request(&server, 0, ok(tasks)).await;

    let board = client_for(&server)
        .board_content("900")
        .await
        .expect("the board loads");

    let checklists = &board.tasks[0].checklists;
    let names: Vec<&str> = checklists
        .iter()
        .map(|checklist| checklist.name.as_str())
        .collect();
    let items: Vec<(&str, bool, usize)> = checklists[0]
        .items
        .iter()
        .map(|item| (item.name.as_str(), item.resolved, item.depth))
        .collect();
    assert_eq!(
        (names, items),
        (
            vec!["Review", "Release"],
            vec![
                ("Test", true, 0),
                ("On Linux", false, 1),
                ("Ship", false, 0)
            ]
        )
    );
}
