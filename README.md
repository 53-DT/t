# NetFiles Native (work in progress)

A native **Rust + SDL2 + OpenGL ES 2.0** rewrite of the NetFiles network file manager for the
**LG 43UM7600PTA (K5LP, webOS 4.10, ARMv7)**. No HTML/CSS/JS UI, no WebView, no Node.js.

> **Status: Stage 02 of 10 - persistent native SDL2 + OpenGL ES 2.0 shell (v0.2.0).** The binary now opens a
> full-screen native window, renders continuously, shows runtime diagnostics and reacts to the remote. The
> Stage 1 platform probe is kept as `--probe`. **The Stage 2 Rust code has not been compiled, built by CI or
> run on a TV yet** (the authoring sandbox had no Rust compiler). See `HANDOFF/STAGE2_HANDOFF.md`.
> **TV package: the `softfp` (soft-float) IPK only** - the TV has no hard-float loader.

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
The workflow `.github/workflows/build.yml` builds the soft-float IPK (`netfiles-native-ipk-softfp`) and uploads it as
a workflow artifact (the hard-float variant was removed: confirmed unusable on this TV). Details and local commands: `HANDOFF/BUILD_GUIDE.md`.

## Install and probe the TV
1. Enable Developer Mode on the TV, `npm i -g @webos-tools/cli@3.2.6`, `ares-setup-device`.
2. `bash scripts/install-tv.sh <device> <softfp ipk> --run` installs, launches and fetches `netfiles-stage2.log`.
3. `--probe` instead of `--run` re-runs the Stage 1 report. `scripts/probe-tv.sh` needs no binary.
4. Give the log and a description of the screen to the next stage.

## Layout
```
.github/workflows/build.yml   CI           .cargo/config.toml  cross-build notes
src/                          Rust (UI + probe)  assets/             converted language packs + icons
platform/webos/appinfo.json   app descriptor scripts/           build/package/verify/probe tools
HANDOFF/                      status, audit, risks, plans         tools/  resource export + checks (Node, dev only)
reference/original-netfiles-webos/   the original app (reference only, never built or shipped)
```

## Licence
MIT (see `LICENSE`); FFmpeg-derived code, when ported, is LGPL-2.1-or-later (`LICENSE.LGPL`).
