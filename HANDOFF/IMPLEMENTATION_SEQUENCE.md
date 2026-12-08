# Implementation sequence

Each stage ends with a complete snapshot ZIP (`NetFiles_Native_Stage_NN.zip`) and updated HANDOFF files.
For every item three facts are tracked separately: **written**, **compiled/CI-built**, **tested on the TV**.
No feature is dropped; FEATURE_CHECKLIST.md carries every item until it is done.

| Stage | Goal | Exit criteria |
|---|---|---|
| **1 (this)** | Audit, risk register, repository, CI, IPK packaging, platform probe, resources converted | Docs complete; static checks pass; **CI run by owner**; probe IPK installs and reports from the TV |
| **2** | **Evidence + platform bring-up.** (a) Inspect FinNative/PlxNative (licence, SDL2/GLES2, fonts, webOS glue, build). (b) Fix whatever CI reports. (c) Record TV probe results as `HANDOFF/TV_EVIDENCE.md` and settle ABI/glibc/SDL2/media decisions. (d) dlopen SDL2 FFI, create window, EGL/GLES2 context with alpha, clear/draw, key/pointer event logger screen. (e) GLES2 renderer core: batched quads, shaders, texture upload, rounded rects, clipping | Window + coloured quads + raw key log visible on the TV; decisions D-03/D-04/D-06 closed |
| **3** | **UI toolkit**: text (shaping, bidi, fonts, glyph atlas), icons (SVG subset -> textures), animation/focus system, virtual list/grid, dialogs/menus/toasts/on-screen keyboard, layers, RTL, i18n loader (18 packs), settings store, key map incl. long-press | Gallery screen reproducing original dialogs/menus with mock data (clearly labelled test screen, not a feature stand-in) |
| **4** | **Core services + browser**: tokio runtime, `Backend` trait, error codes, config persistence (`conns`, settings, watched, positions), thumbnails pipeline, sidebar/toolbar/list/grid, sort/view, selection, item menus, add/edit server dialogs, jobs queue + UI, search streaming | Browse, copy, move, delete, rename on the first real backend (local file system for CI tests) |
| **5** | **SMB** complete (NTLMv2/SPNEGO, 2.0.2-3.1.1, signing, encryption, srvsvc, discovery, Wake-on-LAN, `wakeAndRetry`) | Contract tests against Samba in CI (docker) |
| **6** | **Playback**: decision gate R-06; loopback Range server; media control layer; player UI/OSD; playlist/repeat/shuffle; resume/watched; audio-track selection; external subtitles rendering | Video plays with OSD over it on the TV |
| **7** | **Embedded subtitles + PGS + DTS->AC-3**: EBML/MKV/MP4 parsers, extraction, PGS decoder, subtitle menu/auto-selection, DTS decoder + AC-3 encoder + stream rewriter | Test vectors: JS outputs vs Rust outputs on sample MKVs |
| **8** | FTP/FTPS, SFTP, WebDAV/Nextcloud, S3, DLNA | Contract tests (vsftpd, openssh, nginx-dav, MinIO, MiniDLNA in CI) |
| **9** | Cloud: OAuth/PKCE/device code, phone page decision U-1, Google Drive, OneDrive, Dropbox, MEGA | Mock-server tests (as the original did) |
| **10** | Photo viewer, text viewer, performance/memory tuning, hardening, packaging polish, final docs, final IPK | Full checklist reviewed with the owner; hardware test report from the owner |

Stages 2-3 are sequenced before any protocol work on purpose: everything else is wasted if the TV cannot
host a GLES2 window and play video, and the probe is cheap.
