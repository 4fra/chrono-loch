#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_DIR="$HOME/.local/bin"
ICON_DIR="$HOME/.local/share/icons/hicolor/scalable/apps"
APP_DIR="$HOME/.local/share/applications"

echo "Building ChronoLoch (release)..."
(cd "$REPO_ROOT" && cargo build --release)

mkdir -p "$BIN_DIR" "$ICON_DIR" "$APP_DIR"
install -m 755 "$REPO_ROOT/target/release/chrono-loch" "$BIN_DIR/chrono-loch"

cat > "$ICON_DIR/chrono-loch.svg" <<'EOF'
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128">
  <rect width="128" height="128" fill="#0A0A0A"/>
  <rect x="6" y="6" width="116" height="116" fill="none" stroke="#F5A623" stroke-width="6"/>
  <text x="64" y="82" text-anchor="middle" font-family="monospace" font-size="52" font-weight="700" fill="#F5A623">CL</text>
</svg>
EOF

cat > "$APP_DIR/chrono-loch.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=ChronoLoch
Comment=Utilitarian math and physics dungeon runner for Xournal++
Exec=$BIN_DIR/chrono-loch
Icon=chrono-loch
Terminal=false
Categories=Education;Science;Math;
EOF

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi

echo "Installed: $BIN_DIR/chrono-loch | $APP_DIR/chrono-loch.desktop"
