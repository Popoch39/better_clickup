//! The package of a release this build installs itself from, named as the release workflow
//! publishes it (see `script/package-*`), and whether this build installs updates at all.

use super::version::Version;

/// How the package of a platform holds the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(
    dead_code,
    reason = "a build makes only the kind of the package of its own platform"
)]
pub enum PackageKind {
    /// A `.tar.gz` of a folder holding the executable `better-clickup` (Linux).
    ExecutableArchive,
    /// A `.tar.gz` of `Better ClickUp.app` (macOS).
    AppBundleArchive,
    /// The executable itself (Windows).
    Executable,
}

/// The package of this platform: the end of its name after the version, and its kind.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const PLATFORM_PACKAGE: Option<(&str, PackageKind)> = Some((
    "x86_64-unknown-linux-gnu.tar.gz",
    PackageKind::ExecutableArchive,
));
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const PLATFORM_PACKAGE: Option<(&str, PackageKind)> = Some((
    "aarch64-unknown-linux-gnu.tar.gz",
    PackageKind::ExecutableArchive,
));
#[cfg(target_os = "macos")]
const PLATFORM_PACKAGE: Option<(&str, PackageKind)> =
    Some(("macos-universal.tar.gz", PackageKind::AppBundleArchive));
#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
const PLATFORM_PACKAGE: Option<(&str, PackageKind)> =
    Some(("x86_64-pc-windows-msvc.exe", PackageKind::Executable));
#[cfg(not(any(
    all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ),
    target_os = "macos",
    all(target_os = "windows", target_arch = "x86_64"),
)))]
const PLATFORM_PACKAGE: Option<(&str, PackageKind)> = None;

/// Set by the release workflow when it builds the packages: only such a build replaces itself.
/// A build from source, `cargo run --release` included, keeps the executable it was built as and
/// only points to the page of a newer release.
const SELF_UPDATE_VARIABLE: Option<&str> = option_env!("BETTER_CLICKUP_SELF_UPDATE");

/// A package of a release: its file name in the release, and how it holds the app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    name: String,
    kind: PackageKind,
}

impl Package {
    /// The package of `version` for this platform, when this build installs updates itself.
    pub fn for_this_build(version: &Version) -> Option<Self> {
        if SELF_UPDATE_VARIABLE != Some("1") {
            return None;
        }
        let (suffix, kind) = PLATFORM_PACKAGE?;
        Some(Self::new(package_name(version, suffix), kind))
    }

    pub(super) fn new(name: String, kind: PackageKind) -> Self {
        Self { name, kind }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn kind(&self) -> PackageKind {
        self.kind
    }
}

/// The name of the package of `version` whose name ends with `suffix`.
fn package_name(version: &Version, suffix: &str) -> String {
    format!("better-clickup-{version}-{suffix}")
}

/// Whether this build installs updates itself, and so checks for them on its own.
pub fn self_updating() -> bool {
    SELF_UPDATE_VARIABLE == Some("1") && PLATFORM_PACKAGE.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_package_as_the_release_workflow_does() {
        let version = Version::parse("0.3.0").expect("the version reads");

        let name = package_name(&version, "x86_64-unknown-linux-gnu.tar.gz");

        assert_eq!(name, "better-clickup-0.3.0-x86_64-unknown-linux-gnu.tar.gz");
    }

    #[test]
    fn a_build_from_source_does_not_update_itself() {
        let version = Version::parse("0.3.0").expect("the version reads");

        assert_eq!(Package::for_this_build(&version), None);
    }
}
