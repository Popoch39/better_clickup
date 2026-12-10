//! The workspaces operation, driven through the public client against a simulated ClickUp.

mod common;

use clickup::{Error, Workspace};
use serde_json::json;
use wiremock::matchers::{header, method, path};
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

fn workspace(id: &str, name: &str) -> Workspace {
    Workspace {
        id: id.to_owned(),
        name: name.to_owned(),
        color: None,
        avatar_url: None,
    }
}

#[tokio::test]
async fn returns_the_workspaces_in_server_order() {
    let server = MockServer::start().await;
    let body = json!({"teams": [
        {"id": "9002", "name": "Zebra"},
        {"id": "9001", "name": "Acme"},
        {"id": "9003", "name": "Mango"},
    ]});
    respond_to_workspaces_request(&server, ResponseTemplate::new(200).set_body_json(body)).await;

    let workspaces = client_for(&server).workspaces().await;

    let expected = vec![
        workspace("9002", "Zebra"),
        workspace("9001", "Acme"),
        workspace("9003", "Mango"),
    ];
    assert_eq!(workspaces.ok(), Some(expected));
}

#[tokio::test]
async fn returns_the_color_and_the_avatar_url_of_a_workspace() {
    let server = MockServer::start().await;
    let body = json!({"teams": [{
        "id": "9001",
        "name": "Acme",
        "color": "#40BC86",
        "avatar": "https://attachments.example/acme.png",
    }]});
    respond_to_workspaces_request(&server, ResponseTemplate::new(200).set_body_json(body)).await;

    let workspaces = client_for(&server).workspaces().await;

    let expected = vec![Workspace {
        id: "9001".to_owned(),
        name: "Acme".to_owned(),
        color: Some("#40BC86".to_owned()),
        avatar_url: Some("https://attachments.example/acme.png".to_owned()),
    }];
    assert_eq!(workspaces.ok(), Some(expected));
}

#[tokio::test]
async fn tolerates_null_missing_and_unknown_workspace_fields() {
    let server = MockServer::start().await;
    let body = json!({"teams": [
        {"id": 9001, "name": "Acme", "color": null, "avatar": null, "members": [{"user": {"id": 1}}]},
        {"id": "9002", "name": "Zebra", "future": {"a": []}},
    ], "extra": true});
    respond_to_workspaces_request(&server, ResponseTemplate::new(200).set_body_json(body)).await;

    let workspaces = client_for(&server).workspaces().await;

    let expected = vec![workspace("9001", "Acme"), workspace("9002", "Zebra")];
    assert_eq!(workspaces.ok(), Some(expected));
}

#[tokio::test]
async fn returns_no_workspace_when_the_authorized_user_has_none() {
    let server = MockServer::start().await;
    let body = json!({"teams": []});
    respond_to_workspaces_request(&server, ResponseTemplate::new(200).set_body_json(body)).await;

    let workspaces = client_for(&server).workspaces().await;

    assert_eq!(workspaces.ok(), Some(Vec::new()));
}

#[tokio::test]
async fn reports_the_failure_to_list_workspaces() {
    let server = MockServer::start().await;
    respond_to_workspaces_request(&server, ResponseTemplate::new(401)).await;

    let workspaces = client_for(&server).workspaces().await;

    assert!(
        matches!(workspaces, Err(Error::Unauthorized)),
        "{workspaces:?}"
    );
}
