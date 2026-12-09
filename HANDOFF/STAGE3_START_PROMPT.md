# (Used for 3a - superseded by HANDOFF/STAGE3B_START_PROMPT.md)

# Paste this into the new chat (with the ZIP, the 0.2.1 TV log and your notes)

This is Stage 3 of the NetFiles native Rust rewrite for my LG 43UM7600PTA (webOS 4.10, ARMv7 soft-float). Continue the attached project; do not restart or redesign it. Read first: HANDOFF/STAGE2_HANDOFF.md, HANDOFF/TV_EVIDENCE.md, HANDOFF/IMPLEMENTATION_SEQUENCE.md.

Facts: Stage 2 runs on the TV (SDL2/Wayland, GLES Mali-TDVX, 60 fps). LG's SDL sends scancode numbers in `sym`; webOS intercepts Back (the app gets no key). The Rust code was never compiled by the author, so CI may need small fixes: I will paste failing logs.

Attached: the log from the 0.2.1 build and my notes: [D-pad correct? OK works? which other keys reached the log?].

Tasks, in order:
1. Fix whatever the evidence shows (key map, OK, in-app Back/exit design).
2. Stage 3 is clubbed (UI toolkit + local/fake backends + SMB + browser + thumbnails + jobs + viewers). Deliver it as checkpoint ZIPs 3a, 3b, 3c as defined in IMPLEMENTATION_SEQUENCE.md; each must build and be testable on its own. Start with 3a.
3. Include an early one-file playback experiment so the media path (R-06) is known.

Rules: complete files and a complete repo ZIP, no snippets to merge; keep the soft-float build and existing scripts; no WebView/Node/JS UI; never mark anything TV-tested unless I confirm it; keep written / CI-built / TV-tested separate; don't repeat the unsupported `cargo zigbuild --version`.
