//! Downloads the package of a release from GitHub and checks it against the `SHA256SUMS` file
//! published with it, as `install.sh` does. Like the check, the requests carry nothing of the user.

use std::time::Duration;

use anyhow::{Context as _, anyhow, bail};
use reqwest::header::USER_AGENT;
use sha2::{Digest as _, Sha256};

use super::package::Package;
use super::version::Version;

/// Where the files of every release are downloaded from: `<this>/v<version>/<file>`.
pub const RELEASE_DOWNLOADS_URL: &str =
    "https://github.com/Popoch39/better_clickup/releases/download";
/// The file of a release listing the SHA-256 of each of its packages.
const CHECKSUMS_FILE: &str = "SHA256SUMS";
/// A package is tens of megabytes: a slow connection gets the time to bring it.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(10 * 60);

/// The client packages are downloaded with. It follows the redirect of GitHub to its storage.
pub fn download_client() -> anyhow::Result<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(DOWNLOAD_TIMEOUT)
        .build()
        .context("cannot set up the HTTP client of the update")
}

/// The bytes of `package` of release `version`, downloaded from `downloads_url` (the one of
/// [`RELEASE_DOWNLOADS_URL`] or a simulated one), once they match their checksum. Runs on the
/// tokio runtime.
pub async fn download_package(
    http: &reqwest::Client,
    downloads_url: &str,
    version: &Version,
    package: &Package,
) -> anyhow::Result<Vec<u8>> {
    let release_url = format!("{downloads_url}/v{version}");
    let checksums = fetch(http, &format!("{release_url}/{CHECKSUMS_FILE}")).await?;
    let checksums = String::from_utf8(checksums).context("SHA256SUMS is not text")?;
    let expected = expected_checksum(&checksums, package.name())
        .ok_or_else(|| anyhow!("SHA256SUMS does not list {}", package.name()))?;
    let bytes = fetch(http, &format!("{release_url}/{}", package.name())).await?;
    check(&bytes, expected)?;
    Ok(bytes)
}

/// The body of `url`, which must answer with a success.
async fn fetch(http: &reqwest::Client, url: &str) -> anyhow::Result<Vec<u8>> {
    let response = http
        .get(url)
        .header(
            USER_AGENT,
            concat!("better-clickup/", env!("CARGO_PKG_VERSION")),
        )
        .send()
        .await
        .with_context(|| format!("cannot reach {url}"))?
        .error_for_status()
        .with_context(|| format!("GitHub refused {url}"))?;
    let body = response
        .bytes()
        .await
        .with_context(|| format!("cannot read {url}"))?;
    Ok(body.to_vec())
}

/// The checksum `checksums` gives the file `name`, in the format of `sha256sum`: a hash and a
/// name per line, the name marked with `*` when it was read in binary mode.
fn expected_checksum<'a>(checksums: &'a str, name: &str) -> Option<&'a str> {
    checksums.lines().find_map(|line| {
        let (hash, file) = line.split_once(char::is_whitespace)?;
        let file = file.trim_start();
        let file = file.strip_prefix('*').unwrap_or(file);
        (file == name).then_some(hash)
    })
}

/// Fails unless `bytes` hash to `expected`, a SHA-256 in hexadecimal.
fn check(bytes: &[u8], expected: &str) -> anyhow::Result<()> {
    let actual = hex(&Sha256::digest(bytes));
    if !actual.eq_ignore_ascii_case(expected) {
        bail!("the package does not match its checksum");
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::updates::package::PackageKind;

    const PACKAGE_BYTES: &[u8] = b"the new release";
    /// The SHA-256 of [`PACKAGE_BYTES`].
    const PACKAGE_CHECKSUM: &str =
        "7d20b75e204be643efb856922d0e2b8a522ef691da13f6a44b183a1c5e1d7cd7";

    fn version() -> Version {
        Version::parse("0.3.0").expect("the version reads")
    }

    fn package() -> Package {
        Package::new(
            "better-clickup-0.3.0-x.tar.gz".to_owned(),
            PackageKind::ExecutableArchive,
        )
    }

    /// GitHub serving `checksums` and the package of release 0.3.0.
    async fn github_serving(checksums: String) -> MockServer {
        let github = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v0.3.0/SHA256SUMS"))
            .respond_with(ResponseTemplate::new(200).set_body_string(checksums))
            .mount(&github)
            .await;
        Mock::given(method("GET"))
            .and(path("/v0.3.0/better-clickup-0.3.0-x.tar.gz"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(PACKAGE_BYTES))
            .mount(&github)
            .await;
        github
    }

    async fn download_from(github: &MockServer) -> anyhow::Result<Vec<u8>> {
        let http = download_client().expect("the client builds");
        download_package(&http, &github.uri(), &version(), &package()).await
    }

    #[test]
    fn the_test_checksum_is_the_one_of_the_test_package() {
        assert_eq!(hex(&Sha256::digest(PACKAGE_BYTES)), PACKAGE_CHECKSUM);
    }

    #[tokio::test]
    async fn downloads_a_package_that_matches_its_checksum() {
        let checksums = format!("{PACKAGE_CHECKSUM}  better-clickup-0.3.0-x.tar.gz\n");
        let github = github_serving(checksums).await;

        let bytes = download_from(&github).await.expect("the download succeeds");

        assert_eq!(bytes, PACKAGE_BYTES);
    }

    #[tokio::test]
    async fn refuses_a_package_that_does_not_match_its_checksum() {
        let checksums = format!("{}  better-clickup-0.3.0-x.tar.gz\n", "0".repeat(64));
        let github = github_serving(checksums).await;

        assert!(download_from(&github).await.is_err());
    }

    #[tokio::test]
    async fn refuses_a_package_the_checksums_do_not_list() {
        let checksums = format!("{PACKAGE_CHECKSUM}  better-clickup-0.3.0-y.tar.gz\n");
        let github = github_serving(checksums).await;

        assert!(download_from(&github).await.is_err());
    }

    #[test]
    fn reads_a_checksum_written_in_binary_mode() {
        let checksums = "abc *one.zip\ndef *two.tar.gz\n";

        assert_eq!(expected_checksum(checksums, "two.tar.gz"), Some("def"));
    }
}
