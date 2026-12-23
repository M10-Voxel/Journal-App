#!/bin/sh
# Installs J-TerminaL for this user: the program in ~/.local/bin, its entry in the applications menu. It then starts in
# the background; from then on it starts with the desktop (~/.config/autostart, written by J-TerminaL itself).
# Again with a newer package: the old one is ended and replaced. Remove with `./install.sh --remove`.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
bin="${XDG_BIN_HOME:-$HOME/.local/bin}"
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
autostart="${XDG_CONFIG_HOME:-$HOME/.config}/autostart/j-terminal.desktop"

pkill -x j-terminal 2>/dev/null && sleep 1 || true
if [ "${1:-}" = "--remove" ]; then
  rm -f "$bin/j-terminal" "$apps/j-terminal.desktop" "$autostart"
  echo "J-TerminaL entfernt (das Journal bleibt erhalten)."
  exit 0
fi
mkdir -p "$bin" "$apps"
install -m 755 "$here/j-terminal" "$bin/j-terminal"
sed "s|^Exec=j-terminal|Exec=\"$bin/j-terminal\"|" "$here/j-terminal.desktop" > "$apps/j-terminal.desktop"
command -v update-desktop-database >/dev/null && update-desktop-database "$apps" 2>/dev/null || true
nohup "$bin/j-terminal" --background >/dev/null 2>&1 &
echo "J-TerminaL installiert in $bin und gestartet."
echo "Tastenkürzel: Strg+Leertaste (X11). Unter Wayland ein eigenes Systemkürzel auf \"$bin/j-terminal\" legen."
