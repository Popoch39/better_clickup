//! Restoring at launch the Session of the Session Token kept from an earlier launch, without
//! going through the sign-in screen.

use std::sync::Arc;

use clickup::{AuthorizedUser, Client};

use super::refusal::ends_session;
use super::sign_in::SignInError;
use crate::services::{SessionTokenStore, load_session_token, remove_session_token};

/// Restores the Session of the Session Token `store` keeps, by fetching its Authorized User from
/// the Gateway at `gateway_url`. Runs on the tokio runtime.
///
/// Nothing is restored when no Session Token is kept, or when the keyring cannot be read. A
/// Session Token the Gateway refuses is removed from `store`; one that could not be checked,
/// such as when the Gateway cannot be reached, is kept for the next launch.
pub async fn restore(
    store: Arc<dyn SessionTokenStore>,
    gateway_url: String,
) -> Result<Option<(AuthorizedUser, Client)>, SignInError> {
    let Some(session_token) = load_session_token(Arc::clone(&store)).await else {
        return Ok(None);
    };
    let client = Client::with_session_token(&session_token, &gateway_url)?;
    match client.authorized_user().await {
        Ok(user) => Ok(Some((user, client))),
        Err(error) if ends_session(&error) => {
            remove_session_token(store).await;
            Err(SignInError::SessionEnded)
        }
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use clickup::Error;

    use super::*;
    use crate::services::MemoryStore;

    const SESSION_TOKEN: &str = "4f0c-session-token";

    /// The Gateway answers `response` to the Authorized User asked with [`SESSION_TOKEN`].
    async fn answer_authorized_user(gateway: &MockServer, response: ResponseTemplate) {
        Mock::given(method("GET"))
            .and(path("/v2/user"))
            .and(header("Authorization", format!("Bearer {SESSION_TOKEN}")))
            .respond_with(response)
            .expect(1)
            .mount(gateway)
            .await;
    }

    fn json(status: u16, body: &str) -> ResponseTemplate {
        ResponseTemplate::new(status).set_body_raw(body.to_owned(), "application/json")
    }

    fn john_doe() -> ResponseTemplate {
        json(200, r#"{"user": {"id": 123, "username": "John Doe"}}"#)
    }

    fn refusal() -> ResponseTemplate {
        json(
            401,
            r#"{"err": "Not signed in to the Gateway", "ECODE": "GATEWAY_UNAUTHORIZED"}"#,
        )
    }

    /// The URL of a local port nothing listens on.
    fn unreachable_url() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a local port is free");
        let address = listener.local_addr().expect("the listener has an address");
        format!("http://{address}")
    }

    #[tokio::test]
    async fn restores_the_session_of_the_stored_session_token() {
        let gateway = MockServer::start().await;
        answer_authorized_user(&gateway, john_doe()).await;
        let store = MemoryStore::holding(Some(SESSION_TOKEN));

        let restored = restore(store, gateway.uri()).await;

        let username = restored.ok().flatten().map(|(user, _)| user.username);
        assert_eq!(username.as_deref(), Some("John Doe"));
    }

    #[tokio::test]
    async fn the_restored_session_reaches_the_gateway_with_the_stored_session_token() {
        let gateway = MockServer::start().await;
        answer_authorized_user(&gateway, john_doe()).await;
        let teams = r#"{"teams": [{"id": "9001", "name": "Acme"}]}"#;
        Mock::given(method("GET"))
            .and(path("/v2/team"))
            .and(header("Authorization", format!("Bearer {SESSION_TOKEN}")))
            .respond_with(json(200, teams))
            .mount(&gateway)
            .await;
        let store = MemoryStore::holding(Some(SESSION_TOKEN));
        let (_, client) = restore(store, gateway.uri())
            .await
            .ok()
            .flatten()
            .expect("the Session is restored");

        let workspaces = client.workspaces().await;

        assert_eq!(workspaces.map(|workspaces| workspaces.len()).ok(), Some(1));
    }

    #[tokio::test]
    async fn restores_nothing_without_a_stored_session_token() {
        let gateway = MockServer::start().await;
        let store = MemoryStore::holding(None);

        let restored = restore(store, gateway.uri()).await;

        assert!(matches!(restored, Ok(None)));
    }

    #[tokio::test]
    async fn restores_nothing_from_an_unavailable_keyring() {
        let gateway = MockServer::start().await;

        let restored = restore(MemoryStore::unavailable(), gateway.uri()).await;

        assert!(matches!(restored, Ok(None)));
    }

    #[tokio::test]
    async fn a_stored_session_token_the_gateway_refuses_ends_the_session() {
        let gateway = MockServer::start().await;
        answer_authorized_user(&gateway, refusal()).await;
        let store = MemoryStore::holding(Some(SESSION_TOKEN));

        let restored = restore(store, gateway.uri()).await;

        assert!(matches!(restored, Err(SignInError::SessionEnded)));
    }

    #[tokio::test]
    async fn a_stored_session_token_the_gateway_refuses_is_removed() {
        let gateway = MockServer::start().await;
        answer_authorized_user(&gateway, refusal()).await;
        let store = MemoryStore::holding(Some(SESSION_TOKEN));

        let _ = restore(store.clone(), gateway.uri()).await;

        assert_eq!(store.session_token(), None);
    }

    #[tokio::test]
    async fn an_unreachable_gateway_keeps_the_stored_session_token() {
        let store = MemoryStore::holding(Some(SESSION_TOKEN));

        let restored = restore(store.clone(), unreachable_url()).await;

        assert!(matches!(
            restored,
            Err(SignInError::Clickup(Error::Transport(_)))
        ));
        assert_eq!(store.session_token().as_deref(), Some(SESSION_TOKEN));
    }
}
