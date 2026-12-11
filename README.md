# Better ClickUp

A native desktop client for ClickUp, built with Rust and [gpui](https://www.gpui.rs/) through
[gpui-kit](https://github.com/longbridge/gpui-kit). See `GLOSSARY.md` for the vocabulary and
`docs/adr/` for the decisions.

## Layout

- `crates/clickup`: the ClickUp API client library. It has no UI dependency.
- `crates/better_clickup`: the desktop binary.
- `crates/gateway`: the Gateway (ADR 0004), an axum server, as a library and a binary.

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
CLICKUP_CLIENT_ID=... CLICKUP_CLIENT_SECRET=... cargo run -p better_clickup   # open the window, OAuth enabled
CLICKUP_API_TOKEN=pk_... cargo run -p better_clickup                          # sign in at startup
CLICKUP_API_TOKEN=pk_... cargo run -p better_clickup --release                # as smooth as it ships: judge frame rate here
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test
```

### Gateway

The Gateway reads its configuration from the environment: `GATEWAY_STORE_PATH` names the SQLite
file of its store (created when missing), `GATEWAY_ENCRYPTION_KEY` holds the key the ClickUp
credentials are encrypted with (64 hexadecimal digits, generated once with `openssl rand -hex 32`:
another key makes the stored credentials unreadable),
`GATEWAY_CLICKUP_BASE_URL` replaces the ClickUp API root (`https://api.clickup.com/api`) and
`GATEWAY_LISTEN_ADDRESS` the address it listens on (`127.0.0.1:8920`).
A Session lasts `GATEWAY_SESSION_LIFETIME_SECONDS` after its last use (30 days), and every
`GATEWAY_SESSION_PURGE_INTERVAL_SECONDS` (every hour) expired Sessions are deleted with their
credential.
Each Session may make `GATEWAY_SESSION_RATE_LIMIT_REQUESTS` requests (200) per
`GATEWAY_SESSION_RATE_LIMIT_WINDOW_SECONDS` seconds (60); beyond that, the Gateway answers 429
until the window ends.
`GATEWAY_PUBLIC_URL` is the HTTPS URL ClickUp reaches the Gateway at: with it, opening a stream of
Change notices registers a webhook delivering to `<public URL>/webhooks/clickup`; without it the
Gateway registers no webhook and answers that push is unavailable. Locally, give it a tunnel URL.
A webhook is deleted at ClickUp once no stream of its user and Workspace has been open for
`GATEWAY_WEBHOOK_IDLE_DELAY_SECONDS` (15 minutes), and when its user signs out or a Session of its
user expires; a deletion ClickUp fails is retried at the next purge.

```sh
GATEWAY_STORE_PATH=gateway.sqlite GATEWAY_ENCRYPTION_KEY=... cargo run -p gateway
```
