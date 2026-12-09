# Changelog

## 0.3.0 - Stage 3a (source only, never compiled by the author)
### Fixed (from the 0.2.1 TV log)
* sdl.rs/input.rs: the TV's keyboard event has 4 extra bytes before `state`; fields now parsed correctly (scancode/keycode real values). Old "scancode numbers in sym" explanation withdrawn. Backspace is its own key; printable scancodes give `Key::Char`.
* Back handling: window MINIMIZED is treated as "Back" (go up / home); at home the app closes after 20 s hidden. Exit tile added.
### Added
* Text engine: bidi (UAX #9 subset), Arabic/Persian shaping, multi-script DejaVu atlas (1022 code points x 2 styles), truncate/wrap/align.
* UI toolkit: theme, focus/scroll helpers, dialog, on-screen keyboard (EN/FA/RU).
* Backends: trait, local filesystem, fake demo server, background listing.
* Screens: home, browser (list/grid, sort, filter, hidden, info), text test; Stage 2 screen kept as Diagnostics.
### Changed
* Removed `gfx/font_metrics.rs` and the ASCII-only atlas; version 0.3.0; `--selftest` extended; check-repo file list.

## 0.2.1 - TV-evidence fixes
* input.rs: LG webOS 4.10 remote table from the TV log (sym 0x52 Up, 0x51 Down, 0x50 Left, 0x4f Right; 0x28 OK inferred; 0x1e4 pointer-activation kept unmapped). Replaces the owner's separate commit 32f398c (Q->Up etc.), which was inverted on both axes. Test `lg_webos_410_remote_dpad_symbols` rewritten accordingly.
* main.rs: pause rendering while the window is minimised/hidden (Back/Home), resume on restore/show/focus or any key.
* HANDOFF/TV_EVIDENCE.md and the captured TV log added.

## Stage 02 - 0.2.0 (persistent native UI) - source only, uncompiled
### Added
* SDL2 (dlopen) window + OpenGL ES 2.0 context bring-up with logged fallbacks; continuous render loop; remote/pointer input; double-Back exit.
* Batch GLES2 renderer (SDF rounded rects, gradients, A8 font atlas text); generated DejaVu atlas + `tools/gen-font-atlas.py`.
* On-screen diagnostics (SDL/GL/driver/window/loop/input/errors) and file log `/media/developer/netfiles-stage2.log`.
* `--selftest`; verify-ipk soft-float/loader/NEEDED/UI-marker checks; `install-tv.sh --run`; THIRD_PARTY.md; STAGE2_HANDOFF.md.
### Changed / Fixed
* Workflow: `cargo zigbuild --version` -> `cargo zigbuild --help > /dev/null` (was still broken in the Stage 1 ZIP); hard-float variant removed from the matrix (TV is soft-float); qemu smoke runs `--selftest`.
* check-repo.sh: multi-line string handling in the delimiter check; regression guards for the zigbuild command and hard-float target.

## Stage 01 - 0.1.0 (foundation)
### Added
* Audit of the original (AUDIT_ORIGINAL.md), 97-item FEATURE_CHECKLIST.md, RISKS_WEBOS_4_10.md, IMPLEMENTATION_SEQUENCE.md, ARCHITECTURE.md.
* Repository layout, Cargo/rust-toolchain/.cargo config for `armv7-unknown-linux-gnueabi` and `...gnueabihf`.
* Platform probe binary: `src/{main,dl,elf,probe}.rs` with host unit tests (written, not compiled).
* GitHub Actions `build-webos-ipk` (host checks; softfp+hardfp cross-build with cargo-zigbuild at glibc 2.17; IPK; verify; qemu smoke; artifacts).
* Scripts: stage-app, package-ipk (ares-package + manual fallback), verify-ipk, probe-tv (shell), install-tv, check-repo, make-stage-zip.
* `tools/export-resources.js`, `tools/check-lang-json.js`; `assets/lang/*.json` (18 languages) and `assets/icons.json` (48 icons).
* `reference/original-netfiles-webos/`: the supplied original, unchanged except `package-lock.json` omitted.
### Changed / Fixed
* n/a (first stage).
