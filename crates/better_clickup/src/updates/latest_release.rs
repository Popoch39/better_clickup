//! The latest release of the app published on GitHub, read from the GitHub API. The request
//! carries nothing of the user: no credential, no Workspace, only the version of the app in its
//! User-Agent, which GitHub requires.

use std::time::Duration;

use anyhow::{Context as _, anyhow};
use reqwest::StatusCode;
use reqwest::header::{ACCEPT, USER_AGENT};

use super::version::Version;

/// The latest release that is not a pre-release, as the GitHub API gives it.
pub const LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/Popoch39/better_clickup/releases/latest";
/// Where the releases are listed, opened when a release names no page of its own.
pub const RELEASES_PAGE: &str = "https://github.com/Popoch39/better_clickup/releases";
/// The pages of the releases of the repository: a release page from the answer is opened only
/// when it lies under this one, so an answer cannot send the browser anywhere else.
const RELEASE_PAGE_PREFIX: &str = "https://github.com/Popoch39/better_clickup/releases/";
/// The check is a click away from its answer: past this, it reports a failure.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// A release of the app: its version, and the page it is downloaded from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    version: Version,
    page: String,
}

impl Release {
    pub(super) fn new(version: Version, page: String) -> Self {
        Self { version, page }
    }

    pub fn version(&self) -> &Version {
        &self.version
    }

    /// The page of the release on GitHub, with its packages and notes.
    pub fn page(&self) -> &str {
        &self.page
    }
}

/// The client the latest release is asked with.
pub fn http_client() -> anyhow::Result<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .build()
        .context("cannot set up the HTTP client of the update check")
}

/// The latest release published at `url`, the GitHub API of [`LATEST_RELEASE_URL`] or a
/// simulated one. None while nothing is published yet, which GitHub answers with a 404.
/// Runs on the tokio runtime.
pub async fn latest_release(http: &reqwest::Client, url: &str) -> anyhow::Result<Option<Release>> {
    let response = http
        .get(url)
        .header(
            USER_AGENT,
            concat!("better-clickup/", env!("CARGO_PKG_VERSION")),
        )
        .header(ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .context("cannot reach GitHub")?;
    if response.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let body = response
        .error_for_status()
        .context("GitHub refused the request")?
        .bytes()
        .await
        .context("cannot read the answer of GitHub")?;
    let body: serde_json::Value =
        serde_json::from_slice(&body).context("GitHub answered something else than a release")?;
    release(&body).map(Some)
}

/// The release the GitHub API describes in `body`.
fn release(body: &serde_json::Value) -> anyhow::Result<Release> {
    let tag = body["tag_name"]
        .as_str()
        .ok_or_else(|| anyhow!("the release has no tag"))?;
    let version =
        Version::parse(tag).ok_or_else(|| anyhow!("the tag {tag} does not name a version"))?;
    let page = body["html_url"]
        .as_str()
        .filter(|page| page.starts_with(RELEASE_PAGE_PREFIX))
        .unwrap_or(RELEASES_PAGE)
        .to_owned();
    Ok(Release::new(version, page))
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wiremock::matchers::{header_exists, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;

    const ROUTE: &str = "/repos/Popoch39/better_clickup/releases/latest";

    /// GitHub answers `response` to the latest release.
    async fn github_answering(response: ResponseTemplate) -> MockServer {
        let github = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path(ROUTE))
            .and(header_exists("User-Agent"))
            .respond_with(response)
            .expect(1)
            .mount(&github)
            .await;
        github
    }

    async fn latest_from(github: &MockServer) -> anyhow::Result<Option<Release>> {
        let http = http_client().expect("the client builds");
        latest_release(&http, &format!("{}{ROUTE}", github.uri())).await
    }

    #[tokio::test]
    async fn reads_the_version_and_the_page_of_the_latest_release() {
        let page = "https://github.com/Popoch39/better_clickup/releases/tag/v0.2.0";
        let github = github_answering(
            ResponseTemplate::new(200)
                .set_body_json(json!({"tag_name": "v0.2.0", "html_url": page})),
        )
        .await;

        let release = latest_from(&github).await.expect("the check succeeds");

        assert_eq!(
            release,
            Some(Release {
                version: Version::parse("0.2.0").expect("the version reads"),
                page: page.to_owned(),
            })
        );
    }

    #[tokio::test]
    async fn finds_no_release_while_none_is_published() {
        let github = github_answering(ResponseTemplate::new(404)).await;

        let release = latest_from(&github).await.expect("the check succeeds");

        assert_eq!(release, None);
    }

    #[tokio::test]
    async fn fails_when_github_answers_an_error() {
        let github = github_answering(ResponseTemplate::new(503)).await;

        assert!(latest_from(&github).await.is_err());
    }

    #[test]
    fn fails_on_a_tag_that_names_no_version() {
        let body = json!({"tag_name": "nightly", "html_url": RELEASES_PAGE});

        assert!(release(&body).is_err());
    }

    #[test]
    fn opens_the_list_of_releases_rather_than_a_page_elsewhere() {
        let body = json!({"tag_name": "v0.2.0", "html_url": "https://example.com/v0.2.0"});

        let release = release(&body).expect("the release reads");

        assert_eq!(release.page(), RELEASES_PAGE);
    }
}
