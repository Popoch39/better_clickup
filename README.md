# Better ClickUp

A native desktop client for ClickUp, built with Rust and [gpui](https://www.gpui.rs/) through
[gpui-kit](https://github.com/longbridge/gpui-kit). See `GLOSSARY.md` for the vocabulary and
`docs/adr/` for the decisions.

## Layout

- `crates/clickup`: the ClickUp API client library. It has no UI dependency.
- `crates/better_clickup`: the desktop binary.

## Requirements

- Rust 1.100.0, selected by `rust-toolchain.toml` (gpui 0.3.0 does not build on older toolchains).
- Linux with a Wayland or X11 session and a Vulkan-capable GPU driver.

System packages needed to build and run on Linux (Arch names):

```sh
sudo pacman -S --needed gcc pkgconf fontconfig wayland libxkbcommon libxcb libxkbcommon-x11 vulkan-icd-loader
```

## Development

Signing in goes through ClickUp OAuth (ADR 0002) or a Personal API Token. OAuth needs an OAuth App: in ClickUp, a
Workspace owner or admin opens Settings → Apps → Create new app, and gives
`http://127.0.0.1:8919/callback` as its redirect URL. `CLICKUP_CLIENT_ID` and
`CLICKUP_CLIENT_SECRET` hold the client id and the client secret ClickUp then shows; they are kept
in memory only. Without them, only the Personal API Token field is shown. `CLICKUP_API_TOKEN`
holds a Personal API Token to sign in with at startup, also kept in memory only.
`CLICKUP_API_BASE_URL` replaces the ClickUp API root
(`https://api.clickup.com/api`), to run the app against a simulated server.

```sh
CLICKUP_CLIENT_ID=... CLICKUP_CLIENT_SECRET=... cargo run   # open the window, OAuth enabled
CLICKUP_API_TOKEN=pk_... cargo run                          # sign in at startup
CLICKUP_API_TOKEN=pk_... cargo run --release                # as smooth as it ships: judge frame rate here
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test
```
