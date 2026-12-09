# Stage 3a handoff (v0.3.0) - text engine, on-screen keyboard, list/grid browser, local + fake backends

Defined by `HANDOFF/IMPLEMENTATION_SEQUENCE.md` (Stage 3, checkpoint 3a) and
`HANDOFF/STAGE3_START_PROMPT.md` (task 1: fix what the TV evidence shows; task 2: start with 3a).
Stage 3 is **not** done: 3b (SMB, saved servers, thumbnails) and 3c (jobs, search, viewers, settings,
i18n, playback experiment) are still to do.

## 0. Honest status ladder

| Level | State |
|---|---|
| Source written | **YES** (everything listed in section 2) |
| `cargo build` / `cargo test` / ARM cross-build / IPK / CI | **NOT RUN by the author - no Rust compiler in the authoring sandbox.** The code has never been compiled by anyone (neither had Stage 2.x before it was built by the owner's CI; Stage 2.x then ran on the TV) |
| Source-level checks that WERE run | `scripts/check-repo.sh` (file list, JSON, YAML, shell syntax, version sync, balanced delimiters of every `.rs`), `tools/gen-font-atlas.py` (atlas + tables generated), a Python re-check of the glyph table against the atlas, and a hand trace of every bidi / Arabic-shaping / sort / date / grid-navigation unit-test expectation |
| TV testing of 3a | **NONE.** Only the Stage 2.1 build (0.2.1) was TV-tested (log in `HANDOFF/tv-logs/stage2-tv-session-02-v021.txt`) |

Expect a small CI-fix round (compile errors, maybe a failing unit test): send the failing step's log.

## 1. What the 0.2.1 TV log showed, and what was changed because of it

Log: `HANDOFF/tv-logs/stage2-tv-session-02-v021.txt` (owner's run of 0.2.1, 2026-12-08).

1. **The key-event layout of the TV's SDL differs from the standard one - this explains every odd
   value in the Stage 2 logs.** The old parser read `scancode @16, sym @20, mod @24`. The log shows
   `sc=1/0` (down/up), `sym=0x4f/0x50/0x51/0x52/0x28`, `mod=0x4f/0x50/0x51/0x52/0xd`. The OK key's
   `mod=0xd` is **13 = SDLK_RETURN** and the arrows' `mod` equals the low 16 bits of
   `SDLK_RIGHT/LEFT/DOWN/UP` (`0x4000004f..52`). So the TV's `SDL_KeyboardEvent` has 4 extra bytes before
   `state`: `state @16, repeat @17, scancode @20, sym @24, mod @28`. The "LG sends scancodes in sym"
   theory of 0.2.0/0.2.1 was an artefact of the wrong offsets; the D-pad mapping happened to work because the
   numbers coincide. `platform/sdl.rs::parse_key` now accepts both layouts (a real scancode is never 0/1, the
   state/repeat pair read as u32 is exactly that), `input.rs` maps real scancodes/keycodes, the log lines now
   print `layout=lg|std`, and unit tests contain the exact byte layouts. **Inference level: strong (three
   independent fields agree) but not yet re-observed with the fixed parser - the 0.3.0 log will show it
   (`layout=lg`, `sym=0x40000052`, name `Up`).**
2. Confirmed from the log: all four D-pad keys and OK produce events; the pointer-wake key is scancode
   0x1e4 (484) with keycode 0; Magic Remote wheel works; **Back = window MINIMIZED with no key event** (6.656 s
   Left, 7.422 s MINIMIZED, FOCUS_LOST; restored at 10.528 s when the app was relaunched); the app survives being
   minimised and renders at 60 fps afterwards; **no other remote keys were pressed in this log**, so colour keys,
   numbers, Exit, Info, media keys remain unknown.
3. Magic Remote clicks: `button 1 down at 687,731 / up at 1914,843` and `1914,0 ... 1914,439` - pointer
   coordinates are not trustworthy (down and up positions differ wildly). 3a therefore does **not** hit-test the
   pointer; a click is just OK.
4. **In-app Back/exit design (decided here, unverified on the TV):**
   * `App::on_system_back` runs when the window is minimised: closes a dialog/keyboard, else cancels a pending
     load, else goes up one folder, else (browser top level) returns to the home screen.
   * At the home screen there is nothing to go back to: rendering pauses and the process **closes itself after
     20 s hidden** (`HIDDEN_EXIT_SECS`), logging `closing: hidden ...`. Restoring the window cancels the timer.
   * Explicit exits: the **Exit tile**, and Back/Escape/right-click twice at the home screen (old behaviour).
   * Known trade-off: the TV's **Home** button also minimises the window, so Home pops one level too.
   * The clean-exit path (`SDL_QUIT`/`clean exit` log line) has never been observed on the TV; the Exit tile
     exercises it - please check the log for `clean exit`.

## 2. What was added / changed (all source-only)

| Area | Files | Notes |
|---|---|---|
| Input fix | `src/platform/sdl.rs`, `src/input.rs` | LG key layout, `Key::{Backspace, Char}`, scancode-based mapping, Backspace separate from Back |
| Font data | `tools/gen-font-atlas.py`, `assets/font/ui_atlas.a8` (2048x988), `ui_glyphs.bin`, `src/gfx/font.rs`, `src/text/arabic_tables.rs` | DejaVu Sans + Bold, 1022 code points per style: Latin, Latin-1/Ext-A, Vietnamese, combining marks, Greek, Cyrillic, Arabic/Persian letters + their presentation forms + lam-alef ligatures, three digit sets, UI symbols. Replaces the ASCII-only atlas and `font_metrics.rs` |
| Text engine | `src/text/{bidi,arabic,shape}.rs` | UAX #9 W1-W7/N1-N2/I1-I2/L1/L2, mirroring; Arabic joining (init/medial/final/isolated, marks transparent, lam-alef); Arabic marks centred on the base; shaped-string cache; `truncate`, `wrap`, alignment (`Align::Start` right-aligns RTL text) |
| Renderer | `src/gfx/renderer.rs` | glyph table + shaped text, `text_aligned`; `text_width`/`fit` keep their old names |
| UI toolkit | `src/ui/{theme,nav,dialog,keyboard}.rs` | list/grid focus movement, animated scroller, modal dialog, on-screen keyboard (EN / FA / RU layouts, shift, 123/ABC symbols, space, backspace, clear, done; also accepts USB-keyboard characters) |
| Backends | `src/backend/{mod,util,local,fake}.rs` | `Backend` trait (list/read/child/parent/root), background listing on a worker thread (`spawn_list`), local filesystem (virtual "Locations" top level), fake demo server (13 folders, 3000-item folder, slow folder 2 s, failing folder, RTL / accented / very long names), natural sort, size/date formatting |
| Screens | `src/screens/{home,browser,textdemo}.rs`, `src/app.rs` | home (5 tiles), file browser, text/keyboard test, diagnostics (the Stage 2 screen, kept) |
| Plumbing | `src/main.rs`, `src/selftest.rs`, `scripts/check-repo.sh`, version 0.3.0 | system-Back handling, hidden-exit timer, `--selftest` covers the new modules |

### Browser features (3a)
List (82 px rows: kind badge, name, size, date) and grid (5 columns) views; sort by name/size/date with
asc/desc, folders first, natural ordering; hidden-file toggle; name filter via the on-screen keyboard (also
opens when a character key is typed); loading indicator with elapsed seconds; error dialog that keeps the
previous listing; empty / no-match states; file-info dialog; "up" re-selects the folder you came from;
smooth scrolling and a scroll bar; toast messages. Navigation: D-pad, OK, Back (see section 1).

## 3. NOT done in 3a (still to do, in order)

* **3b**: SMB client, saved servers + add/edit-server dialogs, thumbnails.
* **3c**: copy/move/delete jobs, search, photo + text viewers, settings, **18-language loader** (the language
  JSON files exist; nothing loads them yet - all 3a strings are English literals), persistence, the one-file
  playback experiment (R-06).
* **Fonts**: CJK (zh/ja/ko), Devanagari (hi), Thai (th), Burmese (my) are **not drawable** - they render as the
  replacement glyph. Hindi and Burmese also need a real shaper. Plan: runtime TrueType loading from TV system
  fonts (the probe lists them) or bundled OFL fonts, in 3c. 12 of the 18 UI languages are drawable with the
  current atlas (en fr de es it pt tr id vi ru ar fa).
* Text-engine limits: no GPOS kerning/mark positioning (Latin combining marks rely on the font's built-in
  negative bearings; Arabic marks are centred heuristically), no explicit bidi embeddings/isolates, no bracket
  pairing (N0), single-line shaping only (wrapping is per word), caret always at the end of the typed text.
* UI mirroring for RTL languages (L-04) and RTL arrow semantics.
* Pointer hit-testing / Magic Remote hover (coordinates look unreliable), long-press OK (R-23), colour/number/media keys (unknown codes).
* Browser: write operations, multi-select, breadcrumbs jump, "reopen last folder", item menu, real error texts.
* Local backend top-level candidates (`/media/developer`, `/tmp/usb`, ...) are RECALLED webOS conventions; the
  "/" entry always works. USB mount names on this TV are unverified.
* Everything in `FEATURE_CHECKLIST.md` not marked in this stage.

## 4. Risks introduced by this checkpoint (look here first if something fails)

1. **Compile errors** - never compiled. Most likely places: `src/screens/browser.rs` (borrow checker in
   `finish`/`rebuild_view`/`update`), `src/ui/keyboard.rs`, `src/text/shape.rs` (thread-local cache closures).
2. **Unit test expectations** were verified by hand only (bidi examples, shaping forms, sorting, grid moves, dates,
   keyboard cursor). A wrong expectation fails `cargo test` and (because `build-ipk` needs `host-checks`) blocks
   the IPK: send the failing test name and I will fix the test or code.
3. **Key layout detection** (section 1.1). If the 0.3.0 log shows `layout=std` or odd values, the heuristic in
   `parse_key` is wrong for this TV.
4. **Texture size**: the font atlas is 2048x988 A8 (2 MB), uploaded once; GLES 2 minimum max-texture size is 64,
   but every Mali supports 2048+. `GL error` would show on the Diagnostics screen / log.
5. **Memory/CPU**: per-frame shaping is cached (4096 strings); a 3000-item folder sorts with allocations
   (a few tens of ms) - watch for a hitch when opening "Big folder".
6. **Threads**: listing runs on `std::thread`; if thread creation fails on the TV the code lists inline (UI blocks).
7. **Hidden-exit** after Back at the home screen is new behaviour: if the TV shows the app again unexpectedly or
   the process lingers, check the `closing:` / `clean exit` log lines.

## 5. Owner's next steps

1. Push the tree to a new branch; open Actions -> `build-webos-ipk`. If a step fails, send that step's log.
2. Download `netfiles-native-ipk-softfp`, install and run `bash scripts/install-tv.sh <device> <ipk> --run`.
3. TV test script (note results next to each line):
   * Home: D-pad moves the tiles, OK opens. Header says v0.3.0 / Stage 3a.
   * **Text test** tile: do all 9 sample lines look right (Arabic/Persian letters joined, right-to-left
     order, Persian digits, Vietnamese stacked accents, Cyrillic, Greek)? The last line (CJK/Hindi/Thai) should
     show replacement boxes - that is expected. Press OK, type with the on-screen keyboard (try EN/FA/RU,
     shift, 123, Clear, Done).
   * **Demo server**: browse Movies / Photos / Big folder (3000 items: scroll fast by holding Down) / Right-to-left
     names / Unicode and long names / Slow folder (2 s spinner) / Broken folder (error dialog) / Empty folder.
     Toolbar (Up from the first row): view list/grid, sort, order, filter (keyboard), hidden files, refresh.
   * **Local files**: Locations -> `/` or a mount point; open `/media/developer`, `/tmp/usb` (with a USB stick),
     a big folder, a folder you cannot read (should show an error, not crash).
   * **Back**: press the remote's Back in a sub-folder (should go up one level when the app comes back), at the
     browser top (home screen), at home (app should close after ~20 s). Try Home too.
   * **Diagnostics** tile: press every remote key once (colour keys, numbers, Exit, Info, media, CH+/-), hold a
     D-pad key 2 s (does `(repeat)` appear?), Magic Remote right-click.
4. Send `/media/developer/netfiles-stage2.log` (path unchanged) + notes. The log must show `layout=lg`.
5. For 3b have a real SMB share ready (address, share, user, sample photos/videos/folders).

## 6. Source-level review notes (what was checked by reading, since nothing could be compiled)

Each new module was re-read for: borrow-checker patterns (no overlapping `&mut self` borrows across calls,
`take()` used for dialog/keyboard hand-off), exhaustive `match` on `Key`, integer underflow (`usize`
subtractions guarded by `saturating_sub`/length checks), `u8` level arithmetic in the bidi reorder loop,
`const` vs `static` for indexed tables, and no `'"'` char literals (the repo check's delimiter counter cannot
handle them). `HANDOFF/TEST_STATUS.md` lists the exact commands that were run.
