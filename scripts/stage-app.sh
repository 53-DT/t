#!/usr/bin/env bash
# Assembles the webOS app directory (appinfo.json + icons + binary).
# Usage: scripts/stage-app.sh <armv7-binary> <staging-dir>
# Result: <staging-dir>/<app-id>/ ready for ares-package (or scripts/package-ipk.sh).
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
bin="${1:?usage: stage-app.sh <binary> <staging-dir>}"
out="${2:?usage: stage-app.sh <binary> <staging-dir>}"

[ -f "$bin" ] || { echo "binary not found: $bin" >&2; exit 1; }
version="$(sed -n 's/^version *= *"\(.*\)"$/\1/p' "$here/Cargo.toml" | head -n1)"
[ -n "$version" ] || { echo "cannot read version from Cargo.toml" >&2; exit 1; }
id="$(sed -n 's/.*"id": *"\([^"]*\)".*/\1/p' "$here/platform/webos/appinfo.json" | head -n1)"
main="$(sed -n 's/.*"main": *"\([^"]*\)".*/\1/p' "$here/platform/webos/appinfo.json" | head -n1)"
[ -n "$id" ] && [ -n "$main" ] || { echo "cannot read id/main from appinfo.json" >&2; exit 1; }

appdir="$out/$id"
rm -rf "$appdir"
mkdir -p "$appdir"
sed "s/@VERSION@/$version/" "$here/platform/webos/appinfo.json" > "$appdir/appinfo.json"
cp "$here/platform/webos/icon.png" "$here/platform/webos/largeIcon.png" "$appdir/"
install -m 755 "$bin" "$appdir/$main"

echo "staged $id $version in $appdir"
ls -l "$appdir"
