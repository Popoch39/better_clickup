<div align="center">

# Better ClickUp

**Your ClickUp boards, at the speed of a native app.**

A fast, keyboard-friendly desktop client for [ClickUp](https://clickup.com), written in Rust and
drawn on the GPU with [gpui](https://www.gpui.rs/) — the UI framework behind the Zed editor.

[![Rust](https://img.shields.io/badge/Rust-1.100-orange?logo=rust)](rust-toolchain.toml)
[![gpui](https://img.shields.io/badge/UI-gpui%200.3-6e56cf)](https://www.gpui.rs/)
[![Release](https://img.shields.io/github/v/release/Popoch39/better_clickup?include_prereleases)](https://github.com/Popoch39/better_clickup/releases)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS%20%7C%20Windows-lightgrey)](docs/install.md)
[![Status](https://img.shields.io/badge/status-early%20preview-yellow)](#status)

![The Board view of a List, with a Task open in the drawer](docs/screenshots/task-drawer.png)

</div>

## Why

The ClickUp web app does a lot, and it shows: boards take a while to load, scrolling stutters and
every click waits on the network. Better ClickUp keeps the parts you use every day — boards, Tasks,
comments, search — and makes them instant:

- **Native and GPU-rendered.** No browser, no Electron. Every frame is drawn by gpui and the app
  aims for 120 fps, animations included.
- **Local first where it counts.** Tasks are searched in a local index, cover images are cached
  on disk, and the board updates in place instead of reloading.
- **Your data stays yours.** The app talks to the ClickUp API directly, with no server in between.
  Your credential is kept in the system keyring.

## Features

- **Board view** — one column per Status, cover images, priorities, due dates, tags, assignees and
  Subtask progress on every card. Drag a card to another column to change its Status.
- **Task drawer or Task sheet** — open a Task beside the board or in a centred sheet (your choice,
  in the Preferences), and edit its Status, priority and assignees without leaving the board.
- **Comments** — read and post Comments on a Task.
- **Command palette** (`Ctrl K` / `⌘K`) — jump to any Task, List or Folder of the Workspace by
  name or custom id, with your recent items before you type.
- **Folder page** — every List of a Folder at a glance, with what is overdue, unassigned and done
  across them.
- **Live refresh** — the board polls ClickUp every few seconds while the window has the focus, and
  shows the changes made by your teammates as they come.
- **Sign in with ClickUp** (OAuth) or with a Personal API Token.
- **Updates itself**: a newer release published on GitHub is downloaded and installed in the
  background, and runs from the next launch or a click on *Restart*.

## Screenshots

| Board view | Task sheet |
| :---: | :---: |
| ![Board view](docs/screenshots/board.png) | ![Task sheet](docs/screenshots/task-sheet.png) |
| **Command palette** | **Folder page** |
| ![Command palette](docs/screenshots/command-palette.png) | ![Folder page](docs/screenshots/folder-page.png) |

![Sign-in screen](docs/screenshots/sign-in.png)

<sub>The screenshots show a made-up Workspace.</sub>

## Status

Better ClickUp is an early preview: it covers the Board view and Task editing, and is used and
tested on Linux. The List and Calendar views, shown in the dock, are not built yet. Packages are
built for macOS and Windows too, but the app has seen little use there.

Ideas, bug reports and pull requests are welcome in the
[issues](https://github.com/Popoch39/better_clickup/issues).

## Install

Linux and macOS:

```sh
curl -fsSL https://raw.githubusercontent.com/Popoch39/better_clickup/main/install.sh | sh
```

Windows (PowerShell):

```powershell
irm https://raw.githubusercontent.com/Popoch39/better_clickup/main/install.ps1 | iex
```

Or download the package for your platform from the
[latest release](https://github.com/Popoch39/better_clickup/releases/latest): a `.tar.gz` for Linux
(x86-64 and ARM64), a `.dmg` for macOS (Apple silicon and Intel), a `.zip` for Windows.
The installation guide walks through each platform: [Linux](docs/install.md#linux),
[macOS](docs/install.md#macos), [Windows](docs/install.md#windows). [CHANGELOG.md](CHANGELOG.md)
lists what every release changes.

## Getting started

To build the app from source instead:

### Requirements

- Rust 1.100.0, selected by `rust-toolchain.toml` (gpui 0.3.0 does not build on older toolchains).
- Linux with a Wayland or X11 session and a Vulkan-capable GPU driver.

System packages needed to build and run on Linux (Arch names):

```sh
sudo pacman -S --needed gcc pkgconf fontconfig wayland libxkbcommon libxcb libxkbcommon-x11 vulkan-icd-loader
```

### Build and run

```sh
git clone https://github.com/Popoch39/better_clickup.git
cd better_clickup
cargo run -p better_clickup --release
```

### Sign in

The quickest way is a **Personal API Token**: in ClickUp, open *Settings → Apps*, copy your API
token (it starts with `pk_`), then choose *Use a Personal API Token* on the sign-in screen. You can
also pass it at startup:

```sh
CLICKUP_API_TOKEN=pk_... cargo run -p better_clickup --release
```

To **sign in with ClickUp** (OAuth), you need an OAuth App: a Workspace owner or admin opens
*Settings → Apps → Create new app* in ClickUp and gives `http://127.0.0.1:8919/callback` as its
redirect URL. Set `CLICKUP_CLIENT_ID` and `CLICKUP_CLIENT_SECRET` to the client id and secret
ClickUp then shows. Without them, only the Personal API Token signs in.

The credential is kept in the system keyring (the Secret Service on Linux, such as GNOME Keyring or
KWallet), so the next launch opens signed in. Signing out, or a credential ClickUp refuses, removes
it; without a keyring, the Session lasts for the launch only.

### Configuration

| Variable | Purpose |
| --- | --- |
| `CLICKUP_API_TOKEN` | A Personal API Token to sign in with at startup, instead of restoring the Session. |
| `CLICKUP_CLIENT_ID`, `CLICKUP_CLIENT_SECRET` | The OAuth App to sign in with ClickUp through. |
| `CLICKUP_API_BASE_URL` | Replaces the ClickUp API root (`https://api.clickup.com/api`), to run against a simulated server. |

## How it works

The app talks to ClickUp directly (ADR 0006). The board refreshes by polling ClickUp (ADR 0003):
every 5 seconds while the window has the focus, the whole board every minute and when the window
regains focus. Background loads share a request budget so that they stay within ClickUp's rate
limit.

The workspace holds two crates:

- [`crates/clickup`](crates/clickup): the ClickUp API client library. It has no UI dependency.
- [`crates/better_clickup`](crates/better_clickup): the desktop app, built with gpui through
  [gpui-kit](https://github.com/longbridge/gpui-kit).

[`GLOSSARY.md`](GLOSSARY.md) defines the vocabulary used in the code, and
[`docs/adr/`](docs/adr) records the design decisions.

## Development

```sh
make dev                                                     # the app, with the configuration of .env
make dev PROFILE=release                                     # the same on a release build
cargo run -p better_clickup                                  # open the window
CLICKUP_API_TOKEN=pk_... cargo run -p better_clickup --release   # as smooth as it ships: judge frame rate here
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test
```

Debug builds show the frame rate in a corner of the window.

Releases are cut from tags by GitHub Actions: see [docs/releasing.md](docs/releasing.md).

---

<sub>Better ClickUp is an independent project, not affiliated with or endorsed by ClickUp.</sub>
