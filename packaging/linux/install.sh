#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [[ "${EUID:-$(id -u)}" -eq 0 ]]; then
  PREFIX="/usr/local"
  BIN_DIR="$PREFIX/bin"
  APP_DIR="/usr/share/applications"
  ICON_DIR="/usr/share/icons/hicolor/256x256/apps"
  EXEC_PATH="$BIN_DIR/visualizer-v3"
else
  PREFIX="${HOME}/.local"
  BIN_DIR="$PREFIX/bin"
  APP_DIR="${XDG_DATA_HOME:-${HOME}/.local/share}/applications"
  ICON_DIR="${XDG_DATA_HOME:-${HOME}/.local/share}/icons/hicolor/256x256/apps"
  EXEC_PATH="$BIN_DIR/visualizer-v3"
fi

mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR"
install -m 755 "$SCRIPT_DIR/visualizer-v3" "$BIN_DIR/visualizer-v3"
install -m 644 "$SCRIPT_DIR/visualizer-v3.png" "$ICON_DIR/visualizer-v3.png"
sed "s|^Exec=.*|Exec=$EXEC_PATH|" "$SCRIPT_DIR/visualizer-v3.desktop" > "$APP_DIR/visualizer-v3.desktop"
chmod 644 "$APP_DIR/visualizer-v3.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$(dirname "$(dirname "$ICON_DIR")")" >/dev/null 2>&1 || true
fi

echo "Installed Visualizer v3 to $EXEC_PATH"
echo "Desktop entry: $APP_DIR/visualizer-v3.desktop"
