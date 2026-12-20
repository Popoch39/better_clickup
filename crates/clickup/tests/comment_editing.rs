//! Editing a Comment, driven through the public client against a simulated ClickUp.

mod common;

use std::time::{Duration, UNIX_EPOCH};

use clickup::{Attachment, Comment, CommentAssignment, Error, Mention, Mentioned, User};
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

fn user(id: &str, username: &str) -> User {
    User {
        id: id.to_owned(),
        username: username.to_owned(),
        initials: None,
        color: None,
        avatar_url: None,
    }
}

/// A plain Comment of Maya's, `458`, neither assigned nor holding images or Mentions.
fn plain_comment() -> Comment {
    Comment {
        id: "458".to_owned(),
        author: user("183", "Maya Chen"),
        date: Some(UNIX_EPOCH + Duration::from_millis(1_765_411_200_000)),
        text: "Fixed in the last bild.".to_owned(),
        images: Vec::new(),
        reply_count: 0,
        mentions: Vec::new(),
        assignment: None,
    }
}

/// Answers the edit of Comment `458` with `response`, once, when its body is `body`.
async fn respond_to_edit(server: &MockServer, body: serde_json::Value, response: ResponseTemplate) {
    Mock::given(method("PUT"))
        .and(path("/v2/comment/458"))
        .and(header("Authorization", AUTHORIZATION))
        .and(body_json(body))
        .respond_with(response)
        .expect(1)
        .mount(server)
        .await;
}

#[tokio::test]
async fn sends_the_new_text_of_an_unassigned_comment_as_unassigned_and_unresolved() {
    let server = MockServer::start().await;
    respond_to_edit(
        &server,
        json!({"comment_text": "Fixed in the last build.", "assignee": null, "resolved": false}),
        ResponseTemplate::new(200).set_body_json(json!({})),
    )
    .await;

    let result = client_for(&server)
        .edit_comment(&plain_comment(), "Fixed in the last build.")
        .await;

    assert!(result.is_ok(), "{result:?}");
}

#[tokio::test]
async fn sends_the_assignee_and_the_resolved_state_of_an_assigned_comment_back_unchanged() {
    let server = MockServer::start().await;
    respond_to_edit(
        &server,
        json!({"comment_text": "Please review.", "assignee": 7, "resolved": true}),
        ResponseTemplate::new(200).set_body_json(json!({})),
    )
    .await;
    let comment = Comment {
        assignment: Some(CommentAssignment {
            assignee: user("7", "Theo"),
            assigned_by: Some(user("183", "Maya Chen")),
            resolved: true,
        }),
        ..plain_comment()
    };

    let result = client_for(&server)
        .edit_comment(&comment, "Please review.")
        .await;

    assert!(result.is_ok(), "{result:?}");
}

#[tokio::test]
async fn fails_as_an_api_error_when_clickup_refuses_the_edit() {
    let server = MockServer::start().await;
    respond_to_edit(
        &server,
        json!({"comment_text": "Fixed in the last build.", "assignee": null, "resolved": false}),
        ResponseTemplate::new(403)
            .set_body_json(json!({"err": "Not authorized", "ECODE": "COMM_041"})),
    )
    .await;

    let result = client_for(&server)
        .edit_comment(&plain_comment(), "Fixed in the last build.")
        .await;

    assert!(
        matches!(result, Err(Error::Api { status: 403, .. })),
        "{result:?}"
    );
}

#[test]
fn a_comment_of_plain_text_can_be_edited_without_losing_anything() {
    assert!(plain_comment().edits_without_loss());
}

#[test]
fn a_comment_with_a_mention_cannot_be_edited_without_losing_it() {
    let comment = Comment {
        text: "@Theo can you check?".to_owned(),
        mentions: vec![Mention {
            mentioned: Mentioned::User("7".to_owned()),
            name: "Theo".to_owned(),
            range: 0..5,
        }],
        ..plain_comment()
    };

    assert!(!comment.edits_without_loss());
}

#[test]
fn a_comment_with_an_image_cannot_be_edited_without_losing_it() {
    let comment = Comment {
        images: vec![Attachment {
            id: "img1".to_owned(),
            name: "screenshot.png".to_owned(),
            extension: Some("png".to_owned()),
            url: "https://example.com/screenshot.png".to_owned(),
            thumbnail_url: None,
        }],
        ..plain_comment()
    };

    assert!(!comment.edits_without_loss());
}
