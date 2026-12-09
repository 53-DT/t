# Test status - Stage 3a (current)

**Authoring environment:** Linux x86-64 sandbox, Python 3 + Pillow + fontTools + Node, **no `rustc`/`cargo`, no network, no ARM toolchain, no TV.**

| Item | State |
|---|---|
| `cargo build` / `cargo test` / clippy / rustfmt | **NOT RUN** (no compiler). New unit tests written: `text::{bidi,arabic,shape}`, `gfx::font`, `ui::{nav,dialog,keyboard}`, `backend::{util,local,fake,mod}`, `screens::{browser,home,textdemo}`, `app`, `input`, `platform::sdl` |
| ARM soft-float cross-build, IPK, qemu `--selftest` | **NOT RUN** |
| `python3 tools/gen-font-atlas.py` | run: 1022 code points, atlas 2048x988, 44 Arabic base letters |
| glyph table vs atlas (Python re-parse) | run: 2044 entries, 0 rectangles outside the atlas, regular/bold glyph sets identical |
| `bash scripts/check-repo.sh` | run: see the final report |
| Hand traces of unit-test expectations | bidi (digits in RTL, Latin in RTL, RTL in LTR, trailing space, reorder), Arabic forms (init/medial/final, alef break, lam-alef, marks, Persian), natural sort, size/date, grid/list moves, scroller, keyboard cursor, browser flows |
| TV | **3a: nothing tested.** 0.2.1 evidence: HANDOFF/tv-logs/stage2-tv-session-02-v021.txt |

---

# Earlier status (Stage 02)

# Test status - Stage 02 (current)

## TV-tested by the owner (0.2.0 build, log in HANDOFF/tv-logs): install, launch, SDL2/Wayland init, fullscreen window, GLES context, 60 fps loop, wheel input, D-pad events. NOT confirmed: OK key, Back key (OS-intercepted). 0.2.1 (this tree) is source-only until the owner re-tests: corrected D-pad table, OK=0x28 (inferred), pause-on-minimise. CI compile/host-test results for 0.2.1 were not available to the author (no Rust compiler in the sandbox).

(Original 0.2.0 authoring-environment table follows.)

**Authoring environment (stage 2):** Linux x86-64 sandbox, **no `rustc`/`cargo`, no network, no ARM toolchain, no TV.**

| Item | State |
|---|---|
| `cargo test` (host) | **NOT RUN** (no compiler). Tests written: `input`, `platform::sdl` (event offsets), `gfx::renderer` (atlas, widths, fit), `app` (state machine), plus Stage 1 `dl/elf/probe` |
| ARM soft-float cross-build | **NOT RUN** |
| Real IPK | **NOT PRODUCED** |
| `scripts/check-repo.sh` | run: see CHANGELOG/final report (static checks only) |
| `tools/gen-font-atlas.py` | run in the sandbox (Pillow, DejaVu): atlas 896x768 generated |
| TV: install / SDL2 init / GLES2 render / remote input | **NOT TESTED** |

The Stage 1 section below is kept for history.

---

# Test status - Stage 01 (historical)

Environment of the author: Linux x86-64 sandbox, Node v22.23.5, Python 3 + PyYAML, GNU binutils (`ar`, `readelf`),
**no `rustc`/`cargo`, no network, no ARM toolchain, no TV, no GitHub access.**

## Actually run, with results
| # | Test | Result |
|---|---|---|
| 1 | `node tools/export-resources.js` | 18 languages, 48 icons, 4 file kinds exported |
| 2 | Icon count vs original `icons.js` (regex count of `P = {...}` entries) | 48 = 48 |
| 3 | `node tools/check-lang-json.js` (same rules as the original checker) on `assets/lang/*.json` | ok: 17 languages vs `en` (238 top-level keys) |
| 4 | Original `node tools/check-lang.js` on the original packs | ok (confirms the baseline) |
| 5 | Original `node test/unit.js` under Node 22 | "unit tests passed" |
| 6 | Original `test/dts-stream.js`, `test/mkv-subs.js` | **not runnable**: they require media files that are not in the ZIP (TypeError on missing argument) |
| 7 | `bash scripts/check-repo.sh` | **98 checks ok, 0 failed**: required files, JSON validity, workflow YAML parses, workflow-referenced scripts exist, shell syntax, version/app-id consistency, no local paths, balanced delimiters in `src/*.rs`, language packs |
| 8 | `scripts/stage-app.sh` + `package-ipk.sh` (PACKAGER=manual) + `verify-ipk.sh` with a **synthetic 52-byte ARM ELF** | IPK created; ar members, control file, appinfo, executable bit, ELF32/ARM checks passed. (Float-ABI, interpreter and glibc lines are empty because the file is not a real binary.) |
| 9 | Negative test: x86-64 `/bin/ls` packaged and verified | rejected with "binary is not ELF32" |
| 10 | glibc/interpreter/NEEDED parsing pipelines of `verify-ipk.sh` on a real dynamic x86 binary | parsed correctly (highest GLIBC 2.38; `sort -V` comparison correct) |
| 11 | `sh scripts/probe-tv.sh` on the sandbox | runs to completion, exit 0, all 13 sections (output is for the sandbox, not a TV) |

## NOT run (do not assume these work)
* `cargo build`, `cargo test`, `cargo clippy`, `cargo fmt`: **no Rust compiler was available**. The four Rust files were
  reviewed by hand (one macro bug and a name clash with `std::line!` were found and fixed in review), not compiled.
* Cross-compilation to ARMv7 (either ABI), zig/cargo-zigbuild, `ares-package`, a real IPK, qemu smoke test.
* The GitHub Actions workflow (YAML syntax checked only; logic and tool pins unverified).
* Anything on a physical TV (installation, launch, ABI, libraries, probe output).

## Host unit tests that CI will run (written, never executed)
`dl`: loads libc, missing lib error, NUL in name. `elf`: ARM hard/soft/none float flags, x86-64, garbage input.
`probe`: cpuinfo summary, directory matching, writability check, report sections, report file override.
