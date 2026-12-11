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

The app talks to ClickUp directly (ADR 0006). Signing in keeps the credential, an Access Token or
a Personal API Token, in the system keyring (the Secret Service on Linux, such as GNOME Keyring or
KWallet), so the next launch opens signed in. Signing out, or a credential ClickUp refuses,
removes it; without a keyring, the Session lasts for the launch only. `CLICKUP_API_TOKEN` holds a
Personal API Token to sign in with at startup, instead of restoring the Session.
`CLICKUP_API_BASE_URL` replaces the ClickUp API root (`https://api.clickup.com/api`), to run
against a simulated server.

Signing in through ClickUp OAuth needs an OAuth App (ADR 0002): in ClickUp, a Workspace owner or
admin opens Settings → Apps → Create new app, and gives `http://127.0.0.1:8919/callback` as its
redirect URL. `CLICKUP_CLIENT_ID` and `CLICKUP_CLIENT_SECRET` hold the client id and the client
secret ClickUp then shows. Without them, only the Personal API Token signs in.

The board refreshes by polling ClickUp (ADR 0003): every 5 seconds while the window has the focus,
the whole board every minute and when the window regains focus.

```sh
make dev                                                                       # the app, with the configuration of .env
make dev PROFILE=release                                                       # the same on a release build
cargo run -p better_clickup                                                    # open the window
CLICKUP_API_TOKEN=pk_... cargo run -p better_clickup                          # sign in at startup
CLICKUP_API_TOKEN=pk_... cargo run -p better_clickup --release                # as smooth as it ships: judge frame rate here
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test
```
