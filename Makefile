# Development shortcuts. `make dev` runs the app with the configuration of .env (the OAuth App,
# a Personal API Token to sign in with); `make dev PROFILE=release` does the same on a release
# build. `make app` runs it without .env.

SHELL := bash
PROFILE ?= debug

ifeq ($(PROFILE),release)
CARGO_PROFILE := --release
else
CARGO_PROFILE :=
endif

.PHONY: dev app

dev:
	@set -a; [ -f .env ] && . ./.env; set +a; cargo run $(CARGO_PROFILE) -p better_clickup

app:
	cargo run $(CARGO_PROFILE) -p better_clickup
