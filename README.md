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

```sh
cargo run                                                # open the window
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test
```
