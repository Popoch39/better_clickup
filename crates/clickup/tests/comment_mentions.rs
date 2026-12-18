//! The Mentions and the assignment of a Comment, read through the public client against a
//! simulated ClickUp, in the shape ClickUp was seen to send them.

mod common;

use clickup::{Comment, CommentAssignment, Mention, Mentioned, User, UserGroup};
use serde_json::json;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

/// Answers the request for the Comments of Task `abc` with `comments`, newest first.
async fn respond_with_comments(server: &MockServer, comments: serde_json::Value) {
    Mock::given(method("GET"))
        .and(path("/v2/task/abc/comment"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"comments": comments})))
        .mount(server)
        .await;
}

/// The only Comment of Task `abc`, as the client reads it.
async fn read_the_comment(server: &MockServer) -> Comment {
    let mut comments = client_for(server)
        .task_comments("abc")
        .await
        .expect("the Comments load");
    assert_eq!(comments.len(), 1);
    comments.remove(0)
}

fn maya() -> serde_json::Value {
    json!({"id": 183, "username": "Maya Chen", "email": "maya@example.com", "color": "#ffe1d3", "initials": "MC", "profilePicture": null})
}

/// A user Mention part as ClickUp sends it: its text, and the user without a colour.
fn user_tag(id: u64, name: &str) -> serde_json::Value {
    json!({"type": "tag", "text": format!("@{name}"), "user": {"id": id, "username": name, "email": "someone@example.com", "initials": "XX", "profilePicture": null}})
}

fn text(text: &str) -> serde_json::Value {
    json!({"text": text, "attributes": {}})
}

/// A Comment of `parts`, written by Maya, with `extra` fields.
fn comment_of(parts: serde_json::Value, extra: serde_json::Value) -> serde_json::Value {
    let mut comment = json!({
        "id": "90160001",
        "comment": parts,
        "comment_text": "",
        "user": maya(),
        "date": "1765411200000",
        "reply_count": 0,
        "reactions": [],
        "assignee": null,
        "group_assignee": null,
    });
    if let (Some(comment), Some(extra)) = (comment.as_object_mut(), extra.as_object()) {
        comment.extend(extra.clone());
    }
    comment
}

#[tokio::test]
async fn reads_the_users_a_comment_mentions_and_where_they_sit_in_its_text() {
    let server = MockServer::start().await;
    let parts = json!([
        user_tag(7, "Theo Martin"),
        text(" "),
        user_tag(42, "Ada"),
        text(" can you check the banner?"),
        {"text": "\n", "attributes": {"block-id": "block-1"}},
    ]);
    respond_with_comments(&server, json!([comment_of(parts, json!({}))])).await;

    let comment = read_the_comment(&server).await;

    assert_eq!(comment.text, "@Theo Martin @Ada can you check the banner?");
    assert_eq!(
        comment.mentions,
        [
            Mention {
                mentioned: Mentioned::User("7".to_owned()),
                name: "Theo Martin".to_owned(),
                range: 0..12,
            },
            Mention {
                mentioned: Mentioned::User("42".to_owned()),
                name: "Ada".to_owned(),
                range: 13..17,
            },
        ]
    );
}

#[tokio::test]
async fn reads_a_user_group_mention() {
    let server = MockServer::start().await;
    let parts = json!([
        {"type": "tag", "text": "@Design", "group": {"id": "5f1c2a", "name": "Design"}},
        text(" please review\n"),
    ]);
    respond_with_comments(&server, json!([comment_of(parts, json!({}))])).await;

    let comment = read_the_comment(&server).await;

    assert_eq!(
        comment.mentions,
        [Mention {
            mentioned: Mentioned::UserGroup("5f1c2a".to_owned()),
            name: "Design".to_owned(),
            range: 0..7,
        }]
    );
}

fn theo() -> User {
    User {
        id: "7".to_owned(),
        username: "Theo Martin".to_owned(),
        initials: Some("TM".to_owned()),
        color: Some("#7b68ee".to_owned()),
        avatar_url: None,
    }
}

fn theo_json() -> serde_json::Value {
    json!({"id": 7, "username": "Theo Martin", "email": "theo@example.com", "color": "#7b68ee", "initials": "TM", "profilePicture": null})
}

#[tokio::test]
async fn reads_who_an_assigned_comment_is_assigned_to_and_that_it_is_not_resolved() {
    let server = MockServer::start().await;
    let extra = json!({"assignee": theo_json(), "assigned_by": maya(), "resolved": false});
    respond_with_comments(
        &server,
        json!([comment_of(json!([text("Fix it\n")]), extra)]),
    )
    .await;

    let comment = read_the_comment(&server).await;

    let assignment = comment.assignment.expect("the Comment is assigned");
    assert_eq!(
        (
            assignment.assignee,
            assignment.assigned_by.map(|by| by.id),
            assignment.resolved
        ),
        (theo(), Some("183".to_owned()), false)
    );
}

#[tokio::test]
async fn reads_that_an_assigned_comment_is_resolved() {
    let server = MockServer::start().await;
    let extra = json!({"assignee": theo_json(), "assigned_by": maya(), "resolved": true});
    respond_with_comments(
        &server,
        json!([comment_of(json!([text("Fix it\n")]), extra)]),
    )
    .await;

    let comment = read_the_comment(&server).await;

    assert_eq!(
        comment.assignment.map(|assignment| assignment.resolved),
        Some(true)
    );
}

#[tokio::test]
async fn reads_no_assignment_on_a_comment_assigned_to_nobody() {
    let server = MockServer::start().await;
    respond_with_comments(
        &server,
        json!([comment_of(json!([text("Fix it\n")]), json!({}))]),
    )
    .await;

    let comment = read_the_comment(&server).await;

    assert_eq!(comment.assignment, None::<CommentAssignment>);
}

/// Answers `GET /v2/team` with Workspace `2611`, whose members are Maya and Theo, and another.
async fn respond_with_workspaces(server: &MockServer) {
    let member = |user: serde_json::Value| json!({"user": user});
    let body = json!({"teams": [
        {"id": "999", "name": "Other", "members": [member(json!({"id": 1, "username": "Nobody"}))]},
        {"id": "2611", "name": "Acme", "color": null, "avatar": null, "members": [member(maya()), member(theo_json())]},
    ]});
    Mock::given(method("GET"))
        .and(path("/v2/team"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}

#[tokio::test]
async fn lists_the_members_of_a_workspace() {
    let server = MockServer::start().await;
    respond_with_workspaces(&server).await;

    let members = client_for(&server)
        .workspace_members("2611")
        .await
        .expect("the members load");

    let ids: Vec<&str> = members.iter().map(|member| member.id.as_str()).collect();
    assert_eq!(ids, ["183", "7"]);
}

#[tokio::test]
async fn identifies_a_mention_without_identifier_by_the_name_of_a_member_of_the_workspace() {
    let server = MockServer::start().await;
    let parts = json!([
        text("Thanks "),
        {"type": "tag", "text": "@theo martin"},
        text("\n"),
    ]);
    respond_with_comments(&server, json!([comment_of(parts, json!({}))])).await;
    respond_with_workspaces(&server).await;
    let mut comment = read_the_comment(&server).await;
    let members = client_for(&server)
        .workspace_members("2611")
        .await
        .expect("the members load");

    comment.identify_mentions(&members);

    assert_eq!(
        comment.mentions,
        [Mention {
            mentioned: Mentioned::User("7".to_owned()),
            name: "theo martin".to_owned(),
            range: 7..19,
        }]
    );
}

#[tokio::test]
async fn leaves_unidentified_a_mention_no_member_bears_the_name_of() {
    let server = MockServer::start().await;
    let parts = json!([{"type": "tag", "text": "@Someone Gone"}, text("\n")]);
    respond_with_comments(&server, json!([comment_of(parts, json!({}))])).await;
    let mut comment = read_the_comment(&server).await;

    comment.identify_mentions(&[theo()]);

    assert_eq!(comment.mentions[0].mentioned, Mentioned::Unidentified);
}

/// The User group Design, which holds Theo.
fn design() -> UserGroup {
    UserGroup {
        id: "5f1c2a".to_owned(),
        name: "Design".to_owned(),
        members: vec![theo()],
    }
}

/// A Mention of the User group `id`, named `name`.
fn group_mention(id: &str, name: &str) -> Mention {
    Mention {
        mentioned: Mentioned::UserGroup(id.to_owned()),
        name: name.to_owned(),
        range: 0..name.len() + 1,
    }
}

#[test]
fn a_mention_of_a_user_group_concerns_its_members() {
    let mention = group_mention("5f1c2a", "Design");

    assert!(mention.concerns(&theo(), &[design()]));
}

#[test]
fn a_mention_of_a_user_group_does_not_concern_who_is_not_in_it() {
    let backend = UserGroup {
        id: "9b0e41".to_owned(),
        name: "Backend".to_owned(),
        members: Vec::new(),
    };
    let mention = group_mention("9b0e41", "Backend");

    assert!(!mention.concerns(&theo(), &[design(), backend]));
}

#[test]
fn a_mention_of_a_member_concerns_them_whatever_their_user_groups() {
    let mention = Mention {
        mentioned: Mentioned::User("7".to_owned()),
        name: "Theo Martin".to_owned(),
        range: 0..12,
    };

    assert!(mention.concerns(&theo(), &[]));
}

#[test]
fn a_mention_without_identifier_concerns_the_members_of_the_user_group_it_bears_the_name_of() {
    let mention = Mention {
        mentioned: Mentioned::Unidentified,
        name: "design".to_owned(),
        range: 0..7,
    };

    assert!(mention.concerns(&theo(), &[design()]));
}
