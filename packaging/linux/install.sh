#!/usr/bin/env bash
# Installs Better ClickUp for the current user, from the folder this script was unpacked with:
# the executable in ~/.local/bin and a desktop entry, so that the app shows in the launcher.
# PREFIX changes where it goes (PREFIX=/usr/local sudo ./install.sh for every user).
# ./install.sh --uninstall removes what it installed.
set -euo pipefail

app_id=io.github.popoch39.BetterClickUp
prefix=${PREFIX:-$HOME/.local}
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)

bin="$prefix/bin/better-clickup"
desktop_entry="$prefix/share/applications/$app_id.desktop"

if [[ ${1:-} == --uninstall ]]; then
  rm -f "$bin" "$desktop_entry"
  echo "Better ClickUp removed from $prefix."
  exit 0
fi

install -Dm755 "$here/better-clickup" "$bin"
install -d "$(dirname "$desktop_entry")"
# The launcher does not read the PATH of a shell, so the entry names the executable in full.
sed "s|@EXEC@|$bin|" "$here/$app_id.desktop" > "$desktop_entry"
chmod 644 "$desktop_entry"
if command -v update-desktop-database > /dev/null; then
  update-desktop-database "$(dirname "$desktop_entry")" || true
fi

echo "Better ClickUp installed in $bin."
case ":$PATH:" in
  *":$prefix/bin:"*) ;;
  *) echo "Add $prefix/bin to your PATH to start it with \`better-clickup\` from a terminal." ;;
esac
