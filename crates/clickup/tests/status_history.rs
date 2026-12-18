//! The Status history of a Task, driven through the public client against a simulated ClickUp.

mod common;

use std::time::{Duration, SystemTime};

use clickup::{Error, StatusVisit};
use serde_json::{Value, json};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

/// The instant `minutes` minutes into the day the tests take place.
fn at(minutes: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_millis(1_765_000_000_000 + minutes * 60_000)
}

/// A Status the Task reached `minutes` minutes into the day, as ClickUp sends it.
fn wire_status(name: &str, color: &str, minutes: u64) -> Value {
    json!({
        "status": name,
        "color": color,
        "type": "custom",
        "orderindex": 0,
        "total_time": {"by_minute": 5, "since": (1_765_000_000_000 + minutes * 60_000).to_string()},
    })
}

fn visit(status: &str, color: &str, minutes: u64) -> StatusVisit {
    StatusVisit {
        status: status.to_owned(),
        color: Some(color.to_owned()),
        since: at(minutes),
    }
}

/// The Status history of the Task `abc`, ClickUp answering `response`.
async fn history(response: ResponseTemplate) -> Result<Vec<StatusVisit>, Error> {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/task/abc/time_in_status"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(response)
        .expect(1)
        .mount(&server)
        .await;
    client_for(&server).status_history("abc").await
}

fn ok(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

#[tokio::test]
async fn lists_the_statuses_the_task_went_through_oldest_first() {
    let body = json!({
        "current_status": {"status": "in progress", "color": "#a875ff", "total_time": {"by_minute": 3, "since": (1_765_000_000_000_u64 + 20 * 60_000).to_string()}},
        "status_history": [
            wire_status("in progress", "#a875ff", 20),
            wire_status("open", "#87909e", 0),
        ],
    });

    let visits = history(ok(body)).await;

    assert_eq!(
        visits.ok(),
        Some(vec![
            visit("open", "#87909e", 0),
            visit("in progress", "#a875ff", 20)
        ])
    );
}

#[tokio::test]
async fn a_task_back_at_a_status_it_left_reached_it_again_when_it_last_did() {
    let body = json!({
        "current_status": {"status": "open", "color": "#87909e", "total_time": {"by_minute": 1, "since": (1_765_000_000_000_u64 + 40 * 60_000).to_string()}},
        "status_history": [
            wire_status("open", "#87909e", 0),
            wire_status("in progress", "#a875ff", 20),
        ],
    });

    let visits = history(ok(body)).await;

    assert_eq!(
        visits.ok(),
        Some(vec![
            visit("open", "#87909e", 0),
            visit("in progress", "#a875ff", 20),
            visit("open", "#87909e", 40),
        ])
    );
}

#[tokio::test]
async fn a_status_without_a_date_that_reads_is_left_out() {
    let body = json!({
        "status_history": [
            wire_status("open", "#87909e", 0),
            {"status": "review", "color": "#ff0000", "total_time": {"by_minute": 0, "since": null}},
        ],
    });

    let visits = history(ok(body)).await;

    assert_eq!(visits.ok(), Some(vec![visit("open", "#87909e", 0)]));
}

#[tokio::test]
async fn fails_as_an_api_error_when_the_workspace_records_no_time_in_status() {
    let refusal = ResponseTemplate::new(400).set_body_json(
        json!({"err": "Time in Status ClickApp is not enabled", "ECODE": "TIS_001"}),
    );

    let visits = history(refusal).await;

    assert!(matches!(visits, Err(Error::Api { .. })), "{visits:?}");
}
