//! The entity of the update check, one for the application: the Preferences page starts the
//! check and draws its state. The check runs only when asked, off the UI thread.

use gpui_kit::{App, AppContext as _, Context, Entity, Global, Task};

use super::latest_release::{LATEST_RELEASE_URL, Release, http_client, latest_release};
use super::version::Version;
use crate::services::RuntimeBridge;

/// Where the check stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateState {
    /// Not asked since the launch.
    Unchecked,
    /// Asking GitHub for the latest release.
    Checking,
    /// No release is newer than this build.
    UpToDate,
    /// `Release` is newer than this build.
    Available(Release),
    /// GitHub could not be reached, or did not answer a release.
    Failed,
}

pub struct UpdateCheck {
    current: Version,
    state: UpdateState,
    /// The GitHub API of the latest release, or a simulated one.
    url: String,
    /// Built at the first check, so that a launch that never checks builds nothing.
    http: Option<reqwest::Client>,
    /// The check in flight; dropping it cancels the check.
    request: Option<Task<()>>,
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
            http: None,
            request: None,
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

    /// The version of this build.
    pub fn current(&self) -> &Version {
        &self.current
    }

    pub fn state(&self) -> &UpdateState {
        &self.state
    }

    /// Asks GitHub for the latest release. Nothing happens while a check is under way.
    pub fn check(&mut self, cx: &mut Context<Self>) {
        if self.state == UpdateState::Checking {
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
                UpdateState::Available(release)
            }
            Ok(_) => UpdateState::UpToDate,
            Err(error) => {
                eprintln!("Could not check for updates: {error:#}");
                UpdateState::Failed
            }
        };
        cx.notify();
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
