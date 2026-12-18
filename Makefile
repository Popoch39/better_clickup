# Development shortcuts. `make dev` runs the app with the configuration of .env (the OAuth App,
# a Personal API Token to sign in with), under `dx serve --hot-patch` so every save patches the
# running app (see docs/building.md); `make dev PROFILE=release` runs a release build with the
# same configuration, without hot reload, which gpui only compiles in debug builds. `make app`
# runs it without .env.
#
# Touching main.rs makes cargo link the app again: dx 0.7.10 reads the arguments of that link for
# its first build, and its own way of forcing it looks for cargo's fingerprints where cargo 1.100
# no longer keeps them, so a launch with no change since the last build failed with "Missing
# linker args for fat link".

SHELL := bash
PROFILE ?= debug

ifeq ($(PROFILE),release)
CARGO_PROFILE := --release
DEV_RUN := cargo run --release -p better_clickup
else
CARGO_PROFILE :=
DEV_RUN := touch crates/better_clickup/src/main.rs && DX_TELEMETRY_ENABLED=false dx serve --hot-patch --linux -p better_clickup --features hot-reload
endif

.PHONY: dev app

dev:
	@set -a; [ -f .env ] && . ./.env; set +a; $(DEV_RUN)

app:
	cargo run $(CARGO_PROFILE) -p better_clickup
