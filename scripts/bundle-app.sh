#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
"$ROOT/scripts/build-core.sh"
swift build -c release --package-path "$ROOT/apps/macos"
BIN="$(swift build -c release --package-path "$ROOT/apps/macos" --show-bin-path)"

APP="$ROOT/build/Strata.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN/Strata" "$APP/Contents/MacOS/Strata"
# SwiftPM resource bundles (text catalogs); Bundle.module finds them in Contents/Resources.
for b in "$BIN"/*.bundle; do cp -R "$b" "$APP/Contents/Resources/"; done
cp "$ROOT/target/release/strata-mcp" "$APP/Contents/MacOS/strata-mcp"
cp "$ROOT/apps/macos/Resources/Info.plist" "$APP/Contents/Info.plist"
codesign --force --deep -s - "$APP"
echo "Built $APP"
