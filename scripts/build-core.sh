#!/usr/bin/env bash
# Builds the Rust core, generates the Swift bindings and assembles the XCFramework.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"

export MACOSX_DEPLOYMENT_TARGET=15.0
cargo build --release -p strata-ffi -p strata-mcp

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
GEN="$TMP/gen"
HEADERS="$TMP/headers"
mkdir -p "$GEN" "$HEADERS"

# uniffi 0.33 generates from the staticlib.
cargo run --release -p strata-ffi --bin uniffi-bindgen -- generate \
  --library target/release/libstrata_ffi.a --language swift --out-dir "$GEN"

BINDINGS="$ROOT/apps/macos/Sources/StrataBindings"
FRAMEWORKS="$ROOT/apps/macos/Frameworks"
rm -rf "$BINDINGS" "$FRAMEWORKS/StrataFFI.xcframework"
mkdir -p "$BINDINGS" "$FRAMEWORKS"

cp "$GEN/strata_ffi.swift" "$BINDINGS/"
cp "$GEN/strata_ffiFFI.h" "$HEADERS/"
cp "$GEN/strata_ffiFFI.modulemap" "$HEADERS/module.modulemap"

xcodebuild -create-xcframework \
  -library target/release/libstrata_ffi.a \
  -headers "$HEADERS" \
  -output "$FRAMEWORKS/StrataFFI.xcframework"
