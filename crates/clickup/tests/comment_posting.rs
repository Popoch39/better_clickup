//! Posting a Comment on a Task and deleting one, driven through the public client against a
//! simulated ClickUp.

mod common;

use std::time::{Duration, UNIX_EPOCH};

use clickup::{CommentBody, Error, PostedComment};
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

#[tokio::test]
async fn posts_the_text_and_returns_the_id_and_date_clickup_gave_the_comment() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v2/task/abc/comment"))
        .and(header("Authorization", AUTHORIZATION))
        .and(body_json(
            json!({"comment_text": "On it.", "notify_all": false}),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": 458,
            "hist_id": "26508",
            "date": 1_568_036_964_079_u64,
        })))
        .expect(1)
        .mount(&server)
        .await;

    let posted = client_for(&server)
        .post_comment("abc", &CommentBody::plain("On it."))
        .await
        .expect("the Comment is posted");

    let expected = PostedComment {
        id: "458".to_owned(),
        date: Some(UNIX_EPOCH + Duration::from_millis(1_568_036_964_079)),
    };
    assert_eq!(posted, expected);
}

#[tokio::test]
async fn deletes_the_comment() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/v2/comment/458"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .expect(1)
        .mount(&server)
        .await;

    let result = client_for(&server).delete_comment("458").await;

    assert!(result.is_ok(), "{result:?}");
}

#[tokio::test]
async fn fails_as_an_api_error_when_clickup_refuses_to_delete_the_comment() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/v2/comment/458"))
        .respond_with(
            ResponseTemplate::new(403)
                .set_body_json(json!({"err": "Not authorized", "ECODE": "COMM_041"})),
        )
        .mount(&server)
        .await;

    let result = client_for(&server).delete_comment("458").await;

    assert!(
        matches!(result, Err(Error::Api { status: 403, .. })),
        "{result:?}"
    );
}
