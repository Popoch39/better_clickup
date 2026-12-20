//! The Comments of a Task, driven through the public client against a simulated ClickUp.

mod common;

use std::time::{Duration, SystemTime};

use clickup::{Attachment, Comment, Error, User};
use serde_json::json;
use wiremock::matchers::{header, method, path, query_param, query_param_is_missing};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

/// Answers only the documented request for the newest Comments of Task `abc`.
async fn respond_to_newest_comments_request(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/v2/task/abc/comment"))
        .and(query_param_is_missing("start"))
        .and(query_param_is_missing("start_id"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(response)
        .mount(server)
        .await;
}

fn ok(body: serde_json::Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

/// The instant `millis` milliseconds after the Unix epoch.
fn at_millis(millis: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_millis(millis)
}

/// Answers only the documented request for the Comments of Task `abc` older than the one
/// written at `start` with the id `start_id`.
async fn respond_to_older_comments_request(
    server: &MockServer,
    start: &str,
    start_id: &str,
    response: ResponseTemplate,
) {
    Mock::given(method("GET"))
        .and(path("/v2/task/abc/comment"))
        .and(query_param("start", start))
        .and(query_param("start_id", start_id))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(response)
        .expect(1)
        .mount(server)
        .await;
}

/// The Comment numbered `number` as ClickUp sends it: Comments with greater numbers are newer.
fn wire_comment(number: u64) -> serde_json::Value {
    json!({
        "id": format!("c{number}"),
        "comment_text": format!("Comment {number}"),
        "user": maya(),
        "date": (1_765_000_000_000 + number * 60_000).to_string(),
        "reply_count": "0",
    })
}

/// A page of the Comments numbered from `newest` down to `oldest`, newest first, as ClickUp
/// lists them.
fn page(newest: u64, oldest: u64) -> serde_json::Value {
    json!({"comments": (oldest..=newest).rev().map(wire_comment).collect::<Vec<_>>()})
}

fn ids(comments: &[Comment]) -> Vec<&str> {
    comments.iter().map(|comment| comment.id.as_str()).collect()
}

fn maya() -> serde_json::Value {
    json!({
        "id": 183,
        "username": "Maya Chen",
        "email": "maya@example.com",
        "color": "#ffe1d3",
        "initials": "MC",
        "profilePicture": "https://attachments.clickup.com/profilePictures/183.jpg",
    })
}

#[tokio::test]
async fn returns_the_comments_oldest_first_with_author_date_text_and_reply_count() {
    let server = MockServer::start().await;
    // ClickUp lists the newest Comment first.
    let comments = json!({"comments": [
        {
            "id": "90160002",
            "comment": [{"text": "On it. Banner lands today."}],
            "comment_text": "On it. Banner lands today.",
            "user": maya(),
            "date": "1765411200000",
            "reply_count": "2",
        },
        {
            "id": "90160001",
            "comment_text": "Replay works on my side.",
            "user": {"id": 7, "username": "Theo Martin", "color": null, "initials": "TM", "profilePicture": null},
            "date": "1765404000000",
            "reply_count": "0",
        },
    ]});
    respond_to_newest_comments_request(&server, ok(comments)).await;

    let comments = client_for(&server).task_comments("abc").await;

    let expected = vec![
        Comment {
            id: "90160001".to_owned(),
            author: User {
                id: "7".to_owned(),
                username: "Theo Martin".to_owned(),
                initials: Some("TM".to_owned()),
                color: None,
                avatar_url: None,
            },
            date: Some(at_millis(1_765_404_000_000)),
            text: "Replay works on my side.".to_owned(),
            reply_count: 0,
            mentions: Vec::new(),
            assignment: None,
            images: Vec::new(),
        },
        Comment {
            id: "90160002".to_owned(),
            author: User {
                id: "183".to_owned(),
                username: "Maya Chen".to_owned(),
                initials: Some("MC".to_owned()),
                color: Some("#ffe1d3".to_owned()),
                avatar_url: Some(
                    "https://attachments.clickup.com/profilePictures/183.jpg".to_owned(),
                ),
            },
            date: Some(at_millis(1_765_411_200_000)),
            text: "On it. Banner lands today.".to_owned(),
            reply_count: 2,
            mentions: Vec::new(),
            assignment: None,
            images: Vec::new(),
        },
    ];
    assert_eq!(comments.ok(), Some(expected));
}

#[tokio::test]
async fn follows_the_oldest_comment_of_each_full_page_until_a_page_has_fewer_than_25() {
    let server = MockServer::start().await;
    respond_to_newest_comments_request(&server, ok(page(60, 36))).await;
    let c36_date = (1_765_000_000_000_u64 + 36 * 60_000).to_string();
    respond_to_older_comments_request(&server, &c36_date, "c36", ok(page(35, 11))).await;
    let c11_date = (1_765_000_000_000_u64 + 11 * 60_000).to_string();
    respond_to_older_comments_request(&server, &c11_date, "c11", ok(page(10, 1))).await;

    let comments = client_for(&server)
        .task_comments("abc")
        .await
        .expect("the Comments load");

    let expected: Vec<String> = (1..=60).map(|number| format!("c{number}")).collect();
    assert_eq!(ids(&comments), expected);
}

#[tokio::test]
async fn stops_after_a_full_page_followed_by_an_empty_one() {
    let server = MockServer::start().await;
    respond_to_newest_comments_request(&server, ok(page(25, 1))).await;
    let c1_date = (1_765_000_000_000_u64 + 60_000).to_string();
    respond_to_older_comments_request(&server, &c1_date, "c1", ok(json!({"comments": []}))).await;

    let comments = client_for(&server)
        .task_comments("abc")
        .await
        .expect("the Comments load");

    assert_eq!(comments.len(), 25);
}

#[tokio::test]
async fn lists_each_comment_once_and_stops_when_an_older_page_brings_nothing_new() {
    let server = MockServer::start().await;
    respond_to_newest_comments_request(&server, ok(page(25, 1))).await;
    // A ClickUp that ignores where to start answers the same page again.
    let c1_date = (1_765_000_000_000_u64 + 60_000).to_string();
    respond_to_older_comments_request(&server, &c1_date, "c1", ok(page(25, 1))).await;

    let comments = client_for(&server)
        .task_comments("abc")
        .await
        .expect("the Comments load");

    let expected: Vec<String> = (1..=25).map(|number| format!("c{number}")).collect();
    assert_eq!(ids(&comments), expected);
}

#[tokio::test]
async fn reads_the_reply_count_given_as_a_string_or_a_number_and_none_as_no_reply() {
    let server = MockServer::start().await;
    let comment = |id: &str, reply_count: serde_json::Value| json!({"id": id, "comment_text": "Hi", "user": maya(), "date": "1765411200000", "reply_count": reply_count});
    let comments = json!({"comments": [
        comment("4", json!("3")),
        comment("3", json!(5)),
        comment("2", json!(null)),
        {"id": "1", "comment_text": "Hi", "user": maya(), "date": "1765411200000"},
    ]});
    respond_to_newest_comments_request(&server, ok(comments)).await;

    let comments = client_for(&server)
        .task_comments("abc")
        .await
        .expect("the Comments load");

    let reply_counts: Vec<u32> = comments.iter().map(|comment| comment.reply_count).collect();
    assert_eq!(reply_counts, [0, 0, 5, 3]);
}

#[tokio::test]
async fn tolerates_numeric_ids_missing_fields_nulls_and_unknown_fields() {
    let server = MockServer::start().await;
    let comments = json!({"comments": [{
        "id": 90_160_001,
        "comment_text": null,
        "user": {"id": 7, "username": "Theo Martin", "extra": true},
        "date": null,
        "reply_count": "1",
        "resolved": false,
        "reactions": [],
    }]});
    respond_to_newest_comments_request(&server, ok(comments)).await;

    let comments = client_for(&server)
        .task_comments("abc")
        .await
        .expect("the Comments load");

    let expected = Comment {
        id: "90160001".to_owned(),
        author: User {
            id: "7".to_owned(),
            username: "Theo Martin".to_owned(),
            initials: None,
            color: None,
            avatar_url: None,
        },
        date: None,
        text: String::new(),
        reply_count: 1,
        mentions: Vec::new(),
        assignment: None,
        images: Vec::new(),
    };
    assert_eq!(comments, [expected]);
}

#[tokio::test]
async fn returns_no_comment_for_a_task_nobody_commented() {
    let server = MockServer::start().await;
    respond_to_newest_comments_request(&server, ok(json!({"comments": []}))).await;

    let comments = client_for(&server).task_comments("abc").await;

    assert_eq!(comments.ok(), Some(Vec::new()));
}

#[tokio::test]
async fn fails_as_unauthorized_when_clickup_no_longer_accepts_the_token() {
    let server = MockServer::start().await;
    let failure = ResponseTemplate::new(401)
        .set_body_json(json!({"err": "Token invalid", "ECODE": "OAUTH_025"}));
    respond_to_newest_comments_request(&server, failure).await;

    let result = client_for(&server).task_comments("abc").await;

    assert!(matches!(result, Err(Error::Unauthorized)), "{result:?}");
}

#[tokio::test]
async fn fails_as_rate_limited_when_an_older_page_hits_the_limit() {
    let server = MockServer::start().await;
    respond_to_newest_comments_request(&server, ok(page(25, 1))).await;
    let c1_date = (1_765_000_000_000_u64 + 60_000).to_string();
    let failure = ResponseTemplate::new(429).insert_header("X-RateLimit-Reset", "1765387200");
    respond_to_older_comments_request(&server, &c1_date, "c1", failure).await;

    let result = client_for(&server).task_comments("abc").await;

    let expected_reset = SystemTime::UNIX_EPOCH + Duration::from_secs(1_765_387_200);
    assert!(
        matches!(result, Err(Error::RateLimited { reset_at: Some(at) }) if at == expected_reset),
        "{result:?}"
    );
}

#[tokio::test]
async fn reads_only_the_newest_page_oldest_first_when_asked_for_the_newest_comments() {
    let server = MockServer::start().await;
    respond_to_newest_comments_request(&server, ok(page(60, 36))).await;

    let newest = client_for(&server)
        .newest_comments("abc")
        .await
        .expect("the Comments load");

    let requests = server
        .received_requests()
        .await
        .expect("requests are recorded");
    assert_eq!(requests.len(), 1);
    let expected: Vec<String> = (36..=60).map(|number| format!("c{number}")).collect();
    assert_eq!(ids(&newest.comments), expected);
}

#[tokio::test]
async fn tells_no_older_comments_when_the_newest_page_is_not_full() {
    let server = MockServer::start().await;
    respond_to_newest_comments_request(&server, ok(page(24, 1))).await;

    let newest = client_for(&server)
        .newest_comments("abc")
        .await
        .expect("the Comments load");

    assert_eq!(newest.older, None);
}

#[tokio::test]
async fn reads_the_older_comments_from_where_the_full_newest_page_ends() {
    let server = MockServer::start().await;
    respond_to_newest_comments_request(&server, ok(page(60, 36))).await;
    let c36_date = (1_765_000_000_000_u64 + 36 * 60_000).to_string();
    respond_to_older_comments_request(&server, &c36_date, "c36", ok(page(35, 11))).await;
    let c11_date = (1_765_000_000_000_u64 + 11 * 60_000).to_string();
    respond_to_older_comments_request(&server, &c11_date, "c11", ok(page(10, 1))).await;
    let client = client_for(&server);
    let newest = client
        .newest_comments("abc")
        .await
        .expect("the newest Comments load");
    let from = newest.older.expect("a full page has older Comments");

    let older = client
        .older_comments("abc", &from)
        .await
        .expect("the older Comments load");

    let expected: Vec<String> = (1..=35).map(|number| format!("c{number}")).collect();
    assert_eq!(ids(&older), expected);
}

#[tokio::test]
async fn reads_the_images_laid_in_a_comment_and_leaves_their_names_out_of_its_text() {
    let server = MockServer::start().await;
    let comments = json!({"comments": [{
        "id": "1",
        "comment": [
            {"text": "Here is the bug "},
            {"type": "image", "text": "shot.png", "image": {
                "id": "img-1",
                "name": "shot.png",
                "extension": "image/png",
                "url": "https://attachments.example/shot.png",
                "thumbnail_large": "https://attachments.example/shot_large.png",
            }},
            {"type": "attachment", "text": "spec.pdf", "attachment": {
                "id": "file-1",
                "title": "spec.pdf",
                "extension": "pdf",
                "url": "https://attachments.example/spec.pdf",
            }},
            {"text": "\n"},
        ],
        "comment_text": "Here is the bug shot.pngspec.pdf\n",
        "user": maya(),
        "date": "1765411200000",
    }]});
    respond_to_newest_comments_request(&server, ok(comments)).await;

    let comments = client_for(&server)
        .task_comments("abc")
        .await
        .expect("the Comments load");

    let shot = Attachment {
        id: "img-1".to_owned(),
        name: "shot.png".to_owned(),
        extension: Some("png".to_owned()),
        url: "https://attachments.example/shot.png".to_owned(),
        thumbnail_url: Some("https://attachments.example/shot_large.png".to_owned()),
    };
    assert_eq!(
        (comments[0].text.as_str(), comments[0].images.clone()),
        ("Here is the bug spec.pdf", vec![shot])
    );
}

#[tokio::test]
async fn drops_the_line_breaks_clickup_ends_the_text_with() {
    let server = MockServer::start().await;
    let comments = json!({"comments": [
        {"id": "1", "comment_text": "First line\nSecond line\n", "user": maya(), "date": "1765411200000"},
    ]});
    respond_to_newest_comments_request(&server, ok(comments)).await;

    let comments = client_for(&server)
        .task_comments("abc")
        .await
        .expect("the Comments load");

    assert_eq!(comments[0].text, "First line\nSecond line");
}
