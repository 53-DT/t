# Next steps (after Stage 2)

## Owner (see HANDOFF/STAGE2_HANDOFF.md section 5)
1. Push to `claude-native`, run the workflow, report any failing step with its log (the Rust code was never compiled).
2. Install `netfiles-native-ipk-softfp` on the TV, launch it, send `/media/developer/netfiles-stage2.log` and describe the screen / which remote keys lit up.

## Next AI (Stage 3), only after TV evidence
1. Fix compile errors if CI failed. Close R-04, R-15 from the log; fix `src/input.rs` and the window mode from evidence.
2. Text engine (ASCII atlas is Stage 2 only): FreeType via dlopen with TV fonts or bundled font, on-screen keyboard.
3. Persistence, first backend (`local`), LS2 lifecycle (R-16). Then follow IMPLEMENTATION_SEQUENCE.md. No media/subtitle work before the UI is confirmed on the TV.
