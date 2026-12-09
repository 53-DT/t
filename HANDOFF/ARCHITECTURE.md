# Architecture

Section 1 is the **target** design (mostly not written yet). Section 3 lists what **exists** in stage 1.

## 1. Target design

```
                        one Rust process (no Node, no WebView, no HTML UI)
 ┌──────────────────────────────────────────────────────────────────────────────┐
 │ UI thread (main)                                                             │
 │  platform::sdl  ──events──▶ input (key map, long-press, pointer) ──▶ ui::app  │
 │  ui::widgets/layout/animation ──draw lists──▶ gfx (GLES2 batch renderer)      │
 │  text: shaper+bidi+glyph atlas, icons: SVG-subset → alpha textures            │
 │  screens: browser, dialogs/menus, player OSD, photo/text viewer, settings     │
 ├──────────────▲──────────────────────────────────────────────┬───────────────┤
 │   messages   │ (mpsc + SDL user event wakes the UI loop)      │ commands      │
 │ ┌────────────┴───────────── async runtime (2 workers) ───────▼─────────────┐ │
 │ │ services: store (json files), discovery, wol, jobs, search, thumbnails    │ │
 │ │ backends: smb ftp sftp webdav s3 dlna gdrive onedrive dropbox mega local │ │
 │ │ media: ebml mkv mp4 subtitles pgs dts→ac3, loopback Range server (127.0.0.1)│ │
 │ └───────────────────────────────────────────┬───────────────────────────────┘ │
 │ platform::media (trait) ─ A: webOS media service │ B: NDL_directmedia │ C: gst  │
 └──────────────────────────────────────────────────────────────────────────────┘
        libSDL2 / libEGL / libGLESv2 / libluna-service2 / libNDL_directmedia: dlopen at run time
```

### Planned module layout (`src/`)
`platform/{dl,sdl,egl,lifecycle,luna,media}.rs`, `gfx/{gl,shader,batch,texture,atlas}.rs`,
`text/{font,shape,bidi,layout}.rs`, `ui/{app,layer,focus,anim,widgets/*}.rs`,
`screens/{browser,connections,settings,jobs,player,photo,text}.rs`, `i18n/{mod,format,jalali}.rs`,
`store/{conns,settings,watched,positions}.rs`, `backends/{mod,smb,ftp,sftp,webdav,s3,dlna,gdrive,onedrive,dropbox,mega}.rs`,
`smb/{conn,ntlm,crypto,srvsvc,client}.rs`, `media/{ebml,mkv,mp4,embedded,pgs,dca,ac3enc,dts_stream,reader,server}.rs`,
`net/{discover,wol,tls,http}.rs`, `jobs.rs`, `search.rs`, `probe.rs` (kept as `--probe`).

### Data flows
* **Browse**: UI sends `List{conn,path}` → backend task → `Entries` message (streamed in batches for big
  folders so the UI never waits for the whole listing) → UI sorts/filters on the UI thread (cheap) and the
  virtual list only lays out visible rows.
* **Play**: UI sends `Play{conn,path}` → media layer registers a one-shot token URL on the loopback server →
  platform media backend is told to load `http://127.0.0.1:<port>/f/<conn>/<path>?t=<token>` (option A) →
  state events (position, duration, buffering, ended, error, tracks) flow back as messages → OSD renders.
  Subtitle cues are computed by the media services and **drawn by the same GLES2 renderer over the video**.
* **Copy/move**: unchanged algorithm from `jobs.js`, run as async tasks with back-pressure.

## 2. Decisions

| ID | Decision | Status | Why / how to revisit |
|---|---|---|---|
| D-01 | All TV libraries (SDL2, EGL, GLES2, LS2, NDL) are **dlopen'ed**; no link-time webOS sysroot | Adopted | Build needs only a libc; missing libs degrade gracefully; the probe tells what exists. Revisit if the TV's SDL2 headers/ABI quirks require a sysroot |
| D-02 | Zero third-party crates in stage 1; each later crate pinned exactly, ARMv7+glibc 2.17 checked, recorded in THIRD_PARTY.md | Adopted | Nothing could be fetched or compiled in stage 1 |
| D-03 | Build **both** ARM float ABIs until the TV proves one | Adopted | R-02 |
| D-04 | Cross-compile with `cargo-zigbuild` at glibc 2.17 baseline, verify with `readelf` in CI | Adopted (unrun) | R-03; alternative: webosbrew/NDK toolchain via `.cargo/config.toml` |
| D-05 | UI = retained widget tree + damage-based redraw (idle = no frames), batched quads, glyph atlas | Proposed | Low CPU on K5LP |
| D-06 | Text = pure-Rust shaping (rustybuzz) + bidi + fontdue-style rasteriser into an A8 atlas | Proposed (needs crate vetting) | 18 scripts incl. RTL |
| D-07 | Media option **A** preferred: webOS media service plays the loopback Range stream; keeps container support and the same-size DTS→AC-3 rewrite | Proposed, gate in stage 6 | R-06 |
| D-08 | Async runtime: small multi-thread runtime (2 workers) with blocking work on a bounded pool | Proposed | Dual-core TV |
| D-09 | Persistence: JSON files in the first writable dir from the probe candidates; atomic write (tmp+rename) | Proposed | R-17 |
| D-10 | Icons: reuse the original SVG fragments (assets/icons.json) rasterised once into an atlas by a small SVG-subset renderer | Proposed | Visual parity |
| D-11 | Do not reuse the original JS as a service; port algorithms, keep the JS under `reference/` as the test oracle (run it on the dev machine to generate expected outputs) | Adopted | "no Node" requirement |

## 3. What exists in stage 1

| File | Purpose |
|---|---|
| `src/main.rs` | CLI entry: `--probe` (default), `--version`, `--help`; prints and writes the probe report |
| `src/dl.rs` | `Library::open/symbol/has_symbol` over libc `dlopen`; unit tests (host) |
| `src/elf.rs` | ELF header parser (class, machine, e_flags, ARM EABI/float flags); unit tests |
| `src/probe.rs` | Report builder: build info, env, CPU, ELF samples, release files, library/symbol table, library files, paths + writability, device nodes, fonts; writer with fallback paths; unit tests |
| `assets/lang/*.json`, `assets/icons.json` | Converted original resources (generated by `tools/export-resources.js`) |
| `platform/webos/appinfo.json` | Native app descriptor with `@VERSION@` placeholder |
| `scripts/*.sh`, `.github/workflows/build.yml` | Build/package/verify/probe/install/zip |

## 4. What exists after Stage 3a (v0.3.0)
`src/text/{bidi,arabic,shape}.rs` (text engine), `src/gfx/{font,renderer,gl}.rs`, `src/ui/{theme,nav,dialog,keyboard}.rs`,
`src/backend/{mod,util,local,fake}.rs`, `src/screens/{home,browser,textdemo}.rs`, `src/app.rs` (router + diagnostics), `src/input.rs`,
`src/platform/sdl.rs`. Decision D-06 changed: the shaper is hand-written (no crates; Cargo.lock cannot be generated offline) and
covers Latin/Greek/Cyrillic/Arabic/Persian only; Indic/Burmese need a real shaper later. Listing runs on std threads (D-08 deferred).
