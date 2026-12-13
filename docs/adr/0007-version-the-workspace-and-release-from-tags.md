# Version the workspace and release from tags

The app has one SemVer version, the one of `[workspace.package]` in `Cargo.toml`, and a release is the tag `v<version>`: pushing it builds the app for Linux, macOS and Windows on GitHub Actions and publishes a GitHub Release with the packages and the section of `CHANGELOG.md` for that version. The packages are assembled by small scripts in `script/` (a `.tar.gz` with an `install.sh` for Linux, a universal `.dmg` for macOS, a `.zip` for Windows) rather than by a release tool such as cargo-dist or cargo-packager: what they do fits in a page, and they add no tool to install and keep up with. Releasing on every merge to `main` was rejected: a release is a promise to users that the tag names one tested build, and the preview moves faster than that.

## Consequences

- The tag and `Cargo.toml` must agree; the workflow refuses a tag that names another version, and a version without a CHANGELOG section.
- The Linux builds run on Ubuntu 22.04, so they need glibc 2.35 or later.
- The macOS app is signed ad hoc and the Windows executable is not signed, so both warn on first launch until the project has an Apple Developer ID and a code signing certificate.
- The app learns of a new release from the GitHub API, only when the user asks from the Preferences, and opens its page to download; it does not install anything itself, which would need signed packages to be safe. Superseded by ADR 0009: packaged builds install their updates in the background.
- A `.deb`, `.rpm`, AppImage, Flatpak, Homebrew cask or Windows installer can come later on top of the same builds.
