# Implementation sequence

Each stage ends with a complete snapshot ZIP (`NetFiles_Native_Stage_NN.zip`) and updated HANDOFF files.
For every item three facts are tracked separately: **written**, **compiled/CI-built**, **tested on the TV**.
No feature is dropped; FEATURE_CHECKLIST.md carries every item until it is done.

| Stage | Goal | Exit criteria (all verified by the owner on the TV) |
|---|---|---|
| **1** done | Audit, risks, repo, CI, IPK packaging, platform probe | Probe IPK installed and ran on the TV |
| **2** done (0.2.1) | Native SDL2 + GLES2 app shell: window, 60 fps loop, diagnostics, remote input | Confirmed on the TV except OK/Back, which are being settled with the 0.2.1 log |
| **3** | **First usable app (clubbed old stages 3+4+5)**: UI toolkit (text/shaping/bidi/fonts, on-screen keyboard, focus/animation, lists/grids, dialogs, toasts, 18-language loader, settings + saved-server store), **local + fake backends**, **SMB**, file browser, thumbnails, copy/move/delete jobs, search, photo + text viewers. Includes an early one-file playback experiment (R-06) so the media path is known before stage 4 | Browse the TV/USB storage and your real SMB share, type with the keyboard, see thumbnails, copy a file, view a photo and a text file |
| **4** | **Playback**: media-path decision (R-06), loopback Range server, player + OSD, playlist/repeat/shuffle, resume/watched, audio-track selection, external subtitles | Video from SMB plays with controls and an .srt |
| **5** | **Embedded subtitles + PGS + DTS->AC-3** (EBML/MKV/MP4, PGS, DTS decoder, AC-3 encoder, stream rewriter) | JS-vs-Rust output matches on sample MKVs; hard files play on the TV |
| **6** | FTP/FTPS, SFTP, WebDAV/Nextcloud, S3, DLNA (all through the stage-3 browser) | Each protocol browsed from the TV |
| **7** | Cloud: OAuth/device code, Google Drive, OneDrive, Dropbox, MEGA (+ decision U-1) | Each cloud browsed and played |
| **8** | Performance/memory tuning, hardening, packaging polish, final docs and IPK | Full FEATURE_CHECKLIST.md review with the owner |

## Stage 3 progress
* **3a** - written in v0.3.0 (source only; see STAGE3A_HANDOFF.md): text engine (Latin/Greek/Cyrillic/Arabic/Persian), keyboard, focus/list/grid, local + fake backends, browser. CJK/Indic/Thai/Burmese fonts and the language loader moved to 3c.
* **3b**, **3c** - not started.

## Stage 3 is large: internal checkpoints
Clubbing three stages must not mean one giant untested drop. Stage 3 is delivered as checkpoint ZIPs, each buildable and TV-testable on its own (`NetFiles_Native_Stage_03a.zip`, ...):
* **3a** text engine + on-screen keyboard + focus/list/grid widgets + local and fake backends + browser screen (testable with no network).
* **3b** SMB (+ saved servers, add/edit-server dialogs) + thumbnails.
* **3c** jobs (copy/move/delete), search, photo/text viewers, settings, i18n, playback experiment.
The stage counts as done only after 3c is tested on the TV.

## Rules that stay
* Three facts are tracked separately for every item: written, compiled/CI-built, tested on the TV.
* No Rust compiler was available to the author in stages 1-2; expect a small CI-fix round per checkpoint, send the failing log.
* SMB needs a real server: the owner's share for TV tests; a Samba container in CI is planned but unverified.
