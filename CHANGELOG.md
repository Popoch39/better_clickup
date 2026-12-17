# Changelog

Every release of Better ClickUp, newest first. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html); see [docs/releasing.md](docs/releasing.md).

## [Unreleased]

### Added

- Dark mode: four dark Themes, Carbon, Obsidian, Midnight and Ember, beside the light one. Pick
  one in the Preferences; the whole app draws in it at once, and the choice is kept.

### Changed

- The app updates itself: it checks for a newer release at launch and every few hours, downloads
  and installs it in the background, then offers to restart into it. Before, it only opened the
  page of the release, to download and install by hand.

## [0.2.0] - 2026-12-13

### Added

- The app has its own logo, the Check Bolt, which strikes in as it appears, and its icon in the
  launcher on Linux, the Dock on macOS and the taskbar on Windows.
- The Workspace selector and the Command palette show the avatar of a Workspace.
- `Tab` and `Shift Tab` move the highlight in the Command palette.
- Install in one command: `curl` on Linux and macOS, `irm` on Windows.

### Fixed

- Busy boards no longer run into ClickUp's rate limit: every request is paced to the limit of the
  token, and Attachments are read again only when a Task changed.

## [0.1.0] - 2026-12-11

The first public preview.

### Added

- Board view of a List: one column per Status, with cover images, priorities, due dates, tags,
  assignees and Subtask progress on every card. Drag a card to another column to change its Status.
- Task drawer and Task sheet: edit the Status, priority and assignees of a Task, read and post its
  Comments.
- Command palette (`Ctrl K` / `⌘K`) over the Tasks, Lists and Folders of the Workspace.
- Folder page: every List of a Folder with what is overdue, unassigned and done.
- Live refresh by polling ClickUp while the window has the focus.
- Sign in with ClickUp (OAuth) or with a Personal API Token, kept in the system keyring.
- Check for updates from the Preferences: a newer release opens on GitHub, to download.
- Packages for Linux (x86-64 and ARM64), macOS (universal) and Windows (x86-64), published on
  GitHub Releases.
