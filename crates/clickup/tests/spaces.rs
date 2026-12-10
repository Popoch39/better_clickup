//! The spaces operation, driven through the public client against a simulated ClickUp.

mod common;

use clickup::{Error, Space};
use serde_json::json;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

/// Answers only the documented request: the Spaces of Workspace 9001 that are not archived.
async fn respond_to_spaces_request(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/v2/team/9001/space"))
        .and(query_param("archived", "false"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(response)
        .mount(server)
        .await;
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
async fn returns_the_non_archived_spaces_of_a_workspace_in_server_order() {
    let server = MockServer::start().await;
    let body = json!({"spaces": [
        {"id": "790", "name": "Support", "private": false},
        {"id": "788", "name": "Engineering", "private": false},
        {"id": "789", "name": "Marketing", "private": false},
    ]});
    respond_to_spaces_request(&server, ResponseTemplate::new(200).set_body_json(body)).await;

    let spaces = client_for(&server).spaces("9001").await;

    let expected = vec![
        space("790", "Support"),
        space("788", "Engineering"),
        space("789", "Marketing"),
    ];
    assert_eq!(spaces.ok(), Some(expected));
}

#[tokio::test]
async fn returns_the_private_flag_the_color_and_the_avatar_url_of_a_space() {
    let server = MockServer::start().await;
    let body = json!({"spaces": [{
        "id": "790",
        "name": "Support",
        "private": true,
        "color": "#FF5733",
        "avatar": "https://attachments.example/support.png",
    }]});
    respond_to_spaces_request(&server, ResponseTemplate::new(200).set_body_json(body)).await;

    let spaces = client_for(&server).spaces("9001").await;

    let expected = vec![Space {
        id: "790".to_owned(),
        name: "Support".to_owned(),
        private: true,
        color: Some("#FF5733".to_owned()),
        avatar_url: Some("https://attachments.example/support.png".to_owned()),
    }];
    assert_eq!(spaces.ok(), Some(expected));
}

#[tokio::test]
async fn tolerates_null_missing_and_unknown_space_fields() {
    let server = MockServer::start().await;
    let body = json!({"spaces": [
        {"id": 790, "name": "Support", "private": false, "color": null, "avatar": null, "archived": false, "statuses": [{"status": "to do"}]},
        {"id": "788", "name": "Engineering", "features": {"due_dates": {"enabled": true}}},
    ], "extra": true});
    respond_to_spaces_request(&server, ResponseTemplate::new(200).set_body_json(body)).await;

    let spaces = client_for(&server).spaces("9001").await;

    let expected = vec![space("790", "Support"), space("788", "Engineering")];
    assert_eq!(spaces.ok(), Some(expected));
}

#[tokio::test]
async fn returns_no_space_when_the_workspace_has_none() {
    let server = MockServer::start().await;
    let body = json!({"spaces": []});
    respond_to_spaces_request(&server, ResponseTemplate::new(200).set_body_json(body)).await;

    let spaces = client_for(&server).spaces("9001").await;

    assert_eq!(spaces.ok(), Some(Vec::new()));
}

#[tokio::test]
async fn reports_the_failure_to_list_spaces() {
    let server = MockServer::start().await;
    let response = ResponseTemplate::new(403)
        .set_body_json(json!({"err": "Team not authorized", "ECODE": "OAUTH_023"}));
    respond_to_spaces_request(&server, response).await;

    let spaces = client_for(&server).spaces("9001").await;

    assert!(
        matches!(spaces, Err(Error::Api { status: 403, .. })),
        "{spaces:?}"
    );
}
