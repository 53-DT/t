# NetFiles Native (work in progress)

A native **Rust + SDL2 + OpenGL ES 2.0** rewrite of the NetFiles network file manager for the
**LG 43UM7600PTA (K5LP, webOS 4.10, ARMv7)**. No HTML/CSS/JS UI, no WebView, no Node.js.

> **Status: Stage 01 of 10 - build foundation only.** The only thing the binary does is run a
> **platform probe** that reports what the TV offers (CPU/ABI, glibc, SDL2/EGL/GLES2/luna/NDL libraries,
> fonts, writable paths). There is no user interface yet. Nothing in this repository has been compiled,
> built by GitHub Actions, or run on a TV by the author. See `HANDOFF/` for exact status.

## Read first
* `HANDOFF/PROJECT_STATUS.md` - objective and verification ladder
* `HANDOFF/NEXT_STEPS.md` - what to do now
* `HANDOFF/AUDIT_ORIGINAL.md`, `FEATURE_CHECKLIST.md`, `RISKS_WEBOS_4_10.md`, `IMPLEMENTATION_SEQUENCE.md`, `ARCHITECTURE.md`

## Upload to GitHub (Windows, from the extracted folder)
```bash
git init -b claude-native
git add --all
git commit -m "Complete native Rust NetFiles conversion"
git remote add origin YOUR_REPOSITORY_URL
git push -u origin claude-native
```
(The commit message is the one you specified; the content is stage 01, not the complete conversion.)

## Build
The workflow `.github/workflows/build.yml` builds two IPKs (`softfp`, `hardfp`) and uploads them as
workflow artifacts. Details and local commands: `HANDOFF/BUILD_GUIDE.md`.

## Install and probe the TV
1. Enable Developer Mode on the TV, `npm i -g @webos-tools/cli@3.2.6`, `ares-setup-device`.
2. `bash scripts/install-tv.sh <device> <ipk> --probe` (try both IPKs).
3. Independently, run `scripts/probe-tv.sh` on the TV via `ares-shell`; it needs no binary.
4. Give the outputs to the next stage.

## Layout
```
.github/workflows/build.yml   CI           .cargo/config.toml  cross-build notes
src/                          Rust (probe)  assets/             converted language packs + icons
platform/webos/appinfo.json   app descriptor scripts/           build/package/verify/probe tools
HANDOFF/                      status, audit, risks, plans         tools/  resource export + checks (Node, dev only)
reference/original-netfiles-webos/   the original app (reference only, never built or shipped)
```

## Licence
MIT (see `LICENSE`); FFmpeg-derived code, when ported, is LGPL-2.1-or-later (`LICENSE.LGPL`).
