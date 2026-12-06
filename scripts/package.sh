#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=13.0
app=dist/ClipPulse.app
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"

case "${1:-native}" in
    native)
        cargo build --release --locked --offline
        cp target/release/clippulse "$app/Contents/MacOS/clippulse"
        ;;
    universal)
        cargo build --release --locked --offline --target aarch64-apple-darwin --target x86_64-apple-darwin
        lipo -create target/aarch64-apple-darwin/release/clippulse target/x86_64-apple-darwin/release/clippulse -output "$app/Contents/MacOS/clippulse"
        ;;
    *) printf 'Usage: %s [native|universal]\n' "$0" >&2; exit 2 ;;
esac
cp Info.plist "$app/Contents/Info.plist"
cp assets/ClipPulse.icns assets/ClipPulse.png "$app/Contents/Resources/"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
printf 'Built %s\n' "$app"
