//! Restoring at launch the Session of the credential kept from an earlier launch, without going
//! through the sign-in screen.

use std::sync::Arc;

use clickup::{AuthorizedUser, Client};

use super::refusal::ends_session;
use super::sign_in::SignInError;
use crate::services::{CredentialStore, load_credential, remove_credential};

/// Restores the Session of the credential `store` keeps, by fetching its Authorized User from
/// ClickUp. Runs on the tokio runtime.
///
/// `base_url` replaces the public ClickUp API root, for a simulated server. Nothing is restored
/// when no credential is kept, or when the keyring cannot be read. A credential ClickUp refuses is
/// removed from `store`; one that could not be checked, such as when ClickUp cannot be reached,
/// is kept for the next launch.
pub async fn restore(
    store: Arc<dyn CredentialStore>,
    base_url: Option<String>,
) -> Result<Option<(AuthorizedUser, Client)>, SignInError> {
    let Some(credential) = load_credential(Arc::clone(&store)).await else {
        return Ok(None);
    };
    let client = Client::with_authorization(&credential, base_url.as_deref())?;
    match client.authorized_user().await {
        Ok(user) => Ok(Some((user, client))),
        Err(error) if ends_session(&error) => {
            remove_credential(store).await;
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

    const CREDENTIAL: &str = "pk_81234_TESTPERSONALTOKEN";

    /// ClickUp answers `response` to the Authorized User asked with [`CREDENTIAL`].
    async fn answer_authorized_user(clickup: &MockServer, response: ResponseTemplate) {
        Mock::given(method("GET"))
            .and(path("/v2/user"))
            .and(header("Authorization", CREDENTIAL))
            .respond_with(response)
            .expect(1)
            .mount(clickup)
            .await;
    }

    fn json(status: u16, body: &str) -> ResponseTemplate {
        ResponseTemplate::new(status).set_body_raw(body.to_owned(), "application/json")
    }

    fn john_doe() -> ResponseTemplate {
        json(200, r#"{"user": {"id": 123, "username": "John Doe"}}"#)
    }

    fn refusal() -> ResponseTemplate {
        json(401, r#"{"err": "Token invalid", "ECODE": "OAUTH_025"}"#)
    }

    /// The URL of a local port nothing listens on.
    fn unreachable_url() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a local port is free");
        let address = listener.local_addr().expect("the listener has an address");
        format!("http://{address}")
    }

    #[tokio::test]
    async fn restores_the_session_of_the_stored_credential() {
        let clickup = MockServer::start().await;
        answer_authorized_user(&clickup, john_doe()).await;
        let store = MemoryStore::holding(Some(CREDENTIAL));

        let restored = restore(store, Some(clickup.uri())).await;

        let username = restored.ok().flatten().map(|(user, _)| user.username);
        assert_eq!(username.as_deref(), Some("John Doe"));
    }

    #[tokio::test]
    async fn the_restored_session_reaches_clickup_with_the_stored_credential() {
        let clickup = MockServer::start().await;
        answer_authorized_user(&clickup, john_doe()).await;
        let teams = r#"{"teams": [{"id": "9001", "name": "Acme"}]}"#;
        Mock::given(method("GET"))
            .and(path("/v2/team"))
            .and(header("Authorization", CREDENTIAL))
            .respond_with(json(200, teams))
            .mount(&clickup)
            .await;
        let store = MemoryStore::holding(Some(CREDENTIAL));
        let (_, client) = restore(store, Some(clickup.uri()))
            .await
            .ok()
            .flatten()
            .expect("the Session is restored");

        let workspaces = client.workspaces().await;

        assert_eq!(workspaces.map(|workspaces| workspaces.len()).ok(), Some(1));
    }

    #[tokio::test]
    async fn restores_nothing_without_a_stored_credential() {
        let clickup = MockServer::start().await;
        let store = MemoryStore::holding(None);

        let restored = restore(store, Some(clickup.uri())).await;

        assert!(matches!(restored, Ok(None)));
    }

    #[tokio::test]
    async fn restores_nothing_from_an_unavailable_keyring() {
        let clickup = MockServer::start().await;

        let restored = restore(MemoryStore::unavailable(), Some(clickup.uri())).await;

        assert!(matches!(restored, Ok(None)));
    }

    #[tokio::test]
    async fn a_stored_credential_clickup_refuses_ends_the_session() {
        let clickup = MockServer::start().await;
        answer_authorized_user(&clickup, refusal()).await;
        let store = MemoryStore::holding(Some(CREDENTIAL));

        let restored = restore(store, Some(clickup.uri())).await;

        assert!(matches!(restored, Err(SignInError::SessionEnded)));
    }

    #[tokio::test]
    async fn a_stored_credential_clickup_refuses_is_removed() {
        let clickup = MockServer::start().await;
        answer_authorized_user(&clickup, refusal()).await;
        let store = MemoryStore::holding(Some(CREDENTIAL));

        let _ = restore(store.clone(), Some(clickup.uri())).await;

        assert_eq!(store.credential(), None);
    }

    #[tokio::test]
    async fn an_unreachable_clickup_keeps_the_stored_credential() {
        let store = MemoryStore::holding(Some(CREDENTIAL));

        let restored = restore(store.clone(), Some(unreachable_url())).await;

        assert!(matches!(
            restored,
            Err(SignInError::Clickup(Error::Transport(_)))
        ));
        assert_eq!(store.credential().as_deref(), Some(CREDENTIAL));
    }
}
