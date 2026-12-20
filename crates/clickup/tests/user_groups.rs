//! The User groups of a Workspace, and the Mentions of them, driven through the public client
//! against a simulated ClickUp.

mod common;

use clickup::{Error, User, UserGroup};
use serde_json::json;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

/// Answers only the documented request for the User groups of Workspace `2611`.
async fn respond_to_user_groups_request(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/v2/group"))
        .and(query_param("team_id", "2611"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(response)
        .expect(1)
        .mount(server)
        .await;
}

fn member(id: u64, name: &str) -> serde_json::Value {
    json!({"id": id, "username": name, "email": "someone@example.com", "color": "#7b68ee",
           "initials": "XX", "profilePicture": null})
}

/// The User groups of Workspace `2611` as ClickUp documents them: Design holds Theo and Maya,
/// Backend holds Maya only.
fn groups() -> serde_json::Value {
    json!({"groups": [
        {"id": "5f1c2a", "team_id": "2611", "userid": 183, "name": "Design", "handle": "design",
         "date_created": "1640122758426", "initials": "D",
         "members": [member(7, "Theo Martin"), member(183, "Maya Chen")],
         "avatar": {"attachment_id": null, "color": null, "source": null, "icon": null}},
        {"id": "9b0e41", "team_id": "2611", "userid": 183, "name": "Backend", "handle": "backend",
         "date_created": "1640122758426", "initials": "B",
         "members": [member(183, "Maya Chen")], "avatar": null},
    ]})
}

fn theo() -> User {
    User {
        id: "7".to_owned(),
        username: "Theo Martin".to_owned(),
        initials: Some("TM".to_owned()),
        color: None,
        avatar_url: None,
    }
}

async fn list_the_groups(server: &MockServer) -> Vec<UserGroup> {
    respond_to_user_groups_request(server, ResponseTemplate::new(200).set_body_json(groups()))
        .await;
    client_for(server)
        .user_groups("2611")
        .await
        .expect("the User groups are listed")
}

#[tokio::test]
async fn lists_the_user_groups_of_a_workspace_with_their_members() {
    let server = MockServer::start().await;

    let groups = list_the_groups(&server).await;

    let listed: Vec<(&str, &str, Vec<&str>)> = groups
        .iter()
        .map(|group| {
            let members = group.members.iter().map(|user| user.id.as_str()).collect();
            (group.id.as_str(), group.name.as_str(), members)
        })
        .collect();
    assert_eq!(
        listed,
        [
            ("5f1c2a", "Design", vec!["7", "183"]),
            ("9b0e41", "Backend", vec!["183"]),
        ]
    );
}

#[tokio::test]
async fn tells_which_user_groups_a_member_belongs_to() {
    let server = MockServer::start().await;

    let groups = list_the_groups(&server).await;

    let theirs: Vec<&str> = groups
        .iter()
        .filter(|group| group.has_member(&theo()))
        .map(|group| group.name.as_str())
        .collect();
    assert_eq!(theirs, ["Design"]);
}

#[tokio::test]
async fn lists_no_user_group_for_a_workspace_without_any() {
    let server = MockServer::start().await;
    respond_to_user_groups_request(
        &server,
        ResponseTemplate::new(200).set_body_json(json!({"groups": []})),
    )
    .await;

    let groups = client_for(&server)
        .user_groups("2611")
        .await
        .expect("the empty list loads");

    assert!(groups.is_empty(), "{groups:?}");
}

#[tokio::test]
async fn fails_as_an_api_error_when_clickup_refuses_the_user_groups() {
    let server = MockServer::start().await;
    respond_to_user_groups_request(
        &server,
        ResponseTemplate::new(403)
            .set_body_json(json!({"err": "Team not authorized", "ECODE": "OAUTH_027"})),
    )
    .await;

    let result = client_for(&server).user_groups("2611").await;

    assert!(
        matches!(result, Err(Error::Api { status: 403, .. })),
        "{result:?}"
    );
}
