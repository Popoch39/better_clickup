//! The client: one operation per ClickUp endpoint.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures::stream::{self, StreamExt as _};
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue};
use reqwest::{Response, StatusCode};
use serde::de::DeserializeOwned;

use crate::error::Error;
use crate::model::{
    AuthorizedUser, Folder, List, Space, SpaceContent, Workspace, WorkspaceOverview,
};
use crate::wire;

pub(crate) const DEFAULT_BASE_URL: &str = "https://api.clickup.com/api";
/// The `ECODE` of the HTTP 400 ClickUp answers when the `Authorization` header is missing or empty.
const MISSING_AUTHORIZATION_ECODE: &str = "OAUTH_017";
const RATE_LIMIT_RESET_HEADER: &str = "x-ratelimit-reset";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// How many Spaces requests the overview keeps in flight at once, so that many Workspaces do
/// not turn into a burst that ClickUp rate limits.
const MAX_CONCURRENT_SPACES_REQUESTS: usize = 4;

/// A ClickUp API v2 client acting with one credential: an Access Token or a Personal API Token.
pub struct Client {
    http: reqwest::Client,
    base_url: String,
    authorization: HeaderValue,
}

impl Client {
    /// Builds a client that acts with an Access Token, sent as a `Bearer` `Authorization` value.
    ///
    /// `base_url` replaces the public ClickUp API root, for a simulated server.
    ///
    /// # Errors
    ///
    /// [`Error::Unauthorized`] when the Access Token cannot be sent as a header value, since
    /// ClickUp could never accept it. [`Error::Transport`] when the HTTP stack cannot be set up.
    pub fn with_access_token(access_token: &str, base_url: Option<&str>) -> Result<Self, Error> {
        Self::new(&format!("Bearer {access_token}"), base_url)
    }

    /// Builds a client that acts with a Personal API Token, sent as the raw `Authorization`
    /// value.
    ///
    /// `base_url` replaces the public ClickUp API root, for a simulated server.
    ///
    /// # Errors
    ///
    /// [`Error::Unauthorized`] when the token cannot be sent as a header value, since ClickUp
    /// could never accept it. [`Error::Transport`] when the HTTP stack cannot be set up.
    pub fn with_personal_api_token(token: &str, base_url: Option<&str>) -> Result<Self, Error> {
        Self::new(token, base_url)
    }

    fn new(authorization: &str, base_url: Option<&str>) -> Result<Self, Error> {
        let mut authorization =
            HeaderValue::from_str(authorization).map_err(|_| Error::Unauthorized)?;
        // Keeps the credential out of the debug output of requests and headers.
        authorization.set_sensitive(true);
        Ok(Self {
            http: http_client()?,
            base_url: base_url.unwrap_or(DEFAULT_BASE_URL).to_owned(),
            authorization,
        })
    }

    /// Fetches the Authorized User, which is also how a credential is validated.
    ///
    /// # Errors
    ///
    /// Any [`Error`]: this operation has no failure of its own.
    pub async fn authorized_user(&self) -> Result<AuthorizedUser, Error> {
        let envelope: wire::UserEnvelope = self.get("/v2/user").await?;
        Ok(envelope.user.into())
    }

    /// Lists the Workspaces the Authorized User can access, in the order ClickUp returns them.
    ///
    /// # Errors
    ///
    /// Any [`Error`]: this operation has no failure of its own.
    pub async fn workspaces(&self) -> Result<Vec<Workspace>, Error> {
        let envelope: wire::TeamsEnvelope = self.get("/v2/team").await?;
        Ok(envelope.teams.into_iter().map(Workspace::from).collect())
    }

    /// Lists the non-archived Spaces of a Workspace, in the order ClickUp returns them.
    ///
    /// # Errors
    ///
    /// Any [`Error`]: this operation has no failure of its own.
    pub async fn spaces(&self, workspace_id: &str) -> Result<Vec<Space>, Error> {
        let path = format!("/v2/team/{workspace_id}/space?archived=false");
        let envelope: wire::SpacesEnvelope = self.get(&path).await?;
        Ok(envelope.spaces.into_iter().map(Space::from).collect())
    }

    /// Loads the overview: every Workspace, in the order ClickUp returns them, with its
    /// non-archived Spaces. The Spaces of a few Workspaces are fetched at a time.
    ///
    /// # Errors
    ///
    /// Any [`Error`] that prevented listing the Workspaces. A failure to list the Spaces of one
    /// Workspace does not fail the operation: it is carried by the entry of that Workspace.
    pub async fn overview(&self) -> Result<Vec<WorkspaceOverview>, Error> {
        let workspaces = self.workspaces().await?;
        let loads = stream::iter(workspaces).map(|workspace| async move {
            let spaces = self.spaces(&workspace.id).await;
            WorkspaceOverview { workspace, spaces }
        });
        // `buffered` yields in the order of the Workspaces, whichever request ends first.
        Ok(loads
            .buffered(MAX_CONCURRENT_SPACES_REQUESTS)
            .collect()
            .await)
    }

    /// Loads the content of a Space: its non-archived Folders, each with its Lists, and its
    /// non-archived Lists that are in no Folder.
    ///
    /// # Errors
    ///
    /// Any [`Error`]: the content is whole or absent, so the operation fails when either of
    /// its two requests fails.
    pub async fn space_content(&self, space_id: &str) -> Result<SpaceContent, Error> {
        let (folders, folderless_lists) =
            futures::try_join!(self.folders(space_id), self.folderless_lists(space_id))?;
        Ok(SpaceContent {
            folders,
            folderless_lists,
        })
    }

    async fn folders(&self, space_id: &str) -> Result<Vec<Folder>, Error> {
        let path = format!("/v2/space/{space_id}/folder?archived=false");
        let envelope: wire::FoldersEnvelope = self.get(&path).await?;
        // The Lists of a hidden Folder are the folderless Lists, which have their own request.
        let visible = envelope.folders.into_iter().filter(|folder| !folder.hidden);
        Ok(visible.map(Folder::from).collect())
    }

    async fn folderless_lists(&self, space_id: &str) -> Result<Vec<List>, Error> {
        let path = format!("/v2/space/{space_id}/list?archived=false");
        let envelope: wire::ListsEnvelope = self.get(&path).await?;
        Ok(envelope.lists.into_iter().map(List::from).collect())
    }

    async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, Error> {
        let url = format!("{}{path}", self.base_url);
        let response = self
            .http
            .get(url)
            .header(AUTHORIZATION, self.authorization.clone())
            .send()
            .await
            .map_err(Error::Transport)?;
        read(response).await
    }
}

/// The HTTP client every request to ClickUp goes through.
pub(crate) fn http_client() -> Result<reqwest::Client, Error> {
    reqwest::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(Error::Transport)
}

/// Reads the body of a success into `T`, or turns a failure into the matching typed error.
pub(crate) async fn read<T: DeserializeOwned>(response: Response) -> Result<T, Error> {
    let status = response.status();
    let reset_at = rate_limit_reset(response.headers());
    let body = response.bytes().await.map_err(Error::Transport)?;
    if status.is_success() {
        return serde_json::from_slice(&body).map_err(Error::Decode);
    }
    Err(failure(status, reset_at, &body))
}

/// Turns a non-success response into the matching typed error.
fn failure(status: StatusCode, reset_at: Option<SystemTime>, body: &[u8]) -> Error {
    let wire::ErrorBody { err, ecode } = serde_json::from_slice(body).unwrap_or_default();
    match status {
        StatusCode::UNAUTHORIZED => Error::Unauthorized,
        StatusCode::BAD_REQUEST if ecode.as_deref() == Some(MISSING_AUTHORIZATION_ECODE) => {
            Error::Unauthorized
        }
        StatusCode::TOO_MANY_REQUESTS => Error::RateLimited { reset_at },
        _ => Error::Api {
            status: status.as_u16(),
            message: err,
            code: ecode,
        },
    }
}

/// Reads `X-RateLimit-Reset`, a Unix timestamp in seconds.
fn rate_limit_reset(headers: &HeaderMap) -> Option<SystemTime> {
    let seconds = headers
        .get(RATE_LIMIT_RESET_HEADER)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()?;
    UNIX_EPOCH.checked_add(Duration::from_secs(seconds))
}
