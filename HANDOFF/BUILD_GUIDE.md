# Build guide

## A. Normal path: GitHub Actions (no local setup)
1. Push the repo (README has the exact commands). The workflow `build-webos-ipk` runs on every push/PR/manual dispatch.
2. Job `host-checks`: `cargo test --locked`, advisory rustfmt/clippy, language-pack check, `scripts/check-repo.sh`.
3. Job `build-ipk` (matrix `softfp`, `hardfp`): installs Rust 1.85.0 (from `rust-toolchain.toml`), Python 3.12 +
   `ziglang==0.13.0` + `cargo-zigbuild==0.19.8`, builds `cargo zigbuild --release --locked --target <armv7 triple>.2.17`,
   installs `@webos-tools/cli@3.2.6` (`ares-package`), stages, packages, verifies, runs an advisory qemu smoke test.
4. Artifacts: `netfiles-native-ipk-softfp`, `netfiles-native-ipk-hardfp` (the IPKs), `netfiles-native-binary-*` (raw binary + qemu probe).
5. If a pinned version does not exist the install step fails clearly: edit the `env:` block at the top of `build.yml`.

## B. Local Linux/WSL build
```bash
rustup toolchain install 1.85.0 --profile minimal -t armv7-unknown-linux-gnueabi -t armv7-unknown-linux-gnueabihf
python3 -m pip install ziglang==0.13.0 cargo-zigbuild==0.19.8
cargo test --locked                                                    # host unit tests
cargo zigbuild --release --locked --target armv7-unknown-linux-gnueabi.2.17
bash scripts/stage-app.sh target/armv7-unknown-linux-gnueabi/release/netfiles-native dist/stage
PACKAGER=auto bash scripts/package-ipk.sh dist/stage/com.netfiles.native dist/ipk softfp
GLIBC_MAX=2.17 bash scripts/verify-ipk.sh dist/ipk/com.netfiles.native_0.1.0_softfp.ipk
```
`npm install -g @webos-tools/cli@3.2.6` provides `ares-package`; without it the built-in packer is used (`PACKAGER=manual`).
Windows: use WSL2 or rely on Actions. Static repo checks: `bash scripts/check-repo.sh`.

## C. Alternative toolchain
With LG/webosbrew's `arm-webos-linux-gnueabi-gcc` sysroot, uncomment the `[target.*]` linker lines in
`.cargo/config.toml` and run plain `cargo build --release --target armv7-unknown-linux-gnueabi`.

## D. Installing on the TV (Developer Mode)
```bash
npm install -g @webos-tools/cli@3.2.6
ares-setup-device                         # register the TV (name it e.g. "tv")
bash scripts/install-tv.sh tv dist/ipk/com.netfiles.native_0.1.0_softfp.ipk --probe
```
`--probe` installs, runs `netfiles-native --probe` through `ares-shell --run` and saves `netfiles-probe-from-tv.txt`.
The path `/media/developer/apps/usr/palm/applications/<id>/` is RECALLED, not verified; adjust if needed.
Try **both** IPKs: the one whose binary starts matches the TV's ABI (a wrong one reports "not found" because the
dynamic loader is missing). Also run `scripts/probe-tv.sh` on the TV (`ares-shell -d tv`, paste/`ares-push` the file) -
it needs no binary and works even if the native IPK cannot start.

## E. Reproducibility notes
Pinned: Rust 1.85.0, ziglang 0.13.0, cargo-zigbuild 0.19.8, ares-cli 3.2.6; GitHub actions by major tag
(checkout@v4, setup-python@v5, setup-node@v4, upload-artifact@v4) - pin to commit SHAs when network access allows.
No crates are used yet; `Cargo.lock` is hand-written to the exact form Cargo emits for a dependency-free package.
