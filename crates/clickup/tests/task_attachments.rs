//! The Attachments of one Task, driven through the public client against a simulated ClickUp.

mod common;

use clickup::{Attachment, Error};
use serde_json::json;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

/// Answers only the documented request for the Task `abc`.
async fn respond_to_task_request(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/v2/task/abc"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(response)
        .mount(server)
        .await;
}

/// The Task `abc` as ClickUp sends it, with `attachments`.
fn wire_task(attachments: serde_json::Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "id": "abc",
        "name": "Calendar view: week grid",
        "attachments": attachments,
    }))
}

/// A screenshot as ClickUp sends it, with the fields this client does not read too.
fn wire_screenshot() -> serde_json::Value {
    json!({
        "id": "5c7e9c9a-1b1f-4b0e-9d5e-3f1f6f0a2b11.png",
        "date": "1765411200000",
        "title": "week-grid.png",
        "type": 1,
        "source": 1,
        "version": 0,
        "extension": "PNG",
        "thumbnail_small": "https://attachments.example/week-grid_small.png",
        "thumbnail_medium": "https://attachments.example/week-grid_medium.png",
        "thumbnail_large": "https://attachments.example/week-grid_large.png",
        "mimetype": "image/png",
        "hidden": false,
        "parent_id": "abc",
        "size": 48213,
        "deleted": false,
        "url": "https://attachments.example/week-grid.png",
    })
}

async fn attachments_of(attachments: serde_json::Value) -> Vec<Attachment> {
    let server = MockServer::start().await;
    respond_to_task_request(&server, wire_task(attachments)).await;
    client_for(&server)
        .task_attachments("abc")
        .await
        .expect("the Attachments read")
}

#[tokio::test]
async fn reads_an_attachment_with_its_large_rendition() {
    let attachments = attachments_of(json!([wire_screenshot()])).await;

    let expected = Attachment {
        id: "5c7e9c9a-1b1f-4b0e-9d5e-3f1f6f0a2b11.png".to_owned(),
        name: "week-grid.png".to_owned(),
        extension: Some("png".to_owned()),
        url: "https://attachments.example/week-grid.png".to_owned(),
        thumbnail_url: Some("https://attachments.example/week-grid_large.png".to_owned()),
    };
    assert_eq!(attachments, [expected]);
}

#[tokio::test]
async fn keeps_the_order_clickup_gives_and_leaves_deleted_attachments_out() {
    let mut deleted = wire_screenshot();
    deleted["id"] = json!("gone");
    deleted["deleted"] = json!(true);
    let spec = json!({"id": "spec", "title": "spec.pdf", "extension": "pdf", "url": "https://attachments.example/spec.pdf", "thumbnail_large": null});

    let attachments = attachments_of(json!([spec, deleted, wire_screenshot()])).await;

    let ids: Vec<&str> = attachments
        .iter()
        .map(|attachment| attachment.id.as_str())
        .collect();
    assert_eq!(ids, ["spec", "5c7e9c9a-1b1f-4b0e-9d5e-3f1f6f0a2b11.png"]);
}

#[tokio::test]
async fn previews_an_attachment_without_rendition_from_the_file_itself() {
    let attachments = attachments_of(json!([
        {"id": "a", "title": "loop.gif", "extension": "gif", "url": "https://attachments.example/loop.gif"}
    ]))
    .await;

    assert_eq!(
        attachments[0].preview_url(),
        "https://attachments.example/loop.gif"
    );
}

#[tokio::test]
async fn tells_images_from_other_files_by_their_extension() {
    let attachments = attachments_of(json!([
        {"id": "a", "title": "photo.JPEG", "extension": "jpeg", "url": "https://attachments.example/a"},
        {"id": "b", "title": "spec.pdf", "extension": "pdf", "url": "https://attachments.example/b"},
        {"id": "c", "title": "notes", "url": "https://attachments.example/c"}
    ]))
    .await;

    let images: Vec<bool> = attachments.iter().map(Attachment::is_image).collect();
    assert_eq!(images, [true, false, false]);
}

#[tokio::test]
async fn reads_a_task_without_attachments_as_having_none() {
    let server = MockServer::start().await;
    let task = ResponseTemplate::new(200).set_body_json(json!({"id": "abc", "name": "Bare"}));
    respond_to_task_request(&server, task).await;

    let attachments = client_for(&server).task_attachments("abc").await;

    assert_eq!(attachments.ok(), Some(Vec::new()));
}

#[tokio::test]
async fn fails_with_the_status_clickup_answers_for_a_task_it_does_not_have() {
    let server = MockServer::start().await;
    let failure = ResponseTemplate::new(404)
        .set_body_json(json!({"err": "Task not found, deleted", "ECODE": "ITEM_013"}));
    respond_to_task_request(&server, failure).await;

    let result = client_for(&server).task_attachments("abc").await;

    assert!(
        matches!(result, Err(Error::Api { status: 404, .. })),
        "{result:?}"
    );
}
