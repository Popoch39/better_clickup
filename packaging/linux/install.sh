#!/usr/bin/env bash
# Installs Better ClickUp for the current user, from the folder this script was unpacked with:
# the executable in ~/.local/bin, a desktop entry and its icons, so that the app shows in the
# launcher with its icon.
# PREFIX changes where it goes (PREFIX=/usr/local sudo ./install.sh for every user).
# ./install.sh --uninstall removes what it installed.
set -euo pipefail

app_id=io.github.popoch39.BetterClickUp
prefix=${PREFIX:-$HOME/.local}
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)

bin="$prefix/bin/better-clickup"
desktop_entry="$prefix/share/applications/$app_id.desktop"
icon_theme="$prefix/share/icons/hicolor"
icon_sizes=(16 32 48 64 128 256 512)

# Each icon of the hicolor theme, by its path, for install and removal alike.
icon_paths() {
  echo "$icon_theme/scalable/apps/$app_id.svg"
  for size in "${icon_sizes[@]}"; do
    echo "$icon_theme/${size}x${size}/apps/$app_id.png"
  done
}

# The launcher reads a cache of the theme, when there is one.
refresh_icon_cache() {
  if command -v gtk-update-icon-cache > /dev/null; then
    gtk-update-icon-cache -f -t "$icon_theme" > /dev/null 2>&1 || true
  fi
}

if [[ ${1:-} == --uninstall ]]; then
  rm -f "$bin" "$desktop_entry"
  icon_paths | xargs rm -f
  refresh_icon_cache
  echo "Better ClickUp removed from $prefix."
  exit 0
fi

install -Dm755 "$here/better-clickup" "$bin"
install -d "$(dirname "$desktop_entry")"
# The launcher does not read the PATH of a shell, so the entry names the executable in full.
sed "s|@EXEC@|$bin|" "$here/$app_id.desktop" > "$desktop_entry"
chmod 644 "$desktop_entry"
install -Dm644 "$here/icons/better-clickup.svg" "$icon_theme/scalable/apps/$app_id.svg"
for size in "${icon_sizes[@]}"; do
  install -Dm644 "$here/icons/better-clickup-$size.png" "$icon_theme/${size}x${size}/apps/$app_id.png"
done
refresh_icon_cache
if command -v update-desktop-database > /dev/null; then
  update-desktop-database "$(dirname "$desktop_entry")" || true
fi

echo "Better ClickUp installed in $bin."
case ":$PATH:" in
  *":$prefix/bin:"*) ;;
  *) echo "Add $prefix/bin to your PATH to start it with \`better-clickup\` from a terminal." ;;
esac
