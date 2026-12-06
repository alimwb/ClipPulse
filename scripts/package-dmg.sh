#!/bin/sh
set -eu
cd "$(dirname "$0")/.."

./scripts/package.sh "${1:-native}"
temp="$(mktemp -d "${TMPDIR:-/tmp}/clippulse-dmg.XXXXXX")"
trap 'rm -rf "$temp"' EXIT
mkdir "$temp/payload"
/usr/bin/ditto dist/ClipPulse.app "$temp/payload/ClipPulse.app"
/bin/ln -s /Applications "$temp/payload/Applications"
/usr/bin/hdiutil create -quiet -fs HFS+ -format UDZO -volname ClipPulse \
    -srcfolder "$temp/payload" "$temp/ClipPulse.dmg"
/usr/bin/hdiutil verify -quiet "$temp/ClipPulse.dmg"
/bin/mv -f "$temp/ClipPulse.dmg" dist/ClipPulse.dmg
printf 'Built dist/ClipPulse.dmg\n'
