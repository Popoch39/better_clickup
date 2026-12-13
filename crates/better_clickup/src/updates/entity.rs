//! The entity of the updates, one for the application. A build from the release workflow checks
//! for a newer release on its own, at launch then every few hours, and installs it in the
//! background; the new version runs from the next launch, or at once through [`UpdateCheck::restart`].
//! A build from source only checks when asked, from the Preferences, and points to the release.
//! Network and file work runs off the UI thread.

use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context as _;
use gpui_kit::{App, AppContext as _, Context, Entity, Global, Task};

use super::download::{RELEASE_DOWNLOADS_URL, download_client, download_package};
use super::install::install;
use super::latest_release::{LATEST_RELEASE_URL, Release, http_client, latest_release};
use super::package::{Package, self_updating};
use super::version::Version;
use crate::services::RuntimeBridge;

/// The first automatic check waits for the app to be up, so as not to compete with its loads.
const FIRST_CHECK_DELAY: Duration = Duration::from_secs(5);
/// How often the app checks again while it stays open.
const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

/// Where the updates stand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateState {
    /// Not asked since the launch.
    Unchecked,
    /// Asking GitHub for the latest release.
    Checking,
    /// No release is newer than this build.
    UpToDate,
    /// `Release` is newer than this build, which does not install it itself: a build from source.
    Available(Release),
    /// Downloading `Release` and putting it in place of this build.
    Installing(Release),
    /// `Release` is installed, and runs from the next launch.
    Installed(Release),
    /// `Release` is newer than this build but could not be installed, such as in a folder this
    /// user cannot write to: it is to be downloaded from its page.
    InstallFailed(Release),
    /// GitHub could not be reached, or did not answer a release.
    Failed,
}

pub struct UpdateCheck {
    current: Version,
    state: UpdateState,
    /// The GitHub API of the latest release, or a simulated one.
    url: String,
    /// Where the files of the releases are downloaded from.
    downloads_url: String,
    /// Built at the first check, so that a launch that never checks builds nothing.
    http: Option<reqwest::Client>,
    /// The check or the install in flight; dropping it cancels it.
    request: Option<Task<()>>,
    /// What to start to run the installed release.
    restart_path: Option<PathBuf>,
    /// The automatic checks, while this build makes them.
    _automatic_checks: Option<Task<()>>,
}

/// The update check of the application.
struct GlobalUpdateCheck(Entity<UpdateCheck>);

impl Global for GlobalUpdateCheck {}

impl UpdateCheck {
    fn new(current: Version, url: String) -> Self {
        Self {
            current,
            state: UpdateState::Unchecked,
            url,
            downloads_url: RELEASE_DOWNLOADS_URL.to_owned(),
            http: None,
            request: None,
            restart_path: None,
            _automatic_checks: None,
        }
    }

    /// The update check of the application, created unchecked the first time it is asked for.
    pub fn global(cx: &mut App) -> Entity<Self> {
        if let Some(GlobalUpdateCheck(check)) = cx.try_global::<GlobalUpdateCheck>() {
            return check.clone();
        }
        let check = cx.new(|_| Self::new(Version::current(), LATEST_RELEASE_URL.to_owned()));
        cx.set_global(GlobalUpdateCheck(check.clone()));
        check
    }

    /// Checks at launch then every few hours, when this build installs updates itself.
    pub fn check_automatically(cx: &mut App) {
        if !self_updating() {
            return;
        }
        let check = Self::global(cx);
        check.update(cx, |check, cx| check.schedule_checks(cx));
    }

    fn schedule_checks(&mut self, cx: &mut Context<Self>) {
        self._automatic_checks = Some(cx.spawn(async move |check, cx| {
            let mut wait = FIRST_CHECK_DELAY;
            loop {
                cx.background_executor().timer(wait).await;
                if check.update(cx, |check, cx| check.check(cx)).is_err() {
                    return;
                }
                wait = CHECK_INTERVAL;
            }
        }));
    }

    /// The version of this build.
    pub fn current(&self) -> &Version {
        &self.current
    }

    pub fn state(&self) -> &UpdateState {
        &self.state
    }

    /// Asks GitHub for the latest release. Nothing happens while a check or an install is under
    /// way, nor once a release is installed.
    pub fn check(&mut self, cx: &mut Context<Self>) {
        if matches!(
            self.state,
            UpdateState::Checking | UpdateState::Installing(_) | UpdateState::Installed(_)
        ) {
            return;
        }
        let http = match self.http.clone().map_or_else(http_client, Ok) {
            Ok(http) => http,
            Err(error) => {
                eprintln!("Could not check for updates: {error:#}");
                self.state = UpdateState::Failed;
                cx.notify();
                return;
            }
        };
        self.http = Some(http.clone());
        let url = self.url.clone();
        let work = async move { latest_release(&http, &url).await };
        self.request = Some(RuntimeBridge::load(work, Self::finish_check, cx));
        self.state = UpdateState::Checking;
        cx.notify();
    }

    /// Takes in the answer of GitHub.
    fn finish_check(&mut self, answer: anyhow::Result<Option<Release>>, cx: &mut Context<Self>) {
        self.request = None;
        self.state = match answer {
            Ok(Some(release)) if *release.version() > self.current => {
                match Package::for_this_build(release.version()) {
                    Some(package) => return self.install(release, package, cx),
                    None => UpdateState::Available(release),
                }
            }
            Ok(_) => UpdateState::UpToDate,
            Err(error) => {
                eprintln!("Could not check for updates: {error:#}");
                UpdateState::Failed
            }
        };
        cx.notify();
    }

    /// Downloads `package` of `release`, checks it, and puts it in place of this build.
    fn install(&mut self, release: Release, package: Package, cx: &mut Context<Self>) {
        let downloads_url = self.downloads_url.clone();
        let version = release.version().clone();
        let work = async move {
            let http = download_client()?;
            let bytes = download_package(&http, &downloads_url, &version, &package).await?;
            let kind = package.kind();
            tokio::task::spawn_blocking(move || install(&bytes, kind))
                .await
                .context("the install stopped")?
        };
        let installed = release.clone();
        self.request = Some(RuntimeBridge::load(
            work,
            move |check: &mut Self, answer, cx| check.finish_install(installed, answer, cx),
            cx,
        ));
        self.state = UpdateState::Installing(release);
        cx.notify();
    }

    /// Takes in the end of the install of `release`.
    fn finish_install(
        &mut self,
        release: Release,
        answer: anyhow::Result<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        self.request = None;
        self.state = match answer {
            Ok(restart_path) => {
                self.restart_path = Some(restart_path);
                UpdateState::Installed(release)
            }
            Err(error) => {
                eprintln!("Could not install the update: {error:#}");
                UpdateState::InstallFailed(release)
            }
        };
        cx.notify();
    }

    /// Quits, and starts the installed release once this process is gone. Nothing happens
    /// before a release is installed.
    pub fn restart(&mut self, cx: &mut Context<Self>) {
        if let Some(restart_path) = &self.restart_path {
            cx.set_restart_path(restart_path.clone());
            cx.restart();
        }
    }
}

#[cfg(test)]
mod tests {
    use anyhow::anyhow;
    use gpui_kit::TestAppContext;

    use super::*;
    use crate::updates::latest_release::RELEASES_PAGE;

    /// Nothing listens there: a check that started never gets an answer in a test.
    const SILENT_GITHUB_URL: &str = "http://127.0.0.1:9/releases/latest";

    fn version(text: &str) -> Version {
        Version::parse(text).expect("the version reads")
    }

    fn check_of(current: &str, cx: &mut TestAppContext) -> Entity<UpdateCheck> {
        cx.update(|cx| {
            RuntimeBridge::new()
                .expect("the runtime starts")
                .install(cx);
        });
        cx.new(|_| UpdateCheck::new(version(current), SILENT_GITHUB_URL.to_owned()))
    }

    fn answered(
        current: &str,
        answer: anyhow::Result<Option<Release>>,
        cx: &mut TestAppContext,
    ) -> UpdateState {
        let check = check_of(current, cx);
        check.update(cx, |check, cx| check.finish_check(answer, cx));
        check.read_with(cx, |check, _| check.state().clone())
    }

    fn release(text: &str) -> Release {
        Release::new(version(text), RELEASES_PAGE.to_owned())
    }

    #[test]
    fn is_unchecked_until_asked() {
        let mut cx = TestAppContext::single();
        let check = check_of("0.1.0", &mut cx);

        assert_eq!(
            check.read_with(&cx, |check, _| check.state().clone()),
            UpdateState::Unchecked
        );
    }

    #[test]
    fn checking_shows_the_check_under_way() {
        let mut cx = TestAppContext::single();
        let check = check_of("0.1.0", &mut cx);

        check.update(&mut cx, |check, cx| check.check(cx));

        assert_eq!(
            check.read_with(&cx, |check, _| check.state().clone()),
            UpdateState::Checking
        );
    }

    #[test]
    fn a_newer_release_is_available() {
        let mut cx = TestAppContext::single();

        let state = answered("0.1.0", Ok(Some(release("0.2.0"))), &mut cx);

        assert_eq!(state, UpdateState::Available(release("0.2.0")));
    }

    #[test]
    fn the_release_of_this_build_is_up_to_date() {
        let mut cx = TestAppContext::single();

        let state = answered("0.2.0", Ok(Some(release("0.2.0"))), &mut cx);

        assert_eq!(state, UpdateState::UpToDate);
    }

    #[test]
    fn an_older_release_is_up_to_date() {
        let mut cx = TestAppContext::single();

        let state = answered("0.3.0-beta.1", Ok(Some(release("0.2.0"))), &mut cx);

        assert_eq!(state, UpdateState::UpToDate);
    }

    #[test]
    fn no_published_release_is_up_to_date() {
        let mut cx = TestAppContext::single();

        let state = answered("0.1.0", Ok(None), &mut cx);

        assert_eq!(state, UpdateState::UpToDate);
    }

    #[test]
    fn an_unreachable_github_fails() {
        let mut cx = TestAppContext::single();

        let state = answered("0.1.0", Err(anyhow!("cannot reach GitHub")), &mut cx);

        assert_eq!(state, UpdateState::Failed);
    }
}
