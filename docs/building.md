# Building from source

Most people install a release instead: see [install.md](install.md).

## Requirements

- Rust 1.100.0, selected by `rust-toolchain.toml` (gpui 0.3.0 does not build on older toolchains).
- Linux with a Wayland or X11 session and a Vulkan-capable GPU driver.

System packages needed to build and run on Linux (Arch names):

```sh
sudo pacman -S --needed gcc pkgconf fontconfig wayland libxkbcommon libxcb libxkbcommon-x11 vulkan-icd-loader
```

## Build and run

```sh
git clone https://github.com/Popoch39/better_clickup.git
cd better_clickup
cargo run -p better_clickup --release
```

## Sign in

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

## Configuration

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

- [`crates/clickup`](../crates/clickup): the ClickUp API client library. It has no UI dependency.
- [`crates/better_clickup`](../crates/better_clickup): the desktop app, built with gpui through
  [gpui-kit](https://github.com/longbridge/gpui-kit).

[`GLOSSARY.md`](../GLOSSARY.md) defines the vocabulary used in the code, and
[`docs/adr/`](adr) records the design decisions.

## Development

```sh
make dev                                                     # the app, with the configuration of .env, hot reloaded
make dev PROFILE=release                                     # the same on a release build, without hot reload
cargo run -p better_clickup                                  # open the window
CLICKUP_API_TOKEN=pk_... cargo run -p better_clickup --release   # as smooth as it ships: judge frame rate here
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test
```

Debug builds show the frame rate in a corner of the window.

### Hot reload

The `hot-reload` feature patches view and component renders into the running app, without a
restart and without losing its state. It needs the Dioxus CLI, at the version gpui's `subsecond`
dependency pins:

```sh
cargo install dioxus-cli@0.7.10 --locked
touch crates/better_clickup/src/main.rs
DX_TELEMETRY_ENABLED=false dx serve --hot-patch --linux -p better_clickup --features hot-reload
```

The `touch` makes cargo link the app again, which dx reads the arguments of: without it, a launch
with no change since the last build fails with "Missing linker args for fat link", as dx 0.7.10
looks for cargo's fingerprints where cargo 1.100 no longer keeps them. `make dev` does it.

The first build takes several minutes; then every save patches the app in about the time an
incremental build of `better_clickup` takes. A change to a custom `Element`'s layout or paint
phases, or to the fields of a struct, still needs a restart. gpui compiles the feature in debug
builds only.

Releases are cut from tags by GitHub Actions: see [releasing.md](releasing.md).
