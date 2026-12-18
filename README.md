<div align="center">

# <img src="crates/better_clickup/assets/app-icon.png" alt="" width="44" align="top"> Better ClickUp

**Your ClickUp boards, at the speed of a native app.**

A fast, keyboard-friendly desktop client for [ClickUp](https://clickup.com), written in Rust and
drawn on the GPU with [gpui](https://www.gpui.rs/), the UI framework behind the Zed editor.

[![Rust](https://img.shields.io/badge/Rust-1.100-orange?logo=rust)](rust-toolchain.toml)
[![gpui](https://img.shields.io/badge/UI-gpui%200.3-6e56cf)](https://www.gpui.rs/)
[![Release](https://img.shields.io/github/v/release/Popoch39/better_clickup?include_prereleases)](https://github.com/Popoch39/better_clickup/releases)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS%20%7C%20Windows-lightgrey)](docs/install.md)
[![Status](https://img.shields.io/badge/status-early%20preview-yellow)](#status)

![The Board view of a List, with a Task open in the drawer](docs/screenshots/task-drawer.png)

</div>

## Features

- **Native and GPU-rendered**: no browser, no Electron, 120 fps animations included.
- **Board and List views**: one column per Status, or rows grouped by Status, the most urgent first.
  Drag a card to another column to change its Status.
- **Edit in place**: Status, priority, dates, assignees and Checklists, from the card, the row, the
  drawer or the sheet. Priorities and assignees each have a searchable menu, opened right from
  the card.
- **Create Tasks** from a sheet with `N`, with their description, Status, priority, dates and
  assignees.
- **Command palette** (`Ctrl K` / `⌘K`): jump to any Task, List or Folder, searched locally.
- **Six Themes**: Light, Carbon, Obsidian, Midnight, Ember and Spectral.
- **Live refresh**, the credential in the system keyring, and updates installed in the background.

## Screenshots

| Create a Task | Change its priority |
| :---: | :---: |
| ![The new Task sheet](docs/screenshots/new-task.png) | ![The priority menu of a card](docs/screenshots/priority-menu.png) |
| **Reassign it** | **List view** |
| ![The assignee menu of a card](docs/screenshots/assignees.png) | ![The List view](docs/screenshots/list-view.png) |

![One board in the five Themes: Light, Carbon, Obsidian, Midnight and Ember](docs/screenshots/themes.png)

<sub>The screenshots show a made-up Workspace.</sub>

## Performance

Better ClickUp 0.3.0 next to the official ClickUp desktop app 3.5.484 (Electron), signed in to the
same Workspace and showing the same Board:

| | ClickUp desktop | Better ClickUp | Better ClickUp is |
| --- | ---: | ---: | :---: |
| Window on screen, after launch | 1.9 s | **0.1 s** | **17× faster** |
| Board drawn | 6.5 s after launch | **1.6 s** after picking the List¹ | **4× faster** |
| Memory (PSS, all processes) | 908 MiB, peaks at 1.06 GiB | **116 MiB** | **8× lighter** |
| GPU memory | 314 MiB | **167 MiB** | **1.9× lighter** |
| CPU time, first 30 s | 16.1 s | **1.0 s** | **16× less CPU** |
| CPU when idle | 1.1 % of a core | **0.4 %** | **2.6× less CPU** |
| Processes / threads | 10 / 122 | **1 / 27** | **10× / 4.5× fewer** |
| Download | 153 MiB (AppImage) | **19 MiB** (50 MiB installed) | **8× smaller** |

<sub>¹ Measured with 0.3.0, which opened on the Workspace sidebar; most of that time waits on the
ClickUp API. Better ClickUp now reopens the last List at launch, as ClickUp desktop reopens its
last page.</sub>

<sub>Median of 3 runs, December 2026, on Linux (Hyprland) with an Intel Core Ultra 7 258V, 32 GB of
RAM and a 2280×1381 window. Sampled from `/proc` every 0.5 s: memory is the proportional set size
summed over every process of the app, so what Electron's processes share counts once; GPU memory
comes from the DRM `fdinfo`; "Board drawn" is when the window's pixels stop changing; "idle" is
30 s without input, one minute after launch.</sub>

## Install

```sh
# Linux and macOS
curl -fsSL https://raw.githubusercontent.com/Popoch39/better_clickup/main/install.sh | sh
```

```powershell
# Windows (PowerShell)
irm https://raw.githubusercontent.com/Popoch39/better_clickup/main/install.ps1 | iex
```

Then sign in with a **Personal API Token** (ClickUp → *Settings → Apps*, it starts with `pk_`).
Packages for each platform are on the
[latest release](https://github.com/Popoch39/better_clickup/releases/latest):
[docs/install.md](docs/install.md) walks through them, and [CHANGELOG.md](CHANGELOG.md) lists what
every release changes.

To build from source, `cargo run -p better_clickup --release`: requirements, OAuth sign-in and
configuration are in [docs/building.md](docs/building.md).

## Status

An early preview, used and tested on Linux. The Calendar view is not built yet, and the macOS and
Windows packages have seen little use. Ideas, bug reports and pull requests are welcome in the
[issues](https://github.com/Popoch39/better_clickup/issues):
see [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Licensed under either of the [MIT License](LICENSE-MIT) or the
[Apache License 2.0](LICENSE-APACHE), at your option.

---

<sub>Better ClickUp is an independent project, not affiliated with or endorsed by ClickUp.</sub>
