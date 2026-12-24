//! Attaching a file to a Task, driven through the public client against a simulated ClickUp.

mod common;

use clickup::{Attachment, Error, NewAttachment};
use serde_json::json;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

/// Answers only the documented request to attach a file to the Task `abc`.
async fn respond_to_attach_request(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("POST"))
        .and(path("/v2/task/abc/attachment"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(response)
        .mount(server)
        .await;
}

/// The answer ClickUp documents for a file attached.
fn attached() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "id": "ac434d4e.png",
        "version": 0,
        "date": 1_569_988_578_766_u64,
        "title": "capture.png",
        "extension": "png",
        "thumbnail_small": "https://attachments.example/capture_small.png",
        "thumbnail_large": "https://attachments.example/capture_large.png",
        "url": "https://attachments.example/capture.png",
    }))
}

fn file(name: &str) -> NewAttachment {
    NewAttachment {
        name: name.to_owned(),
        content: b"the bytes".to_vec(),
    }
}

/// The body of the request that attaches the file `name`.
async fn sent_body(name: &str) -> String {
    let server = MockServer::start().await;
    respond_to_attach_request(&server, attached()).await;
    client_for(&server)
        .attach_file("abc", file(name))
        .await
        .expect("the file is attached");
    let requests = server.received_requests().await.expect("requests are kept");
    String::from_utf8(requests[0].body.clone()).expect("the body is text")
}

#[tokio::test]
async fn returns_the_attachment_clickup_made_of_the_file() {
    let server = MockServer::start().await;
    respond_to_attach_request(&server, attached()).await;

    let attachment = client_for(&server)
        .attach_file("abc", file("capture.png"))
        .await;

    let expected = Attachment {
        id: "ac434d4e.png".to_owned(),
        name: "capture.png".to_owned(),
        extension: Some("png".to_owned()),
        url: "https://attachments.example/capture.png".to_owned(),
        thumbnail_url: Some("https://attachments.example/capture_large.png".to_owned()),
    };
    assert_eq!(attachment.ok(), Some(expected));
}

#[tokio::test]
async fn sends_the_bytes_of_the_file_with_its_type() {
    let body = sent_body("capture.png").await;

    assert!(
        body.contains("Content-Type: image/png\r\n\r\nthe bytes\r\n"),
        "{body}"
    );
}

#[tokio::test]
async fn sends_the_name_of_the_file_as_it_is() {
    let body = sent_body("Écran d'été 1.png").await;

    assert!(
        body.contains("name=\"attachment\"; filename=\"Écran d'été 1.png\""),
        "{body}"
    );
}

#[tokio::test]
async fn fails_with_the_status_clickup_answers_when_it_refuses_the_file() {
    let server = MockServer::start().await;
    let refusal = ResponseTemplate::new(400)
        .set_body_json(json!({"err": "Storage limit reached", "ECODE": "GBUSED_005"}));
    respond_to_attach_request(&server, refusal).await;

    let result = client_for(&server)
        .attach_file("abc", file("capture.png"))
        .await;

    assert!(
        matches!(result, Err(Error::Api { status: 400, .. })),
        "{result:?}"
    );
}
