# Changelog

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
