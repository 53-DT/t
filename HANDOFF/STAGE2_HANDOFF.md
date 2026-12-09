# Stage 2 handoff - persistent native SDL2 + OpenGL ES 2.0 application (v0.2.0)

## TV RESULTS (added after the owner tested 0.2.0) - see HANDOFF/TV_EVIDENCE.md
Confirmed on the TV: install/launch, SDL2 on Wayland, fullscreen 1920x1080, GLES (Mali-TDVX, ES 3.2), ~60 fps render loop, wheel input, D-pad events arrive. 0.2.1 fixes the reversed D-pad (LG sends SDL scancode numbers as `sym`: 0x52 Up, 0x51 Down, 0x50 Left, 0x4f Right), maps 0x28 as OK (inferred), and pauses rendering when minimised. Back is intercepted by webOS (no key event reaches the app). Sections below describe the original 0.2.0 delivery and are otherwise historical.

## 0. Honest status ladder (read this first)

| Level | State |
|---|---|
| Source implementation completed | **YES** - real UI app (`src/app.rs`, `src/platform/sdl.rs`, `src/gfx/*`, `src/input.rs`, `src/logger.rs`, `src/main.rs`) |
| Host tests passed | **NOT RUN.** The authoring environment had **no Rust compiler and no network**. Unit tests are written (`cargo test`), never executed |
| ARM soft-float cross-compilation passed | **NOT RUN** (same reason). **The Rust code has never been compiled by anyone.** Expect to fix compile errors on the first CI run |
| IPK packaging passed | **NOT RUN** for a real binary. Packaging/verification scripts were exercised only with synthetic files (see TEST_STATUS.md) |
| TV installation confirmed | Stage 1 IPK: **yes (owner-confirmed)**. Stage 2 IPK: **no** |
| SDL2 initialisation confirmed on TV | **NO** |
| GLES2 rendering confirmed on TV | **NO** |
| Remote input confirmed on TV | **NO** |

Nothing in this archive is marked TV-tested. The previous-stage facts in section 2 come from the owner's real probe run.

## 1. What Stage 1 actually contained (inspected)
* `src/{dl,elf,probe,main}.rs`: dlopen wrapper, ELF header parser, platform probe report. No UI.
* Build tooling: `rust-toolchain.toml` (1.85.0, both ARMv7 targets), `.cargo/config.toml` (no `[build]` target), workflow, `scripts/*`, converted resources, original NetFiles source in `reference/`, HANDOFF docs.
* **The ZIP's workflow still contained the broken `cargo zigbuild --version`** (the owner's fix `8c75e897...` was not in the archive). Stage 2 re-applies it as `cargo zigbuild --help > /dev/null`, and `scripts/check-repo.sh` now fails if the old command reappears.

## 2. ABI: is the target definitively soft-float ARMv7?
* Rust target `armv7-unknown-linux-gnueabi` = ARMv7-A, **soft-float EABI5**, interpreter `/lib/ld-linux.so.3`. This matches the TV evidence (e_flags `0x05000200`, no `ld-linux-armhf.so.3`).
* `cargo zigbuild --target armv7-unknown-linux-gnueabi.2.17` therefore produces the right ABI **in principle**; this was not observed here (no toolchain). The CI now *proves it on the real artifact*: `scripts/verify-ipk.sh` with `EXPECT_FLOAT=soft` fails unless the ELF flags say "soft-float ABI" and the interpreter is exactly `/lib/ld-linux.so.3`; it also rejects any NEEDED library outside the libc family (SDL2/EGL/GLES are dlopen'ed, never linked) and rejects a binary without the SDL2/GLES2 symbol-name markers (guards against shipping the probe again).
* Float arguments to GL calls (`glClearColor`, `glUniform2f`) use the base AAPCS (soft) convention, which is also what softfp system libraries expect.
* The hard-float variant was **removed from the CI matrix** (the TV cannot run it). Re-adding instructions are in the workflow comment.

## 3. What Stage 2 added
| Module | Purpose |
|---|---|
| `platform/sdl.rs` | dlopen FFI for the SDL 2.0.5 API actually used; `SDL_Event` decoded by byte offset (`parse_event`, unit-tested); window/GL/display/keyname calls |
| `gfx/gl.rs` | GLES2 function table (resolved from the TV's `libGLESv2.so.2` first, SDL's `SDL_GL_GetProcAddress` second) |
| `gfx/renderer.rs` | one-shader batch renderer: gradient / rounded rectangles via SDF, text from a built-in A8 font atlas, single draw call per frame, 1920x1080 layout space scaled to the real viewport |
| `gfx/font_metrics.rs`, `assets/font/ui_atlas.a8`, `tools/gen-font-atlas.py` | generated DejaVu Sans regular+bold atlas (ASCII only) |
| `input.rs` | `Key` model + mapping from SDL scancode/keycode (arrows, Enter/KP-Enter/Select, Escape/Backspace/AC_Back, webOS 461) and pointer buttons |
| `app.rs` | screen + state machine (focus tiles, indicators, double-Back exit, toasts, FPS) with unit tests |
| `logger.rs` | log to `/media/developer/netfiles-stage2.log` (fallbacks `/tmp`, `.`), flushed per line |
| `selftest.rs` | `--selftest` non-graphical checks (runs under qemu in CI) |
| `main.rs` | default = UI; `--probe` keeps the Stage 1 report; `--selftest`; `--version` |

### Start-up sequence on the TV (every step logged)
1. dlopen SDL2 → `SDL_Init(VIDEO|EVENTS)` using whatever `SDL_VIDEODRIVER` the TV sets (`wayland`; **no silent driver switch**; the log prints the driver actually selected and the compiled-in driver list).
2. Try, in order: {alpha 8, alpha 0} × {fullscreen-desktop, windowed 1920x1080}, each with an ES 2.0 context request (profile ES, major 2, minor 0, RGB888, no depth). Each failure's `SDL_GetError()` is logged and shown in the diagnostics `Errors` row (if a window exists).
3. Swap interval 1 (vsync); if refused, the loop sleeps 8 ms per frame instead of spinning.
4. Compile shaders, upload the atlas, then loop: poll events → update → draw → swap. SDL's own SIGTERM/SIGINT handlers become `SDL_QUIT`, giving a clean exit when the system closes the app.

### The screen
Header (logo, name, version, pulsing "RENDER LOOP RUNNING"), diagnostics panel (app/version, SDL version, video driver, window/drawable size, display mode, GL version/renderer/vendor, GLSL, vsync, frame counter + FPS, last input, errors), remote-test panel (UP/DOWN/LEFT/RIGHT/OK/BACK light up), three focusable tiles (Left/Right moves focus, OK shows a toast), raw input log (scancode / keycode / SDL key name / mapped key), moving progress bar as an on-screen heartbeat.
**Exit:** Back/Escape once = "press Back again" for 3 s; twice = clean exit. `SDL_QUIT` exits immediately.

## 4. Risks specific to SDL2 2.0.5 / webOS 4.10 (not yet resolved by evidence)
1. **Window creation on LG's Wayland SDL**: fullscreen-desktop may be refused; the windowed fallback exists but a non-fullscreen Wayland surface may not be shown by the webOS compositor. Evidence needed from `netfiles-stage2.log`.
2. **Required launch environment**: `XDG_RUNTIME_DIR`/`WAYLAND_DISPLAY` may be set only when launched by the system app manager. Launch with `ares-launch` (not a bare `ares-shell` run). The log prints these variables.
3. **Remote key codes** under SDL 2.0.5 are unknown: Back may arrive as `Escape`, `AC_Back`, raw 461, or not at all (the system may consume it). The mapping is generous and every raw event is shown/logged; fix `input.rs` from the log.
4. **Lifecycle**: no Luna Service 2 registration/`webOSRelaunch` handling yet. If webOS kills apps that never register, the log's last `alive:` line will show it (R-16).
5. **EGL alpha config** (requested first so the later video overlay is possible) may produce a translucent surface on some compositors; the renderer keeps destination alpha = 1 (separate blend) and the loop falls back to alpha 0 only if creation fails. If the screen looks transparent, flip the order in `bring_up`.
6. `glGetString(GL_EXTENSIONS)` and the config are logged; Mali driver quirks (`highp` in fragment shaders) are handled with a `GL_FRAGMENT_PRECISION_HIGH` guard.
7. **Text**: ASCII only. Localised strings (`assets/lang/*.json`) need the Stage 3 text engine (shaping, bidi, CJK fonts).
8. **Never compiled**: first CI run may fail on a Rust error. Paste the log; fixes should be small.

## 5. Owner's next steps (in order)
1. Push this tree to `claude-native`; open Actions → `build-webos-ipk`. If a step fails, send the log of that step.
2. Download artifact `netfiles-native-ipk-softfp` (**the only TV-compatible package**).
3. `bash scripts/install-tv.sh <device> com.netfiles.native_0.2.0_softfp.ipk --run` (installs, launches, fetches the log), or install and launch from the TV launcher.
4. Report: what is on screen; press UP/DOWN/LEFT/RIGHT/OK/BACK and say which tiles light up; send `/media/developer/netfiles-stage2.log` (it contains every raw key event).
5. If nothing appears: the log's last lines say where it stopped (SDL init / window / context / shader / loop).

## 6. Next stage (3) after TV evidence
Fix key map and window mode from the log; text engine (FreeType via dlopen or pure-Rust shaper) + on-screen keyboard; store (settings/connections); first backend (`local`); LS2 lifecycle. Do **not** start media/subtitle work before the UI is confirmed on the TV.
