# Next steps (after Stage 3a, 0.3.0)

## Owner
1. Push to a new branch, let CI build 0.3.0 (send the log of any failing step - the code was never compiled by the author).
2. Install the softfp IPK, `scripts/install-tv.sh <device> <ipk> --run`, follow the TV test script in `HANDOFF/STAGE3A_HANDOFF.md` section 5.
3. Send `/media/developer/netfiles-stage2.log` + your notes (what looked wrong, which keys did what).
4. Have a real SMB share ready for 3b (address, share name, test user, some photos/videos/folders).
5. Start a new chat with the ZIP + log + notes + `HANDOFF/STAGE3B_START_PROMPT.md`.

## Next AI: checkpoint 3b (SMB + saved servers + thumbnails)
Per `HANDOFF/IMPLEMENTATION_SEQUENCE.md`. First fix whatever the 0.3.0 CI/TV evidence shows (compile fixes, key layout `layout=lg`,
Back behaviour, text rendering of the Text test screen, USB mount points). Then 3b; 3c after that.
