#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
"$ROOT/scripts/build-core.sh"
swift build -c release --package-path "$ROOT/apps/macos"
BIN="$(swift build -c release --package-path "$ROOT/apps/macos" --show-bin-path)"

APP="$ROOT/build/Strata.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS"
cp "$BIN/Strata" "$APP/Contents/MacOS/Strata"
cp "$ROOT/target/release/strata-mcp" "$APP/Contents/MacOS/strata-mcp"
cp "$ROOT/apps/macos/Resources/Info.plist" "$APP/Contents/Info.plist"
codesign --force --deep -s - "$APP"
echo "Built $APP"
