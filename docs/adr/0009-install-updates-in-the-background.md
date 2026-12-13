# Install updates in the background

A build published by the release workflow checks GitHub for a newer release on its own, five seconds after launch and then every six hours, downloads the package of its platform, checks it against the `SHA256SUMS` file of the release, and puts it in place of the running app: the executable on Linux and Windows (replaced through `self-replace`, the rename Windows allows for a running executable), the whole `Better ClickUp.app` on macOS (unpacked beside it, then swapped in by two renames, the old bundle moved back if the second fails). The new version runs from the next launch; a toast and the Preferences offer to restart into it at once, through gpui's `App::restart`. This replaces the check of ADR 0007, which only opened the page of the release: the user had to download, unpack and install every release by hand.

The release publishes a package for this, beside the ones a user installs by hand: a `.tar.gz` of the app for macOS, since unpacking a `.dmg` from the app means `hdiutil`, and the bare `.exe` for Windows, so the app needs no zip reader. Linux uses the `.tar.gz` it already had.

Only builds made with `BETTER_CLICKUP_SELF_UPDATE=1`, which the release workflow sets, install updates: a build from source, `cargo run --release` included, would otherwise replace itself with the published release. Such a build checks only when asked, as before, and opens the page of a newer release.

The packages are not signed yet, so the trust is the one of `install.sh`: the package and its checksum both come from the GitHub release over HTTPS. The checksum guards against a broken download, not against a compromised repository; signing the packages, with minisign or a code signing certificate, would.

## Consequences

- The app must be able to write where it is installed: `~/.local/bin` and `/Applications` are fine, a system-wide install (`PREFIX=/usr/local sudo ./install.sh`) is not. There the install fails, and the Preferences offer the page of the release, as before.
- Each running copy downloads a package of tens of megabytes once per release, and asks the GitHub API four times a day, far under its limit of 60 unauthenticated requests an hour.
- Releases must keep the names of their packages, which the app builds from the version.
