#!/usr/bin/env bash
# Static verification of a built .ipk (no TV needed).
# Usage: scripts/verify-ipk.sh <file.ipk>      GLIBC_MAX=2.17 (default) is the highest glibc symbol allowed.
set -euo pipefail

ipk="${1:?usage: verify-ipk.sh <file.ipk>}"
max_glibc="${GLIBC_MAX:-2.17}"
fail() { echo "VERIFY FAILED: $*" >&2; exit 1; }

[ -f "$ipk" ] || fail "no such file: $ipk"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
abs="$(cd "$(dirname "$ipk")" && pwd)/$(basename "$ipk")"

( cd "$work" && ar x "$abs" ) || fail "not an ar archive"
for m in debian-binary control.tar.gz data.tar.gz; do
  [ -f "$work/$m" ] || fail "archive member missing: $m"
done
echo "ar members: $(cd "$work" && ls | tr '\n' ' ')"

mkdir "$work/data" "$work/control"
tar -xzf "$work/data.tar.gz" -C "$work/data" || fail "data.tar.gz unreadable"
tar -xzf "$work/control.tar.gz" -C "$work/control" || fail "control.tar.gz unreadable"
control="$(find "$work/control" -name control -type f | head -n1)"
[ -n "$control" ] || fail "no control file"
echo "--- control ---"; cat "$control"; echo "---------------"

appdir="$(find "$work/data/usr/palm/applications" -mindepth 1 -maxdepth 1 -type d | head -n1)"
[ -n "$appdir" ] || fail "no app directory under usr/palm/applications"
[ -f "$appdir/appinfo.json" ] || fail "appinfo.json missing"
python3 -c 'import json,sys; json.load(open(sys.argv[1]))' "$appdir/appinfo.json" || fail "appinfo.json is not valid JSON"
grep -q '"type": *"native"' "$appdir/appinfo.json" || fail "appinfo.json type is not native"
main="$(sed -n 's/.*"main": *"\([^"]*\)".*/\1/p' "$appdir/appinfo.json" | head -n1)"
[ -n "$main" ] && [ -f "$appdir/$main" ] || fail "main binary '$main' missing"
[ -x "$appdir/$main" ] || fail "main binary is not executable in the archive"
for icon in icon.png largeIcon.png; do [ -f "$appdir/$icon" ] || fail "$icon missing"; done

bin="$appdir/$main"
hdr="$(readelf -h "$bin")" || fail "binary is not an ELF file"
echo "$hdr" | grep -q 'Class: *ELF32' || fail "binary is not ELF32"
echo "$hdr" | grep -Eq 'Machine: *ARM' || fail "binary is not ARM"
echo "interpreter: $(readelf -l "$bin" 2>/dev/null | sed -n 's/.*Requesting program interpreter: \(.*\)\]/\1/p')"
echo "needed libs: $(readelf -d "$bin" 2>/dev/null | sed -n 's/.*Shared library: \[\(.*\)\]/\1/p' | tr '\n' ' ')"
echo "float ABI attribute: $(readelf -A "$bin" 2>/dev/null | grep -E 'Tag_ABI_VFP_args|Tag_FP_arch|Tag_CPU_arch:' | tr -s ' ' | tr '\n' ';')"

# --- float ABI, loader and dependency checks (EXPECT_FLOAT=soft|hard|any, default any) ---
expect_float="${EXPECT_FLOAT:-any}"
flags_line="$(echo "$hdr" | grep 'Flags:' || true)"
interp="$(readelf -l "$bin" 2>/dev/null | sed -n 's/.*Requesting program interpreter: \(.*\)\]/\1/p')"
echo "ELF flags: $flags_line"
case "$expect_float" in
  soft)
    echo "$flags_line" | grep -q 'soft-float ABI' || fail "expected a SOFT-float ELF (EABI5 soft-float), got: $flags_line"
    [ "$interp" = "/lib/ld-linux.so.3" ] || fail "expected interpreter /lib/ld-linux.so.3 (the TV has no ld-linux-armhf), got: ${interp:-none}"
    ;;
  hard)
    echo "$flags_line" | grep -q 'hard-float ABI' || fail "expected a hard-float ELF, got: $flags_line"
    ;;
  any) ;;
  *) fail "unknown EXPECT_FLOAT=$expect_float" ;;
esac
# Only libraries every webOS 4 userland has by definition (libc family). SDL2/EGL/GLES are
# dlopen'ed at run time (decision D-01); a NEEDED entry for them would be a regression.
allowed='^(libc\.so\.6|libm\.so\.6|libdl\.so\.2|libpthread\.so\.0|librt\.so\.1|libgcc_s\.so\.1|ld-linux\.so\.3|ld-linux-armhf\.so\.3)$'
for lib in $(readelf -d "$bin" 2>/dev/null | sed -n 's/.*Shared library: \[\(.*\)\]/\1/p'); do
  echo "$lib" | grep -Eq "$allowed" || fail "unexpected NEEDED library: $lib"
done
# Stage 2 must really contain the UI, not just the Stage 1 probe.
if command -v strings >/dev/null 2>&1; then
  strings -a "$bin" | grep -q 'libSDL2-2.0.so.0' || fail "binary does not reference libSDL2-2.0.so.0 (is this still the probe?)"
  strings -a "$bin" | grep -q 'glDrawArrays' || fail "binary does not reference GLES2 entry points"
  echo "UI markers present (SDL2 + GLES2 symbol names)"
fi
echo "appinfo main = $main ; launcher binary present and executable"

top="$(readelf --dyn-syms -W "$bin" 2>/dev/null | grep -o 'GLIBC_[0-9][0-9.]*' | sed 's/GLIBC_//' | sort -Vu | tail -n1 || true)"
echo "highest glibc symbol version required: ${top:-none}"
if [ -n "$top" ]; then
  higher="$(printf '%s\n%s\n' "$max_glibc" "$top" | sort -V | tail -n1)"
  [ "$higher" = "$max_glibc" ] || fail "binary needs glibc $top > allowed $max_glibc"
fi
echo "VERIFY OK: $ipk"
