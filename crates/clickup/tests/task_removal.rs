//! Archiving and deleting a Task, driven through the public client against a simulated ClickUp.

mod common;

use clickup::Error;
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

#[tokio::test]
async fn archives_the_task() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/v2/task/abc"))
        .and(header("Authorization", AUTHORIZATION))
        .and(body_json(json!({"archived": true})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "abc",
            "name": "Write the release notes",
            "status": {"status": "to do", "color": "#87909e", "type": "open", "orderindex": 0},
            "orderindex": "1.00000",
            "archived": true,
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = client_for(&server).archive_task("abc").await;

    assert!(result.is_ok(), "{result:?}");
}

#[tokio::test]
async fn fails_as_an_api_error_when_clickup_refuses_to_archive_the_task() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/v2/task/abc"))
        .respond_with(
            ResponseTemplate::new(403)
                .set_body_json(json!({"err": "Not authorized", "ECODE": "ACCESS_083"})),
        )
        .mount(&server)
        .await;

    let result = client_for(&server).archive_task("abc").await;

    assert!(
        matches!(result, Err(Error::Api { status: 403, .. })),
        "{result:?}"
    );
}

#[tokio::test]
async fn deletes_the_task() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/v2/task/abc"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;

    let result = client_for(&server).delete_task("abc").await;

    assert!(result.is_ok(), "{result:?}");
}

#[tokio::test]
async fn fails_as_an_api_error_when_clickup_refuses_to_delete_the_task() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/v2/task/abc"))
        .respond_with(
            ResponseTemplate::new(403)
                .set_body_json(json!({"err": "Not authorized", "ECODE": "ACCESS_083"})),
        )
        .mount(&server)
        .await;

    let result = client_for(&server).delete_task("abc").await;

    assert!(
        matches!(result, Err(Error::Api { status: 403, .. })),
        "{result:?}"
    );
}
