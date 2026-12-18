//! Posting a Comment or a reply that Mentions members and User groups, driven through the public
//! client against a simulated ClickUp: the Mentions go as `tag` parts of the rich-text
//! `comment` array, with the plain text alongside.

mod common;

use clickup::{CommentBody, Mention, Mentioned};
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

/// "Thanks @Ada, @Design will review.", Mentioning the member `183` and the User group `G7`.
fn thanks_with_mentions() -> CommentBody {
    let text = "Thanks @Ada, @Design will review.";
    CommentBody {
        text: text.to_owned(),
        mentions: vec![
            Mention {
                mentioned: Mentioned::User("183".to_owned()),
                name: "Ada".to_owned(),
                range: 7..11,
            },
            Mention {
                mentioned: Mentioned::UserGroup("G7".to_owned()),
                name: "Design".to_owned(),
                range: 13..20,
            },
        ],
    }
}

/// The body ClickUp is sent for [`thanks_with_mentions`].
fn thanks_with_mentions_sent() -> serde_json::Value {
    json!({
        "comment": [
            {"text": "Thanks "},
            {"type": "tag", "user": {"id": 183}},
            {"text": ", "},
            {"type": "tag", "group": {"id": "G7"}},
            {"text": " will review."},
        ],
        "comment_text": "Thanks @Ada, @Design will review.",
        "notify_all": false,
    })
}

#[tokio::test]
async fn a_comment_sends_its_mentions_as_tag_parts_with_its_plain_text() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v2/task/abc/comment"))
        .and(header("Authorization", AUTHORIZATION))
        .and(body_json(thanks_with_mentions_sent()))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": 458,
            "date": 1_568_036_964_079_u64,
        })))
        .expect(1)
        .mount(&server)
        .await;

    let posted = client_for(&server)
        .post_comment("abc", &thanks_with_mentions())
        .await;

    assert!(posted.is_ok(), "{posted:?}");
}

#[tokio::test]
async fn a_reply_sends_its_mentions_as_tag_parts_with_its_plain_text() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v2/comment/458/reply"))
        .and(body_json(thanks_with_mentions_sent()))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .expect(1)
        .mount(&server)
        .await;

    let posted = client_for(&server)
        .post_reply("458", &thanks_with_mentions())
        .await;

    assert!(posted.is_ok(), "{posted:?}");
}

#[tokio::test]
async fn a_mention_without_identifier_goes_as_its_plain_text() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v2/task/abc/comment"))
        .and(body_json(
            json!({"comment_text": "Ping @Theo", "notify_all": false}),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": 459})))
        .expect(1)
        .mount(&server)
        .await;
    let body = CommentBody {
        text: "Ping @Theo".to_owned(),
        mentions: vec![Mention {
            mentioned: Mentioned::Unidentified,
            name: "Theo".to_owned(),
            range: 5..10,
        }],
    };

    let posted = client_for(&server).post_comment("abc", &body).await;

    assert!(posted.is_ok(), "{posted:?}");
}
