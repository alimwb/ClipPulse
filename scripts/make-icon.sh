#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
temp="$(mktemp -d "${TMPDIR:-/tmp}/clippulse-icon.XXXXXX")"
trap 'rm -rf "$temp"' EXIT
xcrun swiftc -module-cache-path "$temp/ModuleCache" scripts/draw-icon.swift -o "$temp/draw-icon"
"$temp/draw-icon" assets/ClipPulse.png assets/ClipPulse.icns
