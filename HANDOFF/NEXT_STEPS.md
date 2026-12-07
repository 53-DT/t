# Next steps

## For the project owner (do these first; the next stage depends on the results)
1. Extract the ZIP, run the Git commands from README.md, push branch `claude-native`.
2. Open **Actions → build-webos-ipk**. Copy the full log of any failed step back to the next AI
   (likely candidates: Rust compile errors in `src/*.rs`, a nonexistent tool pin, ares-package complaining about a native app).
3. Download artifacts `netfiles-native-ipk-softfp` and `...-hardfp`.
4. On the TV (Developer Mode enabled), run `scripts/probe-tv.sh` (works without any IPK) and send the output.
5. Install the IPKs with `scripts/install-tv.sh` (try both) and report: installs? launches? which ABI started?
   Send `netfiles-probe.txt`.
6. Decide U-1 (KNOWN_ISSUES.md): is the phone-side HTML sign-in page acceptable?

## For the next AI (stage 2), in order
1. If CI failed to compile: fix `src/dl.rs`, `src/elf.rs`, `src/probe.rs` first (they were never compiled).
2. With network access: clone and **read** github.com/tiper/fin-native and github.com/tiper/plex-native. Record in
   `HANDOFF/REFERENCE_PROJECTS.md`: licence, SDL2 usage, GLES2 renderer, font/text, input mapping, webOS glue,
   media path, ARMv7 toolchain/build, which webOS versions they target. Reuse only what the licence permits, pinned to a commit.
3. Write `HANDOFF/TV_EVIDENCE.md` from the probe outputs; close decisions D-03 (ABI), D-04 (toolchain), R-04 (SDL2), R-06 (media candidates).
4. Implement `src/platform/sdl.rs`: dlopen FFI for the SDL symbols the probe lists, window + GLES2 context with alpha,
   raw event logger screen (scancode/keycode/name/repeat; pointer; wheel), orderly quit on Back.
5. `src/gfx/*`: shader compile, quad batcher, texture upload, rounded rect, clip; draw a test pattern.
6. Add host unit tests for pure logic; keep CI green; update all HANDOFF files and ship `NetFiles_Native_Stage_02.zip`.
Constraints that stay: no placeholders, no unverifiable claims, every new crate pinned + armv7/glibc-2.17 checked + listed in THIRD_PARTY.md.

## Later
See IMPLEMENTATION_SEQUENCE.md stages 3-10 and FEATURE_CHECKLIST.md (the source column points at the original code to port).
