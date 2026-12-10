# Depend on gpui-kit from a pinned git revision

The UI is built on the official `gpui` 0.3.0 with the components of `gpui-kit` (formerly gpui-component). The `gpui-kit` 0.13.0 release on crates.io still targets a fork of gpui (`gpui-pre`), while its `main` branch already pins the official `gpui = "=0.3.0"`, so we depend on `gpui-kit` by git with a fixed `rev` rather than on crates.io. Plain `gpui` was rejected because it ships no text input or other ready-made components; tracking the `main` branch without a `rev` was rejected because it moves several times a day.

## Consequences

- Switch back to a crates.io version as soon as a `gpui-kit` release pins the official `gpui`.
- Bumping the `rev` is a deliberate change: `gpui-kit` decides which `gpui` version we build against.
