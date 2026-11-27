#!/usr/bin/env bash
set -euo pipefail

if [[ "${EUID:-$(id -u)}" -eq 0 ]]; then
  rm -f /usr/local/bin/visualizer-v3 \
        /usr/share/applications/visualizer-v3.desktop \
        /usr/share/icons/hicolor/256x256/apps/visualizer-v3.png
else
  rm -f "${HOME}/.local/bin/visualizer-v3" \
        "${XDG_DATA_HOME:-${HOME}/.local/share}/applications/visualizer-v3.desktop" \
        "${XDG_DATA_HOME:-${HOME}/.local/share}/icons/hicolor/256x256/apps/visualizer-v3.png"
fi

echo "Uninstalled Visualizer v3."
