# Releasing

How a version of Better ClickUp is numbered and published (ADR 0007).

## Versions

The app has one version, the `version` of `[workspace.package]` in the root `Cargo.toml`, shared by
both crates. It follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html), read for a
desktop app:

- **Major**: a change that asks something of the user, such as signing in again or losing the
  Preferences. Stays at `0` during the preview, where a minor can do this too.
- **Minor**: a feature, such as a new view.
- **Patch**: fixes only.
- A suffix (`0.2.0-beta.1`) makes a pre-release, published as such on GitHub.

A release is the tag `v<version>` on `main`. `CHANGELOG.md` records what each release changes:
every pull request that a user would notice adds a line under `## [Unreleased]`.

## What runs when

| You do | What runs |
| --- | --- |
| Push or merge to `main` | Nothing: `main` moves without making a release. |
| Push a tag `v<version>` | The whole release: check, builds, then the GitHub Release. |
| *Run workflow* by hand | Check and builds, without publishing (see below). |

So commit and merge to `main` as usual: only a tag publishes.

## Publishing a release

```sh
script/bump-version 0.2.0       # sets the version, turns Unreleased into the 0.2.0 section
git diff                        # read the CHANGELOG section: it becomes the release notes
git commit -am "Release 0.2.0"
git tag v0.2.0
git push origin main v0.2.0
```

Pushing the tag runs `.github/workflows/release.yml`. The check and the builds run at the same
time, and publishing waits for all of them:

1. **Check**: the tag matches the version of `Cargo.toml`, `CHANGELOG.md` has its section, and
   `cargo fmt`, `clippy` and the tests pass.
2. **Build**, in parallel, one release build per platform, packaged by `script/package-*`:
   Linux x86-64 and ARM64 (`.tar.gz`), macOS universal (`.dmg`, its two architectures built on
   two runners, then joined, and a `.tar.gz` of the app), Windows x86-64 (`.zip`, and the bare
   `.exe`). The `.tar.gz` of macOS and the `.exe` are what the app updates itself from; these
   builds set `BETTER_CLICKUP_SELF_UPDATE=1`, which lets them do so (ADR 0009). No Rust cache: a tag's run can't restore a
   cache saved by another tag, so it would only cost the time to save it.
3. **Publish**: a GitHub Release named after the version, with the packages, a `SHA256SUMS` file
   and the CHANGELOG section as its notes.

The release is published only once every build has gone through, so a failure publishes nothing.
Fix it on `main`, then move the tag onto the fix, which runs the workflow again:

```sh
git tag -f v0.2.0
git push -f origin v0.2.0
```

Once the release is published, never move its tag: users may have it already. Release the fix as
the next patch (`0.2.1`).

## How the app finds a new release

A packaged build asks the GitHub API for the latest release
(`/repos/Popoch39/better_clickup/releases/latest`) five seconds after launch, then every six hours,
and compares its tag with the version of the build, in the order of Semantic Versioning. A newer
one is downloaded (`better-clickup-<version>-<platform>` from the release), checked against the
`SHA256SUMS` of the release and installed over the app in the background (ADR 0009). It runs from
the next launch; a toast and *Preferences → Updates* offer to restart at once. When it can't be
installed, such as in a folder the user can't write to, the Preferences open its page instead.
*Check for updates* in the Preferences does the same on demand. A build from source checks only
when asked, and opens the page of a newer release. Neither sends anything of the user (no
credential, no Workspace, only its version in the User-Agent).

- GitHub's `latest` is the newest release that is not a pre-release, so a pre-release is never
  offered; a build of a pre-release is offered the release that follows it.
- With no release published yet, GitHub answers 404 and the app reports that it is up to date.
- Without a network, or past GitHub's limit of 60 unauthenticated requests an hour per address,
  the check reports a failure and can be tried again.

Follow it in the *Actions* tab of the repository, or with `gh run watch`. The release builds take a
few tens of minutes (LTO on every platform); the release then shows on the
[Releases page](https://github.com/Popoch39/better_clickup/releases), and the *Check for updates*
button of the app finds it (see below).

## Building the packages without publishing

From *Actions → Release → Run workflow*, pick a branch, or:

```sh
gh workflow run release.yml --ref main
gh run watch
```

The workflow runs the check and every build of that branch, then keeps the packages as artifacts
of the run (at the bottom of its page, for 90 days; `gh run download` fetches them) without making
a release. A way to try a change to the packaging, or to try a build on macOS or Windows before
tagging. The check skips the tag test, since there is no tag, but still wants a CHANGELOG section
for the version of `Cargo.toml`.

## When a build fails

## Not done yet

- The macOS app is signed ad hoc and the Windows executable not at all, so both warn on first
  launch (see [docs/install.md](install.md)). Signing and notarizing need an Apple Developer ID
  and a code signing certificate.
- The packages are not signed: an update is checked against the `SHA256SUMS` of its release,
  which guards against a broken download but not against a compromised repository (ADR 0009).
