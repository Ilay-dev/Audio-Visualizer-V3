#!/usr/bin/env bash
set -euo pipefail

VERSION="3.1.1"
PKG_NAME="visualizer-v3"
ARCH="amd64"
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BIN_PATH="${1:-$ROOT_DIR/target/release/Visualizer-v3}"
OUT_DIR="${2:-$ROOT_DIR/dist}"

if [[ ! -f "$BIN_PATH" ]]; then
  echo "Error: compiled binary not found at $BIN_PATH" >&2
  exit 1
fi

STAGE_DIR="$(mktemp -d)"
trap 'rm -rf "$STAGE_DIR"' EXIT

PKG_DIR="$STAGE_DIR/${PKG_NAME}_${VERSION}_ubuntu-mint_${ARCH}"
mkdir -p \
  "$PKG_DIR/DEBIAN" \
  "$PKG_DIR/usr/bin" \
  "$PKG_DIR/usr/share/applications" \
  "$PKG_DIR/usr/share/icons/hicolor/256x256/apps" \
  "$PKG_DIR/usr/share/doc/$PKG_NAME"

install -m 755 "$BIN_PATH" "$PKG_DIR/usr/bin/visualizer-v3"
install -m 644 "$ROOT_DIR/packaging/linux/visualizer-v3.desktop" "$PKG_DIR/usr/share/applications/visualizer-v3.desktop"
install -m 644 "$ROOT_DIR/assets/icon.png" "$PKG_DIR/usr/share/icons/hicolor/256x256/apps/visualizer-v3.png"
install -m 644 "$ROOT_DIR/README.md" "$PKG_DIR/usr/share/doc/$PKG_NAME/README.md"

cat > "$PKG_DIR/DEBIAN/control" <<EOF
Package: $PKG_NAME
Version: $VERSION
Section: sound
Priority: optional
Architecture: $ARCH
Maintainer: Ilay-dev <198810265+Ilay-dev@users.noreply.github.com>
Depends: libpulse0, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libx11-xcb1, libxcursor1, libxrandr2, libxi6, libxext6, libxrender1, libxfixes3, libwayland-client0, libwayland-cursor0, libwayland-egl1, libvulkan1 | libegl1
Recommends: pipewire-pulse | pulseaudio, mesa-vulkan-drivers, libgl1-mesa-dri
Homepage: https://github.com/Ilay-dev/Audio-Visualizer-V3
Description: Real-time dual-window Audio Visualizer for Ubuntu and Linux Mint
 Visualizer v3 captures system audio or microphone input via PulseAudio/PipeWire
 and drives a separate display/projector window with 12 GPU shader modes,
 18 presets, low-end performance scaling, and one-time DE/EN language setup.
EOF

cat > "$PKG_DIR/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database /usr/share/applications >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t /usr/share/icons/hicolor >/dev/null 2>&1 || true
fi
exit 0
EOF
chmod 755 "$PKG_DIR/DEBIAN/postinst"

cat > "$PKG_DIR/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database /usr/share/applications >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t /usr/share/icons/hicolor >/dev/null 2>&1 || true
fi
exit 0
EOF
chmod 755 "$PKG_DIR/DEBIAN/postrm"

mkdir -p "$OUT_DIR"
DEB_PATH="$OUT_DIR/${PKG_NAME}_${VERSION}_ubuntu-mint_${ARCH}.deb"
dpkg-deb --build --root-owner-group "$PKG_DIR" "$DEB_PATH"
echo "Built Debian package: $DEB_PATH"
