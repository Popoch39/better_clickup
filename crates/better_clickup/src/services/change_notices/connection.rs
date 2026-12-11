//! The connection to the stream of Change notices of one Workspace, on the tokio runtime: it
//! opens the stream, passes on what it says, and opens it again with a backoff once it drops.

use std::sync::Arc;
use std::time::{Duration, Instant};

use clickup::{ChangeNotices, ChangeNoticesError, Client};
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::mpsc::error::SendError;

use super::ChangeNoticeEvent;
use super::backoff::Backoff;

/// How long to wait before asking again a Gateway that cannot push: it would need a restart with
/// a public URL, so the fallback cycle runs meanwhile.
const PUSH_UNAVAILABLE_WAIT: Duration = Duration::from_secs(5 * 60);

/// Follows the stream of Change notices of the Workspace `workspace_id` for as long as `events`
/// has a receiver, telling it when the stream comes up, each notice, and when it drops.
pub(super) async fn follow(
    client: Arc<Client>,
    workspace_id: String,
    events: UnboundedSender<ChangeNoticeEvent>,
) {
    let mut backoff = Backoff::default();
    loop {
        let wait = match client.change_notices(&workspace_id).await {
            Ok(notices) => {
                let opened_at = Instant::now();
                if pass_on(notices, &events).await.is_err() {
                    return;
                }
                backoff.dropped(opened_at.elapsed())
            }
            Err(ChangeNoticesError::PushUnavailable) => PUSH_UNAVAILABLE_WAIT,
            Err(ChangeNoticesError::Request(_)) => backoff.failed(),
        };
        if events.is_closed() {
            return;
        }
        tokio::time::sleep(wait).await;
    }
}

/// Tells `events` that the stream is up, each of its `notices`, then that it dropped. Fails
/// once `events` has no receiver.
async fn pass_on(
    mut notices: ChangeNotices,
    events: &UnboundedSender<ChangeNoticeEvent>,
) -> Result<(), SendError<ChangeNoticeEvent>> {
    events.send(ChangeNoticeEvent::Up)?;
    while let Some(notice) = notices.next().await {
        events.send(ChangeNoticeEvent::Notice(notice))?;
    }
    events.send(ChangeNoticeEvent::Down)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use clickup::{ChangeKind, ChangeNotice};
    use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;

    const WORKSPACE_ID: &str = "1";
    const STREAM_PATH: &str = "/workspaces/1/change-notices";

    fn client_for(gateway: &MockServer) -> Arc<Client> {
        let client =
            Client::with_session_token("session-token", &gateway.uri()).expect("the client builds");
        Arc::new(client)
    }

    /// A stream that sends one notice of a change to the Task `a`, then ends.
    fn one_notice() -> ResponseTemplate {
        ResponseTemplate::new(200)
            .insert_header("Content-Type", "text/event-stream")
            .set_body_string("data: {\"kind\":\"task_changed\",\"task_id\":\"a\"}\n\n")
    }

    async fn answer_stream(gateway: &MockServer, response: ResponseTemplate) {
        Mock::given(method("GET"))
            .and(path(STREAM_PATH))
            .and(header("Authorization", "Bearer session-token"))
            .respond_with(response)
            .mount(gateway)
            .await;
    }

    /// The next `count` events, each within a few seconds.
    async fn next_events(
        events: &mut UnboundedReceiver<ChangeNoticeEvent>,
        count: usize,
    ) -> Vec<ChangeNoticeEvent> {
        let mut received = Vec::new();
        for _ in 0..count {
            let event = tokio::time::timeout(Duration::from_secs(5), events.recv())
                .await
                .expect("an event arrives")
                .expect("the stream is followed");
            received.push(event);
        }
        received
    }

    fn changed(task_id: &str) -> ChangeNoticeEvent {
        ChangeNoticeEvent::Notice(ChangeNotice {
            kind: ChangeKind::TaskChanged,
            task_id: task_id.to_owned(),
        })
    }

    #[tokio::test]
    async fn tells_the_stream_up_its_notices_and_its_drop_then_opens_it_again() {
        let gateway = MockServer::start().await;
        answer_stream(&gateway, one_notice()).await;
        let (sender, mut events) = unbounded_channel();

        let following = tokio::spawn(follow(
            client_for(&gateway),
            WORKSPACE_ID.to_owned(),
            sender,
        ));
        let received = next_events(&mut events, 4).await;
        following.abort();

        let expected = [
            ChangeNoticeEvent::Up,
            changed("a"),
            ChangeNoticeEvent::Down,
            ChangeNoticeEvent::Up,
        ];
        assert_eq!(received, expected);
    }

    #[tokio::test]
    async fn tells_nothing_while_the_gateway_cannot_push() {
        let gateway = MockServer::start().await;
        let unavailable = ResponseTemplate::new(503)
            .insert_header("Content-Type", "application/json")
            .set_body_string(r#"{"err":"Push is unavailable","ECODE":"GATEWAY_PUSH_UNAVAILABLE"}"#);
        answer_stream(&gateway, unavailable).await;
        let (sender, mut events) = unbounded_channel();

        let following = tokio::spawn(follow(
            client_for(&gateway),
            WORKSPACE_ID.to_owned(),
            sender,
        ));
        let received = tokio::time::timeout(Duration::from_millis(1500), events.recv()).await;
        following.abort();

        assert!(received.is_err(), "{received:?}");
        let requests = gateway.received_requests().await.unwrap_or_default();
        assert_eq!(requests.len(), 1);
    }

    #[tokio::test]
    async fn stops_once_nobody_listens() {
        let gateway = MockServer::start().await;
        answer_stream(&gateway, one_notice()).await;
        let (sender, events) = unbounded_channel();
        drop(events);

        let following = follow(client_for(&gateway), WORKSPACE_ID.to_owned(), sender);

        tokio::time::timeout(Duration::from_secs(5), following)
            .await
            .expect("it stops");
    }
}
