#!/bin/sh
# Installs the latest release of Better ClickUp on Linux or macOS:
#
#   curl -fsSL https://raw.githubusercontent.com/Popoch39/better_clickup/main/install.sh | sh
#
# Linux: the executable in ~/.local/bin and an entry in the application launcher (PREFIX changes
# where). macOS: Better ClickUp.app in /Applications, or ~/Applications when that is not writable.
# BETTER_CLICKUP_VERSION=0.1.0 installs that release instead of the latest one. Every download is
# checked against the SHA256SUMS of its release.
set -eu

repo=Popoch39/better_clickup

fail() {
  echo "install.sh: $*" >&2
  exit 1
}

need() {
  command -v "$1" > /dev/null 2>&1 || fail "$1 is needed to install Better ClickUp."
}

latest_version() {
  curl -fsSL "https://api.github.com/repos/$repo/releases/latest" |
    sed -n 's/.*"tag_name": *"v\{0,1\}\([^"]*\)".*/\1/p' |
    head -n 1
}

sha256() {
  if command -v sha256sum > /dev/null 2>&1; then
    sha256sum "$1" | cut -d ' ' -f 1
  else
    shasum -a 256 "$1" | cut -d ' ' -f 1
  fi
}

# Downloads the package $1 of the release into the working folder, and checks it.
download() {
  base="https://github.com/$repo/releases/download/v$version"
  echo "Downloading $1…"
  curl -fL --progress-bar -o "$1" "$base/$1" || fail "no package $1 in release $version."
  curl -fsSL -o SHA256SUMS "$base/SHA256SUMS"
  expected=$(awk -v name="$1" '$2 == name { print $1 }' SHA256SUMS)
  [ -n "$expected" ] || fail "SHA256SUMS of release $version does not list $1."
  [ "$(sha256 "$1")" = "$expected" ] || fail "$1 does not match its checksum: not installed."
}

install_linux() {
  case $(uname -m) in
    x86_64 | amd64) target=x86_64-unknown-linux-gnu ;;
    aarch64 | arm64) target=aarch64-unknown-linux-gnu ;;
    *) fail "no package for $(uname -m) yet: see the README to build from source." ;;
  esac
  name="better-clickup-$version-$target"
  download "$name.tar.gz"
  tar -xzf "$name.tar.gz"
  "./$name/install.sh"
}

install_macos() {
  need hdiutil
  name="better-clickup-$version-macos-universal"
  download "$name.dmg"
  applications=/Applications
  [ -w "$applications" ] || applications="$HOME/Applications"
  mkdir -p "$applications"
  hdiutil attach -nobrowse -quiet -mountpoint "$work/volume" "$name.dmg"
  rm -rf "$applications/Better ClickUp.app"
  cp -R "$work/volume/Better ClickUp.app" "$applications/"
  hdiutil detach -quiet "$work/volume"
  echo "Better ClickUp installed in $applications."
}

need curl
need tar
version=${BETTER_CLICKUP_VERSION:-$(latest_version)}
[ -n "$version" ] || fail "could not find the latest release on GitHub."

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"

echo "Installing Better ClickUp $version."
case $(uname -s) in
  Linux) install_linux ;;
  Darwin) install_macos ;;
  *) fail "this script installs on Linux and macOS; on Windows, see docs/install.md." ;;
esac
