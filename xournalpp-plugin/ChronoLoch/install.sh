#!/usr/bin/env bash
set -euo pipefail

SRC_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DST_DIR="${HOME}/.config/xournalpp/plugins/ChronoLoch"

mkdir -p "$DST_DIR"
cp "$SRC_DIR/plugin.ini" "$DST_DIR/plugin.ini"
cp "$SRC_DIR/main.lua" "$DST_DIR/main.lua"
echo "Installed ChronoLoch plugin to $DST_DIR"
