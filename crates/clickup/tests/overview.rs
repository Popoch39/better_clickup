//! The overview operation, driven through the public client against a simulated ClickUp.

mod common;

use std::time::{Duration, Instant};

use clickup::{Error, Space, Workspace};
use serde_json::json;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

async fn respond_to_workspaces_request(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/v2/team"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(response)
        .mount(server)
        .await;
}

async fn respond_to_spaces_request(
    server: &MockServer,
    workspace_id: &str,
    response: ResponseTemplate,
) {
    Mock::given(method("GET"))
        .and(path(format!("/v2/team/{workspace_id}/space")))
        .and(query_param("archived", "false"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(response)
        .mount(server)
        .await;
}

fn three_workspaces() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({"teams": [
        {"id": "9002", "name": "Zebra"},
        {"id": "9001", "name": "Acme"},
        {"id": "9003", "name": "Mango"},
    ]}))
}

fn one_space(id: &str, name: &str) -> ResponseTemplate {
    ResponseTemplate::new(200)
        .set_body_json(json!({"spaces": [{"id": id, "name": name, "private": false}]}))
}

fn workspace(id: &str, name: &str) -> Workspace {
    Workspace {
        id: id.to_owned(),
        name: name.to_owned(),
        color: None,
        avatar_url: None,
    }
}

fn space(id: &str, name: &str) -> Space {
    Space {
        id: id.to_owned(),
        name: name.to_owned(),
        private: false,
        color: None,
        avatar_url: None,
    }
}

#[tokio::test]
async fn returns_every_workspace_with_its_own_spaces_in_server_order() {
    let server = MockServer::start().await;
    respond_to_workspaces_request(&server, three_workspaces()).await;
    respond_to_spaces_request(&server, "9001", one_space("788", "Engineering")).await;
    respond_to_spaces_request(&server, "9002", one_space("790", "Support")).await;
    respond_to_spaces_request(&server, "9003", one_space("789", "Marketing")).await;

    let overview = client_for(&server)
        .overview()
        .await
        .expect("the Workspaces are listed");

    let loaded: Vec<_> = overview
        .into_iter()
        .map(|entry| (entry.workspace, entry.spaces.ok()))
        .collect();
    let expected = vec![
        (
            workspace("9002", "Zebra"),
            Some(vec![space("790", "Support")]),
        ),
        (
            workspace("9001", "Acme"),
            Some(vec![space("788", "Engineering")]),
        ),
        (
            workspace("9003", "Mango"),
            Some(vec![space("789", "Marketing")]),
        ),
    ];
    assert_eq!(loaded, expected);
}

#[tokio::test]
async fn keeps_the_other_workspaces_when_the_spaces_of_one_cannot_be_loaded() {
    let server = MockServer::start().await;
    respond_to_workspaces_request(&server, three_workspaces()).await;
    respond_to_spaces_request(&server, "9002", one_space("790", "Support")).await;
    let failure = ResponseTemplate::new(403)
        .set_body_json(json!({"err": "Team not authorized", "ECODE": "OAUTH_023"}));
    respond_to_spaces_request(&server, "9001", failure).await;
    respond_to_spaces_request(&server, "9003", one_space("789", "Marketing")).await;

    let overview = client_for(&server)
        .overview()
        .await
        .expect("the Workspaces are listed");

    let loaded: Vec<_> = overview
        .into_iter()
        .map(|entry| (entry.workspace, entry.spaces.ok()))
        .collect();
    let expected = vec![
        (
            workspace("9002", "Zebra"),
            Some(vec![space("790", "Support")]),
        ),
        (workspace("9001", "Acme"), None),
        (
            workspace("9003", "Mango"),
            Some(vec![space("789", "Marketing")]),
        ),
    ];
    assert_eq!(loaded, expected);
}

#[tokio::test]
async fn carries_the_error_of_the_workspace_whose_spaces_cannot_be_loaded() {
    let server = MockServer::start().await;
    let one_workspace = json!({"teams": [{"id": "9001", "name": "Acme"}]});
    respond_to_workspaces_request(
        &server,
        ResponseTemplate::new(200).set_body_json(one_workspace),
    )
    .await;
    respond_to_spaces_request(&server, "9001", ResponseTemplate::new(429)).await;

    let overview = client_for(&server)
        .overview()
        .await
        .expect("the Workspaces are listed");

    let spaces = overview.into_iter().next().map(|entry| entry.spaces);
    assert!(
        matches!(spaces, Some(Err(Error::RateLimited { .. }))),
        "{spaces:?}"
    );
}

#[tokio::test]
async fn fails_as_a_whole_when_the_workspaces_cannot_be_listed() {
    let server = MockServer::start().await;
    let failure = ResponseTemplate::new(500)
        .set_body_json(json!({"err": "Internal error", "ECODE": "APP_500"}));
    respond_to_workspaces_request(&server, failure).await;

    let overview = client_for(&server).overview().await;

    assert!(
        matches!(overview, Err(Error::Api { status: 500, .. })),
        "{overview:?}"
    );
}

#[tokio::test]
async fn returns_an_empty_overview_when_the_authorized_user_has_no_workspace() {
    let server = MockServer::start().await;
    respond_to_workspaces_request(
        &server,
        ResponseTemplate::new(200).set_body_json(json!({"teams": []})),
    )
    .await;

    let overview = client_for(&server)
        .overview()
        .await
        .expect("the Workspaces are listed");

    assert!(overview.is_empty(), "{overview:?}");
}

#[tokio::test]
async fn fetches_the_spaces_of_all_workspaces_concurrently() {
    // Three Workspaces answering in 400 ms each take 1.2 s one after the other.
    let slow = Duration::from_millis(400);
    let server = MockServer::start().await;
    respond_to_workspaces_request(&server, three_workspaces()).await;
    for (workspace_id, space_id) in [("9001", "788"), ("9002", "790"), ("9003", "789")] {
        let response = one_space(space_id, "Space").set_delay(slow);
        respond_to_spaces_request(&server, workspace_id, response).await;
    }

    let started = Instant::now();
    let overview = client_for(&server).overview().await;

    assert!(overview.is_ok(), "{overview:?}");
    assert!(started.elapsed() < slow * 2, "took {:?}", started.elapsed());
}

#[tokio::test]
async fn fetches_the_spaces_of_a_few_workspaces_at_a_time() {
    // One Workspace more than the client loads at a time: its Spaces request has to wait for
    // one of the first four to finish, so the whole overview takes two delays instead of one.
    let slow = Duration::from_millis(300);
    let workspace_ids = ["9001", "9002", "9003", "9004", "9005"];
    let server = MockServer::start().await;
    let teams: Vec<_> = workspace_ids
        .iter()
        .map(|id| json!({"id": id, "name": "Workspace"}))
        .collect();
    respond_to_workspaces_request(
        &server,
        ResponseTemplate::new(200).set_body_json(json!({"teams": teams})),
    )
    .await;
    for workspace_id in workspace_ids {
        let response = one_space("788", "Space").set_delay(slow);
        respond_to_spaces_request(&server, workspace_id, response).await;
    }

    let started = Instant::now();
    let overview = client_for(&server).overview().await;

    assert!(overview.is_ok(), "{overview:?}");
    assert!(
        started.elapsed() >= slow * 2,
        "took {:?}",
        started.elapsed()
    );
}
