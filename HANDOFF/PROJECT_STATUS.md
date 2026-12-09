# Project status - Stage 3a (v0.3.0)

**Stage 3 checkpoint 3a (v0.3.0) is written in source only: text engine (bidi + Arabic/Persian shaping), on-screen keyboard, list/grid browser, local + fake backends, key-event layout fix, system-Back design. Not compiled by the author, not CI-built, not TV-tested.** Authoritative description and ladder: `HANDOFF/STAGE3A_HANDOFF.md`.
Verified on the TV (Stage 2.x, owner logs): SDL2/Wayland, 1920x1080 GLES (Mali-TDVX), 60 fps, D-pad + OK + wheel events, Back = window minimised. Stage 3 is complete only after 3b and 3c are TV-tested.
The Stage 02 and Stage 01 text below is historical.

# Project status - Stage 02 (historical)

Stage 2 (v0.2.0): native SDL2 + GLES2 UI shell. TV-tested by the owner (see TV_EVIDENCE.md).

# Project status - Stage 01 (historical)

## Objective
Replace the NetFiles web/Node application (`reference/original-netfiles-webos/`) with a **genuinely native
Rust application** for **LG 43UM7600PTA (K5LP, webOS 4.10.0, firmware 5.40.97, ARMv7 32-bit, 1920x1080)**:
Rust + SDL2 + OpenGL ES 2.0, native UI rendered only through GLES2, native networking/SMB/filesystem in
Rust, media through native webOS facilities, delivered as an ARMv7 webOS **IPK** built by GitHub Actions.
Non-negotiable: no HTML/CSS/JS UI, no WebView/Chromium, no Node dependency, no wrapper around the old
frontend, no silently dropped features, no fake/placeholder implementations, no false verification claims.

Owner constraints: the owner uploads the repo to GitHub themself (branch `claude-native`); the AI cannot
push, run Actions, or touch the TV. Every stage ships a complete ZIP + HANDOFF.

## Verification ladder (what is true now)

| Level | Stage 1 |
|---|---|
| Source implementation completed | **Foundation only**: probe + build/packaging tooling + converted resources. UI, protocols, media: not started |
| Static checks completed | Yes (scripts/check-repo.sh, JSON/YAML parse, shell syntax, language-pack check, packaging test on a synthetic ELF). **No Rust compiler was available**, so no `cargo check/test` |
| ARMv7 compilation completed | **No** |
| IPK packaging completed | Scripts tested on a synthetic ARM ELF only. **No real IPK was produced** |
| GitHub Actions build completed | **No** (never run) |
| Physical TV testing completed | **No** |

## Done in stage 1
1. Full audit of the original (HANDOFF/AUDIT_ORIGINAL.md) and 97-item feature checklist.
2. Risk register for this exact TV (RISKS_WEBOS_4_10.md) with evidence levels; staged plan.
3. Repository scaffold, CI workflow (softfp + hardfp), IPK packer/verifier, TV probe (binary + shell).
4. Original language packs (18) and icons (48) converted to JSON and verified.

## Not done (and why)
* FinNative/PlxNative inspection - no network. SDL2/GLES2 compatibility evidence - needs the TV.
* Any UI, protocol, media or subtitle code - sequenced after the evidence (IMPLEMENTATION_SEQUENCE.md).

## Where to continue
Read NEXT_STEPS.md. The very first action is for the owner: push, let CI run, install an IPK, run the probe,
and hand the logs/report to the next stage.
