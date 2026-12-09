#!/usr/bin/env bash
# Static consistency checks for the repository (no Rust toolchain needed).
# Usage: bash scripts/check-repo.sh
set -uo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
bad=0
ok()   { echo "ok    $*"; }
err()  { echo "FAIL  $*"; bad=$((bad+1)); }

# 1. required files
required=(
  .github/workflows/build.yml .cargo/config.toml .gitignore .gitattributes
  Cargo.toml Cargo.lock rust-toolchain.toml manifest.json README.md LICENSE LICENSE.LGPL
  platform/webos/appinfo.json platform/webos/icon.png platform/webos/largeIcon.png
  src/main.rs src/dl.rs src/elf.rs src/probe.rs src/app.rs src/input.rs src/logger.rs src/selftest.rs
  src/text/mod.rs src/text/bidi.rs src/text/arabic.rs src/text/arabic_tables.rs src/text/shape.rs
  src/ui/mod.rs src/ui/theme.rs src/ui/nav.rs src/ui/dialog.rs src/ui/keyboard.rs
  src/backend/mod.rs src/backend/util.rs src/backend/local.rs src/backend/fake.rs
  src/screens/mod.rs src/screens/home.rs src/screens/browser.rs src/screens/textdemo.rs
  src/gfx/font.rs assets/font/ui_glyphs.bin HANDOFF/STAGE3A_HANDOFF.md
  src/platform/mod.rs src/platform/sdl.rs src/gfx/mod.rs src/gfx/gl.rs src/gfx/renderer.rs
  assets/font/ui_atlas.a8 tools/gen-font-atlas.py THIRD_PARTY.md HANDOFF/STAGE2_HANDOFF.md
  assets/icons.json assets/lang/index.json assets/lang/en.json assets/icons/icon512.png
  scripts/stage-app.sh scripts/package-ipk.sh scripts/verify-ipk.sh scripts/probe-tv.sh
  scripts/install-tv.sh scripts/check-repo.sh scripts/make-stage-zip.sh
  tools/export-resources.js tools/check-lang-json.js
  HANDOFF/PROJECT_STATUS.md HANDOFF/FEATURE_CHECKLIST.md HANDOFF/ARCHITECTURE.md
  HANDOFF/BUILD_GUIDE.md HANDOFF/TEST_STATUS.md HANDOFF/NEXT_STEPS.md
  HANDOFF/KNOWN_ISSUES.md HANDOFF/CHANGELOG.md
  HANDOFF/TV_EVIDENCE.md HANDOFF/AUDIT_ORIGINAL.md HANDOFF/RISKS_WEBOS_4_10.md HANDOFF/IMPLEMENTATION_SEQUENCE.md HANDOFF/TV_EVIDENCE.md
  reference/original-netfiles-webos/src/server/app.js
  reference/original-netfiles-webos/app/src/player.js
)
for f in "${required[@]}"; do [ -f "$f" ] && ok "present $f" || err "missing $f"; done

# 2. JSON validity
for f in manifest.json platform/webos/appinfo.json assets/icons.json assets/lang/*.json; do
  python3 -c 'import json,sys; json.load(open(sys.argv[1]))' "$f" 2>/dev/null && ok "json $f" || err "invalid json $f"
done

# 3. workflow YAML + referenced scripts
python3 -c 'import yaml,sys; yaml.safe_load(open(".github/workflows/build.yml"))' 2>/dev/null && ok "workflow yaml parses" || err "workflow yaml invalid"
for s in $(grep -o 'scripts/[a-z-]*\.sh' .github/workflows/build.yml | sort -u); do
  [ -f "$s" ] && ok "workflow references existing $s" || err "workflow references missing $s"
done
for t in $(grep -o 'tools/[a-z-]*\.js' .github/workflows/build.yml | sort -u); do
  [ -f "$t" ] && ok "workflow references existing $t" || err "workflow references missing $t"
done

# 3b. regression guards from the Stage 1 CI history
if grep -q 'cargo zigbuild --version' .github/workflows/build.yml; then err "workflow uses unsupported 'cargo zigbuild --version'"; else ok "workflow avoids 'cargo zigbuild --version'"; fi
grep -q 'cargo zigbuild --help' .github/workflows/build.yml && ok "workflow uses 'cargo zigbuild --help'" || err "workflow lacks 'cargo zigbuild --help'"
if grep -E '^[[:space:]]*rust_target:[[:space:]]*armv7-unknown-linux-gnueabihf' .github/workflows/build.yml >/dev/null; then err "hard-float target is active in the workflow (TV is soft-float)"; else ok "no active hard-float build target"; fi
grep -q 'armv7-unknown-linux-gnueabi$' .github/workflows/build.yml && ok "soft-float target present" || err "soft-float target missing"
grep -q 'EXPECT_FLOAT=soft' .github/workflows/build.yml && ok "workflow verifies soft-float" || err "workflow does not verify soft-float"

# 4. shell syntax
for s in scripts/*.sh; do
  case "$s" in scripts/probe-tv.sh) sh -n "$s" ;; *) bash -n "$s" ;; esac && ok "syntax $s" || err "syntax $s"
done

# 5. version sync (Cargo.toml / Cargo.lock / manifest.json)
cv="$(sed -n 's/^version *= *"\(.*\)"$/\1/p' Cargo.toml | head -n1)"
lv="$(awk '/name = "netfiles-native"/{f=1;next} f&&/^version/{gsub(/[" ]/,"",$3);print $3;exit}' Cargo.lock)"
mv="$(sed -n 's/.*"version": *"\([^"]*\)".*/\1/p' manifest.json | head -n1)"
[ "$cv" = "$lv" ] && [ "$cv" = "$mv" ] && ok "version $cv in Cargo.toml, Cargo.lock, manifest.json" || err "version mismatch: Cargo.toml=$cv Cargo.lock=$lv manifest.json=$mv"
grep -q '"@VERSION@"' platform/webos/appinfo.json && ok "appinfo.json has @VERSION@ placeholder" || err "appinfo.json placeholder missing"

# 6. app id consistent
ida="$(sed -n 's/.*"id": *"\([^"]*\)".*/\1/p' platform/webos/appinfo.json | head -n1)"
idm="$(sed -n 's/.*"id": *"\([^"]*\)".*/\1/p' manifest.json | head -n1)"
[ "$ida" = "$idm" ] && ok "app id $ida in appinfo.json and manifest.json" || err "app id mismatch $ida vs $idm"
grep -q "$ida" scripts/install-tv.sh && ok "install-tv.sh uses app id" || err "install-tv.sh app id differs"

# 7. no local machine paths outside the reference copy and this script
if grep -rIl --exclude-dir=reference --exclude-dir=target --exclude-dir=.git --exclude=check-repo.sh -E '/home/claude|/mnt/user-data|C:\\Users' . >/dev/null 2>&1; then
  err "local machine paths found: $(grep -rIl --exclude-dir=reference --exclude-dir=target --exclude-dir=.git --exclude=check-repo.sh -E '/home/claude|/mnt/user-data|C:\\Users' . | tr '\n' ' ')"
else ok "no local machine paths"; fi

# 8. Rust sources: balanced braces/parens (cheap sanity, not a compiler)
for f in src/*.rs src/*/*.rs; do
  python3 - "$f" <<'PY' && ok "balanced delimiters $f" || err "unbalanced delimiters $f"
import sys,re
s=open(sys.argv[1]).read()
s=re.sub(r'//[^\n]*','',s)
s=re.sub(r'"(?:[^"\\]|\\.)*"','""',s,flags=re.S)
s=re.sub(r"b?'(?:[^'\\]|\\.)'","''",s)
for a,b in ("{}","()","[]"):
    if s.count(a)!=s.count(b): sys.exit(1)
PY
done

# 9. executable bits (informational: workflow calls scripts through bash, so not required)
for s in scripts/*.sh; do [ -x "$s" ] && ok "executable $s" || echo "note  $s is not executable (fine: invoked via bash)"; done

# 10. language packs
if command -v node >/dev/null 2>&1; then node tools/check-lang-json.js && ok "language packs" || err "language packs"; else echo "note  node missing, skipped language check"; fi

echo
[ "$bad" -eq 0 ] && echo "ALL CHECKS PASSED" || { echo "$bad CHECK(S) FAILED"; exit 1; }
