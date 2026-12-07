#!/usr/bin/env bash
# Builds the installable .ipk from a staged app directory.
# Usage: scripts/package-ipk.sh <app-dir> <out-dir> [variant]
#   PACKAGER=auto   (default) try LG's ares-package, fall back to the built-in packer
#   PACKAGER=ares   ares-package only (fail if it is missing or fails)
#   PACKAGER=manual built-in packer only
# The output is <out-dir>/<id>_<version>[_<variant>].ipk and <out-dir>/PACKAGER_USED.txt.
set -euo pipefail

appdir="${1:?usage: package-ipk.sh <app-dir> <out-dir> [variant]}"
outdir="${2:?usage: package-ipk.sh <app-dir> <out-dir> [variant]}"
variant="${3:-}"
packager="${PACKAGER:-auto}"

[ -f "$appdir/appinfo.json" ] || { echo "no appinfo.json in $appdir" >&2; exit 1; }
id="$(sed -n 's/.*"id": *"\([^"]*\)".*/\1/p' "$appdir/appinfo.json" | head -n1)"
version="$(sed -n 's/.*"version": *"\([^"]*\)".*/\1/p' "$appdir/appinfo.json" | head -n1)"
title="$(sed -n 's/.*"title": *"\([^"]*\)".*/\1/p' "$appdir/appinfo.json" | head -n1)"
[ -n "$id" ] && [ -n "$version" ] || { echo "cannot read id/version from appinfo.json" >&2; exit 1; }

mkdir -p "$outdir"
final="$outdir/${id}_${version}${variant:+_$variant}.ipk"
rm -f "$final"

pack_with_ares() {
  local tmp; tmp="$(mktemp -d)"
  if ares-package --no-minify "$appdir" -o "$tmp"; then
    local made; made="$(ls "$tmp"/*.ipk 2>/dev/null | head -n1 || true)"
    if [ -n "$made" ]; then mv "$made" "$final"; rm -rf "$tmp"; return 0; fi
  fi
  rm -rf "$tmp"
  return 1
}

# Debian/opkg-style archive: ar( debian-binary, control.tar.gz, data.tar.gz ).
# Layout mirrors what ares-package writes; NOT verified on a TV (see HANDOFF/KNOWN_ISSUES.md).
pack_manual() {
  local work; work="$(mktemp -d)"
  mkdir -p "$work/control" "$work/data/usr/palm/applications/$id" "$work/data/usr/palm/packages/$id"
  cp -a "$appdir/." "$work/data/usr/palm/applications/$id/"
  printf '{"app":"%s","id":"%s","loadable":true,"version":"%s"}\n' "$id" "$id" "$version" \
    > "$work/data/usr/palm/packages/$id/packageinfo.json"
  local size_kb; size_kb="$(du -sk "$work/data" | cut -f1)"
  {
    echo "Package: $id"
    echo "Version: $version"
    echo "Section: misc"
    echo "Priority: optional"
    echo "Architecture: all"
    echo "Installed-Size: $size_kb"
    echo "Maintainer: N/A <nobody@example.com>"
    echo "Description: ${title:-$id}"
    echo "webOS-Package-Format-Version: 2"
    echo "webOS-Packager-Version: netfiles-manual-1"
  } > "$work/control/control"
  printf '2.0\n' > "$work/debian-binary"
  (cd "$work/control" && tar --owner=0 --group=0 --numeric-owner -czf "$work/control.tar.gz" ./control)
  (cd "$work/data" && tar --owner=0 --group=0 --numeric-owner -czf "$work/data.tar.gz" ./usr)
  local abs_final; abs_final="$(cd "$(dirname "$final")" && pwd)/$(basename "$final")"
  (cd "$work" && ar rcD "$abs_final" debian-binary control.tar.gz data.tar.gz)
  rm -rf "$work"
}

used=""
case "$packager" in
  ares)
    command -v ares-package >/dev/null || { echo "ares-package not found" >&2; exit 1; }
    pack_with_ares || { echo "ares-package failed" >&2; exit 1; }
    used="ares-package" ;;
  manual)
    pack_manual; used="manual" ;;
  auto)
    if command -v ares-package >/dev/null && pack_with_ares; then
      used="ares-package"
    else
      echo "WARNING: ares-package unavailable or failed; using the built-in packer" >&2
      pack_manual; used="manual (fallback)"
    fi ;;
  *) echo "unknown PACKAGER=$packager" >&2; exit 1 ;;
esac

echo "$used" > "$outdir/PACKAGER_USED.txt"
echo "built $final using $used"
ls -l "$final"
