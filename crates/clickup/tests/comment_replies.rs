//! The replies of a Comment, driven through the public client against a simulated ClickUp.

mod common;

use clickup::{Comment, Error};
use serde_json::json;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

/// Answers only the documented request for the replies of Comment `458`.
async fn respond_to_replies_request(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/v2/comment/458/reply"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(response)
        .expect(1)
        .mount(server)
        .await;
}

fn reply(id: &str, text: &str, date: &str) -> serde_json::Value {
    json!({
        "id": id,
        "comment": [{"text": format!("{text}\n")}],
        "comment_text": text,
        "user": {"id": 183, "username": "Maya Chen", "color": "#ffe1d3", "initials": "MC", "profilePicture": null},
        "date": date,
    })
}

fn texts(replies: &[Comment]) -> Vec<&str> {
    replies.iter().map(|reply| reply.text.as_str()).collect()
}

#[tokio::test]
async fn lists_the_replies_of_a_comment_oldest_first_drawn_like_comments() {
    let server = MockServer::start().await;
    let replies = json!({"comments": [
        reply("r2", "Thanks, merged.", "1765411260000"),
        reply("r1", "Fixed in the last build.", "1765411200000"),
        reply("r3", "Confirmed on staging.", "1765411320000"),
    ]});
    respond_to_replies_request(&server, ResponseTemplate::new(200).set_body_json(replies)).await;

    let replies = client_for(&server)
        .comment_replies("458")
        .await
        .expect("the replies load");

    assert_eq!(
        texts(&replies),
        [
            "Fixed in the last build.",
            "Thanks, merged.",
            "Confirmed on staging."
        ]
    );
}

#[tokio::test]
async fn lists_no_reply_for_an_empty_thread() {
    let server = MockServer::start().await;
    respond_to_replies_request(
        &server,
        ResponseTemplate::new(200).set_body_json(json!({"comments": []})),
    )
    .await;

    let replies = client_for(&server)
        .comment_replies("458")
        .await
        .expect("the empty thread loads");

    assert!(replies.is_empty(), "{replies:?}");
}

#[tokio::test]
async fn fails_as_an_api_error_when_clickup_refuses_the_replies() {
    let server = MockServer::start().await;
    respond_to_replies_request(
        &server,
        ResponseTemplate::new(403)
            .set_body_json(json!({"err": "Not authorized", "ECODE": "COMM_041"})),
    )
    .await;

    let result = client_for(&server).comment_replies("458").await;

    assert!(
        matches!(result, Err(Error::Api { status: 403, .. })),
        "{result:?}"
    );
}
