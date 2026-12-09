# Feature checklist (every original feature, tracked until done)

Status words: **DONE** (verified in the way stated), **PARTIAL**, **NOT STARTED**, **BLOCKED** (cannot proceed without something listed).
"DONE (written)" = source exists but has **not** been compiled by anyone; see TEST_STATUS.md for exactly what was run.
Source column is relative to `reference/original-netfiles-webos/` (`app/src/` or `src/server/` prefixes omitted where obvious).


## A. Connections and protocols

| ID | Feature | Original source | Status | Note |
|---|---|---|---|---|
| C-01 | SMB: SMB2/3 dialects 2.0.2-3.1.1 negotiate, credits/multi-credit | src/smb/connection.js | NOT STARTED |  |
| C-02 | SMB: NTLMv2 in SPNEGO, MIC, key exchange, guest/anonymous | src/smb/ntlm.js | NOT STARTED |  |
| C-03 | SMB: signing (HMAC-SHA256, AES-CMAC, KDF 3.1.1 pre-auth hash) | src/smb/connection.js, crypto.js | NOT STARTED |  |
| C-04 | SMB: encryption AES-128-CCM/GCM (session + tree) | src/smb/connection.js | NOT STARTED |  |
| C-05 | SMB: share enumeration via srvsvc NetrShareEnum (hidden flag) | src/smb/srvsvc.js | NOT STARTED |  |
| C-06 | SMB: readdir, stat, openRead, ranged streaming, mkdir, rename, delete (recursive), openWrite, disk space | src/smb/client.js | NOT STARTED |  |
| C-07 | SMB backend path model: fixed share or /share/dir/file; EXDEV across shares | src/server/backends/smb.js | NOT STARTED |  |
| C-10 | FTP/FTPS: explicit+implicit TLS, EPSV/PASV, TLS session reuse, control-connection pool | backends/ftp.js | NOT STARTED |  |
| C-11 | FTP: MLSD and LIST parsing (Unix, DOS/IIS), full write ops | backends/ftp.js | NOT STARTED |  |
| C-20 | SFTP: password + keyboard-interactive (+private key), multiplexed session, v3 status codes | backends/sftp.js | NOT STARTED |  |
| C-30 | WebDAV: PROPFIND, Basic+Digest, Range GET, MKCOL, MOVE, DELETE, PUT | backends/webdav.js | NOT STARTED |  |
| C-31 | Nextcloud/ownCloud helper (remote.php/dav/files/<user>/) | browser.js toConfig | NOT STARTED |  |
| C-40 | S3: SigV4, path/virtual host, bucket listing, folder emulation, multipart upload, S3-compatibles | backends/s3.js | NOT STARTED |  |
| C-50 | DLNA: SSDP discovery, SOAP ContentDirectory, DIDL-Lite tree, ranged streaming, read-only | backends/dlna.js | NOT STARTED |  |
| C-60 | Google Drive: API v3, Shared-with-me, duplicate-name rule, Docs exported as PDF | backends/gdrive.js | NOT STARTED |  |
| C-61 | OneDrive: Graph, redirect download, small PUT + upload session | backends/onedrive.js | NOT STARTED |  |
| C-62 | Dropbox: API v2 | backends/dropbox.js | NOT STARTED |  |
| C-63 | MEGA: login, key derivation, node tree decrypt, encrypted transfers, re-login | backends/mega.js | NOT STARTED |  |
| C-70 | OAuth TokenManager (refresh, 401 retry, onConfig hand-back) | cloud/oauth.js, http.js | NOT STARTED |  |
| C-71 | Cloud sign-in: OneDrive device code | cloud/link.js | NOT STARTED |  |
| C-72 | Cloud sign-in: Google/Dropbox phone page + QR + own app key (needs owner decision U-1) | cloud/link.js, browser.js cloudSignIn | NOT STARTED |  |
| C-80 | Backend contract: error code model, reconnect, idle close ~2 min, test() | backends/CONTRACT.md | NOT STARTED |  |

## B. Network services

| ID | Feature | Original source | Status | Note |
|---|---|---|---|---|
| N-01 | SMB network scan of local /24s (TCP 445), NetBIOS + mDNS names | server/discover.js | NOT STARTED |  |
| N-02 | DLNA discovery in the same scan | backends/dlna.js discover | NOT STARTED |  |
| N-03 | Wake-on-LAN packets (UDP 9/7, all broadcasts, 3 rounds) | server/wol.js | NOT STARTED |  |
| N-04 | MAC learning from ARP table + MAC field normalisation | wol.js arp, browser.js normMac | NOT STARTED |  |
| N-05 | wakeAndRetry on timeout/unreachable errors, waking indicator | browser.js wakeAndRetry | NOT STARTED |  |

## C. Browser and file operations

| ID | Feature | Original source | Status | Note |
|---|---|---|---|---|
| B-01 | Sidebar: servers, discovered devices, rescan, transfers, settings, add server | browser.js renderSide | NOT STARTED |  |
| B-02 | Add/edit server dialogs per protocol (fields in section 10 of the audit) | browser.js connFields/toConfig/editConn | NOT STARTED |  |
| B-03 | Server menu: open, edit/sign in again, wake up, remove (confirm) | browser.js connMenu | NOT STARTED |  |
| B-04 | Test connection + save | app.js /api/test | NOT STARTED |  |
| B-05 | List view (80 px rows) and grid view (236x262 tiles), windowed rendering, scroll bar | browser.js renderListView/GridView | PARTIAL | 3a: written, uncompiled, untested on TV |
| B-06 | Thumbnails for images < 12 MiB | browser.js renderGridView | NOT STARTED |  |
| B-07 | Sort name/date/size/type, asc/desc, folders first; view mode persisted | browser.js sortEntries/sortViewMenu | PARTIAL | 3a: name/size/date, no type sort, not persisted; written only |
| B-08 | Hidden-file filter (setting) | browser.js applyEntries | PARTIAL | 3a toolbar toggle; not a persisted setting; written only |
| B-09 | Breadcrumbs, parent entry, back navigation stack with selection restore, go-to-folder | browser.js | NOT STARTED |  |
| B-10 | Reopen last folder (nf.last) | browser.js | NOT STARTED |  |
| B-11 | Select mode + multi-select (copy/move/delete/mark) | browser.js | NOT STARTED |  |
| B-12 | Item menu (open/play/from start/watched/show in folder/rename/copy/move/delete/info) | browser.js itemMenu | NOT STARTED |  |
| B-13 | New folder, new file (empty), rename with invalid-name check, delete with confirm setting | browser.js toolAction | NOT STARTED |  |
| B-14 | Clipboard copy/cut and paste into current folder | browser.js | NOT STARTED |  |
| B-15 | Info dialog (size/date/space) | browser.js showInfo, /api/space | PARTIAL | 3a: size/date/path; no free space; written only |
| B-16 | Error texts per code, per language; loading/empty/error states | i18n.js errText, emptyState | NOT STARTED |  |
| B-17 | Watched mark and progress bar on tiles/rows | watched.js, browser.js watchMark | NOT STARTED |  |

## D. Search and jobs

| ID | Feature | Original source | Status | Note |
|---|---|---|---|---|
| S-01 | Streaming recursive search, scopes folder/sub/all, 4 workers, cap 2000/5000, normalisation (yeh/kaf/ZWNJ) | app.js search | NOT STARTED |  |
| S-02 | Search UI: input chips, results with folder path, show in folder | browser.js | NOT STARTED |  |
| J-01 | Copy/move queue between any two connections, rename shortcut, collision suffix, self-copy guard | server/jobs.js | NOT STARTED |  |
| J-02 | Jobs UI: progress, cancel, clear | browser.js showJobs | NOT STARTED |  |

## E. Viewers

| ID | Feature | Original source | Status | Note |
|---|---|---|---|---|
| V-01 | Photo viewer: fit/fill/actual/free zoom (x1.25, max 8x), pan, preload, caption | viewer.js | NOT STARTED |  |
| V-02 | Slideshow 3-30 s, CH zoom/page setting, remote mapping | viewer.js | NOT STARTED |  |
| V-03 | Photo decoding JPEG/PNG/GIF/WebP/BMP with memory-safe downscaling/tiling (HEIC/AVIF were not decodable in Chromium 53; decide) | viewer.js | NOT STARTED |  |
| V-04 | Text viewer <= 1 MiB with charset detection and scrolling | viewer.js openText | NOT STARTED |  |

## F. Player

| ID | Feature | Original source | Status | Note |
|---|---|---|---|---|
| P-01 | Loopback/pipeline feeding network media with HTTP-Range-equivalent random access | app.js stream | NOT STARTED |  |
| P-02 | Play/pause/stop/seek (accumulating steps), skip N s, FF/RW, speed, buffered display | player.js | NOT STARTED |  |
| P-03 | OSD layout, auto-hide, seek toast, state flash, spinner, error box | player.js | NOT STARTED |  |
| P-04 | Playlist, prev/next, repeat off/all/one/shuffle, auto-next, playlist menu | player.js | NOT STARTED |  |
| P-05 | Resume (ask/always/never), watched at >=94 %, position store (300) | player.js savePos | NOT STARTED |  |
| P-06 | Audio-track selection menu | player.js audioMenu | NOT STARTED |  |
| P-07 | Audio-only mode screen | player.js | NOT STARTED |  |
| P-08 | Magic Remote pointer controls on player | player.js | NOT STARTED |  |
| P-09 | Video plane + GLES2 UI coexistence (alpha), hardware decode path (R-05/R-06) | n/a (new) | NOT STARTED |  |

## G. Subtitles

| ID | Feature | Original source | Status | Note |
|---|---|---|---|---|
| U-01 | External srt/vtt/ass/ssa: discovery next to video, matching/ordering, charset detection (UTF-8/16, CP1256), conversion, **rendering** | subtitles.js, player.js | NOT STARTED |  |
| U-02 | ASS dialogue text extraction (styling dropped as in original; consider improving) | subtitles.js | NOT STARTED |  |
| U-03 | Embedded MKV text subs via Cues index (+ linear scan <= 4 GiB), ContentCompression | media/embedded.js, mkv.js | NOT STARTED |  |
| U-04 | Embedded MP4 text subs (tx3g/text/wvtt) with edit-list shift | media/mp4.js | NOT STARTED |  |
| U-05 | Embedded PGS: segment parse, RLE, palette, composition, timed **rendering** | pgs.js | NOT STARTED |  |
| U-06 | Track list (audio/sub): language, name, default, forced, codec | embedded.js tracks | NOT STARTED |  |
| U-07 | Subtitle menu: off/embedded/external, size S/M/L/XL, background, delay -5..+5 | player.js subMenu | NOT STARTED |  |
| U-08 | Auto-selection rules (language, SDH, forced, untagged) | player.js autoSubtitle, langs.js | NOT STARTED |  |
| U-09 | Subtitle text rendering: shaping/bidi (Persian etc.), outline/background, timing with delay | n/a (new) | NOT STARTED |  |

## H. DTS

| ID | Feature | Original source | Status | Note |
|---|---|---|---|---|
| D-01 | DTS core decoder port | media/dca.js, dca-tables.js | NOT STARTED |  |
| D-02 | AC-3 encoder port | media/ac3enc.js | NOT STARTED |  |
| D-03 | Live same-size MKV rewrite, Range start cluster search, cache | media/dts-stream.js | NOT STARTED |  |
| D-04 | dtsConvert setting + ?dts=0 | settings.js, app.js | NOT STARTED |  |

## I. Settings, persistence, i18n

| ID | Feature | Original source | Status | Note |
|---|---|---|---|---|
| T-01 | All 16 settings with defaults + menus + clear history + forget keys + about | settings.js, browser.js settings | NOT STARTED |  |
| T-02 | Persistence of conns/settings/sort/view/lang/last/searchScope/subStyle/repeat/pos/watched/cloudKeys as files | localStorage keys | NOT STARTED | plain-text credentials as in original |
| L-01 | Language JSON packs (18) + index + RTL flags exported and verified | app/src/lang/*.js | DONE | assets/lang/*.json; verified by tools/check-lang-json.js |
| L-02 | Icons exported to JSON (48 SVG fragments + kind regexes) | app/src/icons.js | DONE | assets/icons.json; renderer is NOT STARTED (I-04) |
| L-03 | i18n runtime: t() with {var}, fallback, Persian digits, Jalali dates, size units, fmtTime, errText | i18n.js | NOT STARTED |  |
| L-04 | RTL layout mirroring and RTL arrow semantics | ui.js dirKey, browser.js | NOT STARTED |  |
| L-05 | Subtitle language tables (langs.js) incl. fileLang/forced/SDH detection | langs.js | NOT STARTED |  |

## J. Input and UI toolkit

| ID | Feature | Original source | Status | Note |
|---|---|---|---|---|
| I-01 | SDL2 window + GLES2 context via dlopen FFI | n/a (new) | DONE (TV, Stage 2.x) | owner logs |
| I-02 | Remote key map (arrows, OK, Back, colours, media, CH, Info), long-press OK synthesis | ui.js K, longpress | PARTIAL | D-pad/OK TV-verified; Back = minimise; other keys unknown |
| I-03 | Magic Remote pointer: click/hover/wheel/drag | browser.js bindPointer, viewer.js | NOT STARTED |  |
| I-04 | Renderer: quad batching, rounded rects, textures, glyph atlas, SVG-icon rasteriser, clipping, scrolling, animations | n/a (new) | NOT STARTED |  |
| I-05 | Layers: dialog, menu, prompt, confirm, toast; focus rules | ui.js | PARTIAL | 3a: dialog + toast written only |
| I-06 | On-screen keyboard (replaces browser IME) | n/a (new) | PARTIAL | 3a: EN/FA/RU keyboard written, uncompiled, untested on TV |
| I-07 | Visual parity with screenshots (docs/screenshots) and style.css | style.css | NOT STARTED |  |

## K. Platform and build

| ID | Feature | Original source | Status | Note |
|---|---|---|---|---|
| X-01 | Git-ready repository layout, .gitignore/.gitattributes, licences |  | DONE (written) |  |
| X-02 | Rust toolchain pin, Cargo files, ARMv7 target config (softfp + hardfp) |  | DONE (written, not compiled) |  |
| X-03 | GitHub Actions: host tests, zig cross-build x2, IPK, verify, qemu smoke, artifacts |  | DONE (written, never run) |  |
| X-04 | IPK packaging scripts (ares-package + manual fallback) and static verifier |  | DONE (structure tested on a synthetic ELF only) |  |
| X-05 | Platform probe binary (libs/symbols/ABI/fonts/paths) + shell probe for the TV |  | DONE (written; Rust not compiled; never run on a TV) |  |
| X-06 | webOS app lifecycle (launch params, suspend, exit) |  | NOT STARTED |  |
| X-07 | Native app installs and launches on the TV |  | BLOCKED | needs owner to try the stage-1 IPK (R-01) |
| X-08 | Third-party notices file (THIRD_PARTY.md) when crates/fonts are added |  | NOT STARTED |  |
| X-09 | FinNative / PlxNative inspection |  | BLOCKED | needs network access (not available in stage 1) |

**Totals:** 97 items. Done: 7 (resources + build foundation). Everything else is not started or blocked.
