//! The space content operation, driven through the public client against a simulated ClickUp.

mod common;

use std::time::{Duration, Instant};

use clickup::{Error, Folder, List, SpaceContent};
use serde_json::json;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

/// Answers only the documented request: the Folders of Space 790 that are not archived.
async fn respond_to_folders_request(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/v2/space/790/folder"))
        .and(query_param("archived", "false"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(response)
        .mount(server)
        .await;
}

/// Answers only the documented request: the folderless Lists of Space 790 that are not archived.
async fn respond_to_folderless_lists_request(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/v2/space/790/list"))
        .and(query_param("archived", "false"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(response)
        .mount(server)
        .await;
}

fn ok(body: serde_json::Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

fn list(id: &str, name: &str) -> List {
    List {
        id: id.to_owned(),
        name: name.to_owned(),
        color: None,
    }
}

fn folder(id: &str, name: &str, lists: Vec<List>) -> Folder {
    Folder {
        id: id.to_owned(),
        name: name.to_owned(),
        lists,
    }
}

#[tokio::test]
async fn returns_the_folders_with_their_lists_and_the_folderless_lists_in_server_order() {
    let server = MockServer::start().await;
    let folders = json!({"folders": [
        {"id": "457", "name": "Roadmap", "hidden": false, "lists": [
            {"id": "125", "name": "Q2"},
            {"id": "124", "name": "Q1"},
        ]},
        {"id": "456", "name": "Bugs", "hidden": false, "lists": []},
    ]});
    let lists = json!({"lists": [
        {"id": "127", "name": "Inbox"},
        {"id": "126", "name": "Ideas"},
    ]});
    respond_to_folders_request(&server, ok(folders)).await;
    respond_to_folderless_lists_request(&server, ok(lists)).await;

    let content = client_for(&server).space_content("790").await;

    let expected = SpaceContent {
        folders: vec![
            folder("457", "Roadmap", vec![list("125", "Q2"), list("124", "Q1")]),
            folder("456", "Bugs", Vec::new()),
        ],
        folderless_lists: vec![list("127", "Inbox"), list("126", "Ideas")],
    };
    assert_eq!(content.ok(), Some(expected));
}

#[tokio::test]
async fn leaves_out_the_hidden_folders() {
    let server = MockServer::start().await;
    let folders = json!({"folders": [
        {"id": "455", "name": "hidden", "hidden": true, "lists": [{"id": "127", "name": "Inbox"}]},
        {"id": "457", "name": "Roadmap", "hidden": false, "lists": []},
    ]});
    let lists = json!({"lists": [{"id": "127", "name": "Inbox"}]});
    respond_to_folders_request(&server, ok(folders)).await;
    respond_to_folderless_lists_request(&server, ok(lists)).await;

    let content = client_for(&server).space_content("790").await;

    let expected = SpaceContent {
        folders: vec![folder("457", "Roadmap", Vec::new())],
        folderless_lists: vec![list("127", "Inbox")],
    };
    assert_eq!(content.ok(), Some(expected));
}

#[tokio::test]
async fn tolerates_null_missing_and_unknown_folder_and_list_fields() {
    let server = MockServer::start().await;
    let folders = json!({"folders": [
        {"id": 457, "name": "Roadmap", "orderindex": 0, "task_count": "3", "statuses": [], "space": {"id": "790"}, "lists": [
            {"id": 124, "name": "Q1", "status": null, "priority": null, "task_count": 3, "archived": false},
        ]},
        {"id": "456", "name": "Bugs", "parent_folder": null},
    ], "extra": true});
    let lists = json!({"lists": [
        {"id": 127, "name": "Inbox", "content": "", "due_date": null, "folder": {"id": "455", "hidden": true}},
    ], "extra": true});
    respond_to_folders_request(&server, ok(folders)).await;
    respond_to_folderless_lists_request(&server, ok(lists)).await;

    let content = client_for(&server).space_content("790").await;

    let expected = SpaceContent {
        folders: vec![
            folder("457", "Roadmap", vec![list("124", "Q1")]),
            folder("456", "Bugs", Vec::new()),
        ],
        folderless_lists: vec![list("127", "Inbox")],
    };
    assert_eq!(content.ok(), Some(expected));
}

#[tokio::test]
async fn reads_the_color_of_a_list_from_its_status() {
    // ClickUp keeps the colour of a List as a status of the List whose label it hides.
    let server = MockServer::start().await;
    let colored = json!({"status": "#e50000", "color": "#e50000", "hide_label": true});
    let folders = json!({"folders": [
        {"id": "457", "name": "Roadmap", "hidden": false, "lists": [
            {"id": "125", "name": "Q2", "status": colored},
            {"id": "124", "name": "Q1", "status": null},
        ]},
    ]});
    let lists = json!({"lists": [{"id": "127", "name": "Inbox", "status": colored}]});
    respond_to_folders_request(&server, ok(folders)).await;
    respond_to_folderless_lists_request(&server, ok(lists)).await;

    let content = client_for(&server).space_content("790").await;

    let red = |list: List| List {
        color: Some("#e50000".to_owned()),
        ..list
    };
    let expected = SpaceContent {
        folders: vec![folder(
            "457",
            "Roadmap",
            vec![red(list("125", "Q2")), list("124", "Q1")],
        )],
        folderless_lists: vec![red(list("127", "Inbox"))],
    };
    assert_eq!(content.ok(), Some(expected));
}

#[tokio::test]
async fn keeps_a_folder_whose_lists_are_not_described() {
    // The reference types the Lists of a Folder as strings, where ClickUp sends objects.
    let server = MockServer::start().await;
    let folders = json!({"folders": [
        {"id": "457", "name": "Roadmap", "hidden": false, "lists": ["124", {"id": "125", "name": "Q2"}]},
    ]});
    respond_to_folders_request(&server, ok(folders)).await;
    respond_to_folderless_lists_request(&server, ok(json!({"lists": []}))).await;

    let content = client_for(&server).space_content("790").await;

    let expected = SpaceContent {
        folders: vec![folder("457", "Roadmap", vec![list("125", "Q2")])],
        folderless_lists: Vec::new(),
    };
    assert_eq!(content.ok(), Some(expected));
}

#[tokio::test]
async fn returns_an_empty_content_when_the_space_has_no_folder_and_no_list() {
    let server = MockServer::start().await;
    respond_to_folders_request(&server, ok(json!({"folders": []}))).await;
    respond_to_folderless_lists_request(&server, ok(json!({"lists": []}))).await;

    let content = client_for(&server).space_content("790").await;

    assert_eq!(content.map(|content| content.is_empty()).ok(), Some(true));
}

#[tokio::test]
async fn fails_when_the_folders_cannot_be_listed() {
    let server = MockServer::start().await;
    let failure = ResponseTemplate::new(403)
        .set_body_json(json!({"err": "Team not authorized", "ECODE": "OAUTH_023"}));
    respond_to_folders_request(&server, failure).await;
    respond_to_folderless_lists_request(&server, ok(json!({"lists": []}))).await;

    let content = client_for(&server).space_content("790").await;

    assert!(
        matches!(content, Err(Error::Api { status: 403, .. })),
        "{content:?}"
    );
}

#[tokio::test]
async fn fails_when_the_folderless_lists_cannot_be_listed() {
    let server = MockServer::start().await;
    respond_to_folders_request(&server, ok(json!({"folders": []}))).await;
    respond_to_folderless_lists_request(&server, ResponseTemplate::new(429)).await;

    let content = client_for(&server).space_content("790").await;

    assert!(
        matches!(content, Err(Error::RateLimited { .. })),
        "{content:?}"
    );
}

#[tokio::test]
async fn fetches_the_folders_and_the_folderless_lists_concurrently() {
    // Two requests answering in 400 ms each take 800 ms one after the other.
    let slow = Duration::from_millis(400);
    let server = MockServer::start().await;
    respond_to_folders_request(&server, ok(json!({"folders": []})).set_delay(slow)).await;
    respond_to_folderless_lists_request(&server, ok(json!({"lists": []})).set_delay(slow)).await;

    let started = Instant::now();
    let content = client_for(&server).space_content("790").await;

    assert!(content.is_ok(), "{content:?}");
    assert!(started.elapsed() < slow * 2, "took {:?}", started.elapsed());
}
