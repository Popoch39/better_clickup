# Development shortcuts. `make dev` builds both binaries, starts the Gateway with the
# configuration of .env, waits until it listens, runs the app, and stops the Gateway when the
# app quits. `make dev PROFILE=release` does the same on release builds.
# When .env sets no GATEWAY_PUBLIC_URL, `make dev` opens a cloudflared quick tunnel to the
# Gateway and gives it the tunnel URL, so that ClickUp webhooks reach it and the app gets Change
# notices pushed; without cloudflared, the app falls back to polling.

SHELL := bash
PROFILE ?= debug
GATEWAY_PORT ?= 8920
TARGET_DIR := $(or $(CARGO_TARGET_DIR),target)

ifeq ($(PROFILE),release)
CARGO_PROFILE := --release
else
CARGO_PROFILE :=
endif

BIN := $(TARGET_DIR)/$(PROFILE)
TUNNEL_LOG := $(TARGET_DIR)/tunnel.log

.PHONY: dev build gateway app

dev: build
	@set -a; [ -f .env ] && . ./.env; set +a; \
	pids=(); \
	trap 'kill $${pids[@]} 2>/dev/null; wait $${pids[@]} 2>/dev/null' EXIT; \
	trap 'exit 130' INT TERM; \
	if [ -z "$${GATEWAY_PUBLIC_URL:-}" ]; then \
	  url=; \
	  if command -v cloudflared >/dev/null; then \
	    cloudflared tunnel --no-autoupdate --url http://127.0.0.1:$(GATEWAY_PORT) >$(TUNNEL_LOG) 2>&1 & pids+=($$!); \
	    for _ in $$(seq 150); do \
	      url=$$(grep -om1 'https://[a-z0-9-]*\.trycloudflare\.com' $(TUNNEL_LOG)); \
	      [ -n "$$url" ] && break; \
	      kill -0 $${pids[-1]} 2>/dev/null || break; \
	      sleep 0.1; \
	    done; \
	  fi; \
	  if [ -n "$$url" ]; then \
	    export GATEWAY_PUBLIC_URL=$$url; echo "Tunnel to the Gateway: $$url"; \
	  else \
	    echo "warning: no tunnel (cloudflared missing or failed, see $(TUNNEL_LOG)); the app polls ClickUp instead of getting pushed changes" >&2; \
	  fi; \
	fi; \
	$(BIN)/gateway & gateway=$$!; pids+=($$gateway); \
	for _ in $$(seq 50); do \
	  (exec 3<>/dev/tcp/127.0.0.1/$(GATEWAY_PORT)) 2>/dev/null && break; \
	  kill -0 $$gateway 2>/dev/null || exit 1; \
	  sleep 0.1; \
	done; \
	$(BIN)/better_clickup

build:
	cargo build $(CARGO_PROFILE) -p gateway -p better_clickup

gateway:
	@set -a; [ -f .env ] && . ./.env; set +a; cargo run $(CARGO_PROFILE) -p gateway

app:
	cargo run $(CARGO_PROFILE) -p better_clickup
