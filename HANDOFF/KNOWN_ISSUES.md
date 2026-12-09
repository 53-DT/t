# Known issues and open decisions

## Open decisions needing the owner
* **U-1** Cloud sign-in for Google Drive/Dropbox in the original uses an HTML page served by the TV to a phone
  (`cloud/link.js`). The TV UI stays native, but HTML is involved. Options: keep it (smallest change), or replace
  with device-code/QR-to-provider flows where the provider allows them. Needs a decision before stage 9.
* **U-2** App id: `com.netfiles.native` (differs from the original `com.hamedafra.netfiles`, so both can coexist).
* **U-3** Cloud client IDs are empty in the original; the native app inherits that (own-key sign-in only) unless IDs are registered.

## Unverified / risky (details: RISKS_WEBOS_4_10.md)
* No Rust code has been compiled by anyone yet (no compiler in the authoring environment). `cargo test` is unrun.
* CI workflow has never run; tool version pins are unchecked.
* Manual IPK layout and `ares-package` behaviour for native apps are unverified; installability on the TV is unknown.
* Whether a native app can run on this TV in its current mode (root/Developer Mode) is unknown (R-01).
* ABI (softfp vs hardfp) unknown; both are built.
* Everything about SDL2/GLES2/media/fonts/input on K5LP webOS 4.10 is unknown until the probe/TV evidence arrives.
* FinNative/PlxNative were not inspected.
* The `rustfmt`/`clippy` CI steps are advisory because the code was never formatted by rustfmt.

## Gaps in the reference material
* No sample media or live-server fixtures ship with the original (DTS/MKV/PGS tests need them). Next stages must
  create test media (needs ffmpeg/mkvmerge, network) before porting the DTS/AC-3/MKV code.
* Vazirmatn font is not in the ZIP (it came from npm); must be fetched (OFL) when network is available.
* Original `test/dts-stream.js` and `test/mkv-subs.js` fail without file arguments (expected; they are manual tools).

## Behaviour of the original that is worth deciding on during the port
* ASS styling is discarded; EXIF orientation is ignored; HEIC/AVIF listed in MIME map but not decodable in Chromium 53.
* Credentials are stored in plain text.

## Added by Stage 3a
* 3a is uncompiled and untested on the TV (see STAGE3A_HANDOFF.md sections 0 and 4).
* CJK, Devanagari, Thai and Burmese text cannot be drawn yet (replacement glyph); Hindi/Burmese also need a shaper.
* Magic Remote pointer coordinates are unreliable; the pointer is not hit-tested.
* The TV Home button also minimises the window, so it is indistinguishable from Back.
* Remote colour/number/Exit/media key codes are unknown (not in any log yet).
