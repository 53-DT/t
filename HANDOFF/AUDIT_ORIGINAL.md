# Audit of the original application (NetFiles for webOS 0.3.0)

Source: `reference/original-netfiles-webos/` (copy of the ZIP the project owner supplied; MIT,
(c) 2026 Hamed Afra; DTS/AC-3 files LGPL-2.1+). 127 files, about 14,700 lines of JavaScript.
Everything below was read from that source, not taken from the README. File paths are relative to
`reference/original-netfiles-webos/`.

## 1. What the original is

A **hybrid webOS app**: an HTML/CSS/JS front end (Chromium) plus a **Node.js Luna service** that
implements every network protocol and serves files to the TV's `<video>` element over a loopback
HTTP server. Nothing is stored on the TV except settings in `localStorage`.

```
 app/ (HTML+CSS+JS UI, bundled by esbuild to chrome53)
   |  PalmServiceBridge luna://com.hamedafra.netfiles.service/{start,keepAlive}
   |  then HTTP+JSON on 127.0.0.1:7791 (random 16-byte token in X-Token / ?t=)
 src/service.js -> src/server/app.js (http server) -> backends/*.js -> src/smb/*.js, ssh2, megajs
   |  GET /f/<conn>/<path>  (HTTP Range)   <- <video>/<audio>/<img> read from here
 TV media pipeline (Chromium <video>)
```

Implications for a native rewrite: the UI toolkit, the media decoding/demuxing, text rendering, text
shaping, image decoding, input method, persistence and the loopback streaming all came **for free
from Chromium/webOS** and must be re-created or re-sourced (see section 12).

## 2. File inventory and responsibility

| Path | Lines | Responsibility |
|---|---|---|
| `app/src/browser.js` | 1499 | Main screen: sidebar, server add/edit dialogs, list/grid, sort, selection, search UI, jobs UI, settings menu, key handling, pointer handling |
| `app/src/player.js` | 645 | Video/audio player, OSD, playlist, repeat/shuffle, resume, subtitles (external, embedded text, PGS), audio-track menu, speed |
| `app/src/ui.js` | 313 | Layer stack, key codes, dialog/menu/prompt/confirm/toast, focus handling, long-press synthesis |
| `app/src/viewer.js` | 254 | Photo viewer (fit/fill/actual/free zoom up to 8x, pan, slideshow) and text viewer |
| `app/src/pgs.js` | 161 | PGS (Blu-ray image subtitle) display-set parser, RLE decoder, YCbCr->RGB, canvas draw |
| `app/src/api.js` | 179 | Luna bootstrap, HTTP client, NDJSON streaming, service restart/retry |
| `app/src/i18n.js`, `lang/*.js` | 115 + 18 packs | Strings, `{var}` interpolation, Persian digits, Jalali dates, size/time formatting, RTL |
| `app/src/langs.js` | 60 | Language-code tables, subtitle file language detection (`fileLang`), forced/SDH name detection |
| `app/src/icons.js` | 69 | 48 inline SVG icons + file-kind regexes (`kindOf`) |
| `app/src/settings.js`, `watched.js` | 30 + 38 | Settings defaults; watched flags and resume positions (localStorage) |
| `app/style.css` | 381 | Visual design (colours, sizes, layout) |
| `src/server/app.js` | 444 | HTTP API, Range streaming, DTS-converted streaming, search walker, embedded-sub endpoints |
| `src/server/backends/*.js` | ~5,900 | smb, ftp(+ftps), sftp, webdav(+nextcloud), s3, dlna, gdrive, onedrive, dropbox, mega, local |
| `src/smb/*.js` | ~1,570 | Full SMB 2/3 client: connection, NTLMv2/SPNEGO, crypto, srvsvc share enumeration |
| `src/server/media/*.js` | ~2,000 | EBML/MKV/MP4 parsers, embedded subtitle extraction, DTS decoder, AC-3 encoder, live DTS->AC-3 stream rewriter |
| `src/server/{jobs,discover,wol,subtitles,mime}.js`, `cloud/*.js` | ~800 | Copy/move jobs, SMB network scan, Wake-on-LAN, subtitle conversion + charset detection, OAuth/device-code/phone-page sign-in |
| `test/*.js`, `tools/*.js` | | Unit tests, live-server tests (need real servers/media files), build/icon/demo tools |

## 3. Local HTTP API (`src/server/app.js`) - every endpoint

Auth: `X-Token` header or `?t=`; only `/api/ping` is open. JSON errors `{error: CODE, message}` with
HTTP status from `STATUS` (ENOENT 404, EACCES/EPERM 403, EAUTH 401, EEXIST/ENOTEMPTY/EXDEV 409,
EBUSY 423, EFBIG 413, EINVAL/EBADREQ 400, ENOKEY 501, other 500).

| Endpoint | Behaviour to preserve |
|---|---|
| `GET /f/<conn>/<path>` | Range streaming (`bytes=a-b`, `a-`, `-n`; 416 on bad range; HEAD), `Accept-Ranges`, MIME by extension; for `.mkv/.mk3d` and `dts!=0` goes through the DTS->AC-3 rewriter; opens backend stream with `parallel: 4` |
| `GET /sub/<conn>/<path>` | Reads <=4 MiB subtitle file, converts to WebVTT with charset detection |
| `POST /api/connections` | Replace the connection list; reuses unchanged backends, closes removed |
| `POST /api/test` | Instantiate backend, `test()` + `list('/')`, report `{info, entries}` |
| `GET /api/list` | `list(path)` |
| `GET /api/stat`, `/api/space` | `stat`, `space` ({total,free}) |
| `GET /api/text` | `readFile` max 1 MiB, charset-decoded |
| `POST /api/mkdir`, `/api/touch`, `/api/rename`, `/api/delete` | mkdir; create empty file via `openWrite(overwrite=false)`; rename with name validation `[\\/:*?"<>|]` rejected; recursive delete of many paths |
| `POST /api/jobs`, `GET /api/jobs`, `POST /api/jobs/cancel`, `/api/jobs/clear` | Background copy/move queue (section 7) |
| `GET /api/search` | NDJSON streaming recursive search (section 8) |
| `GET /api/discover` | SMB scan + DLNA SSDP in parallel -> `{hosts, dlna}` |
| `POST /api/wol`, `GET /api/arp` | Wake-on-LAN, MAC lookup from `/proc/net/arp` |
| `GET /api/media/tracks` | Track list of an MKV/MP4 (for embedded subtitle menu and audio-language hints) |
| `GET /api/media/subs` | NDJSON of one embedded subtitle track, nearest-to-playhead first |
| `GET /api/cloud`, `POST /api/link/{start,cancel}`, `GET /api/link/wait`, `GET /api/updated` | Cloud sign-in state machine and refreshed-token hand-back |

## 4. Backend contract (`src/server/backends/CONTRACT.md`)

Paths are generic absolute `/a/b`, UTF-8 (Persian names must work). Methods: `test`, `list`,
`stat`, `createReadStream(path,{start,end})` (inclusive range, destroy aborts), `readFile(path,max)`
(EFBIG), `mkdir`, `rename`, `canRename`, `remove` (recursive), `openWrite(path, overwrite, size)`
-> `{chunkSize(), write(offset,buf), close()}` (contiguous offsets, EEXIST when not overwriting),
`space`, `close`; optional `openRead(path)` -> `{size, mtime, read(pos,len), close}` (SMB, local).
Error codes: ENOENT EACCES EAUTH EEXIST ENOTEMPTY ETIMEDOUT ECONNREFUSED EHOSTUNREACH ENOTFOUND
ECONNRESET EROFS EFBIG EIO. Idle connections close after about 2 minutes and reconnect on demand.
Cloud backends additionally take `hooks.onConfig(cfg)` to report refreshed tokens.

## 5. Protocols (all 12 server types are in scope)

| Type | Facts read from source |
|---|---|
| **SMB** | `smb.js` maps `/share/dir/file` (or a fixed share from `cfg.share`) to `src/smb/client.js`. Root lists shares via srvsvc `NetrShareEnum` level 1 over `\srvsvc` (DCE/RPC bind, opnum 15); hidden shares flagged. Dialects 2.0.2, 2.1, 3.0, 3.0.2, 3.1.1 negotiated; SMB 3.1.1 negotiate contexts (pre-auth integrity SHA-512, encryption AES-128-GCM and CCM); credits with multi-credit (64 KiB charge units, 2.1+); signing HMAC-SHA256 (2.x) and AES-CMAC (3.x) with KDF (SMB 3.1.1 uses the pre-auth hash); transform-header encryption (session-level and per-tree); NTLMv2 inside SPNEGO with MIC, key exchange via RC4, anonymous/guest login; reads in pipelined chunks, `openRead` handle, `createReadStream` honouring `parallel`; `diskSpace` via FS info; mkdir/rename/remove/openWrite. Port 445 only (no NetBIOS session). |
| **FTP / FTPS** | Plain FTP; explicit TLS (`AUTH TLS`, `PBSZ 0`, `PROT P`); implicit TLS on 990; passive EPSV then PASV; **TLS session reuse on data channels** (vsftpd/FileZilla require it); a pool of control connections because FTP does one transfer per connection (the TV player opens several Range streams); MLSD when MLST is advertised, else LIST parsing for Unix `ls -l` and DOS/IIS formats; ~2 min idle close. |
| **SFTP** | SSH via the `ssh2` JS library: password and keyboard-interactive; one SSH connection + one SFTP session multiplexed for all requests; SFTP v3 status codes; reopened after ~2 min idle. Private-key field exists in the contract (`privateKey`). |
| **WebDAV / Nextcloud / ownCloud** | PROPFIND listing, Basic **and Digest** auth, Range GET, MKCOL, MOVE, DELETE, PUT; Nextcloud is WebDAV at `<base>/remote.php/dav/files/<user>/`. |
| **S3** | Signature V4, path/virtual-host styles, MinIO/Wasabi/B2/R2/Ceph compatible, folders emulated with `/` prefixes and zero-byte markers, bucket list when no bucket set, **multipart uploads**, region config. |
| **DLNA / UPnP** | SSDP discovery (2.5 s), SOAP ContentDirectory Browse, DIDL-Lite -> paths (`/` = ObjectID 0), streams from `<res>` URLs with Range. Read-only (EROFS). |
| **Google Drive** | Drive API v3; `/` = My Drive + virtual read-only "Shared with me"; duplicate names made unique `name (2)` ordered by createdTime,id; Google Docs/Sheets/Slides/Drawings listed as `<name>.pdf` via export; own-key or built-in-key OAuth. |
| **OneDrive** | Microsoft Graph; paths as `/me/drive/root:/a/b:`; downloads from pre-authenticated redirect URL (no auth header); uploads <=4 MB single PUT else upload session; device-code sign-in. |
| **Dropbox** | API v2, optional base path (`cfg.path`); PKCE phone sign-in. (Team-account behaviour not audited.) |
| **MEGA** | `megajs` (AES, RSA, PBKDF2 key derivation, node-tree decryption, end-to-end encrypted transfers); supplies its own `fetch` + `crypto` shim; tree cached with TTL and patched locally; session re-login; **2-step login unsupported**. |
| **local** | Dev-only demo backend; not offered on the TV (no native equivalent needed). |

Cloud sign-in (`cloud/link.js`, `oauth.js`, `keys.js`): the built-in client IDs in `keys.js` are
**empty** in the supplied ZIP, so Google/OneDrive/Dropbox work only with the user's own app key
(entered on a phone) until IDs are registered (`docs/cloud-setup.md`). OneDrive: device-code flow.
Google/Dropbox: TV shows a QR code for a page **served by the TV on the LAN (port 7792)**; the phone
page performs the OAuth consent and returns the result. PKCE, refresh, 401 retry in `TokenManager`.

## 6. Media playback

* The TV's Chromium `<video>`/`<audio>` plays `http://127.0.0.1:7791/f/...`; container/codec support
  is whatever the TV decodes. The service only provides byte ranges.
* Features in `player.js`: play/pause, seek (OK/arrows with accumulating step 10/30/60 s, commit after
  700 ms), skip +-N s (5/10/15/30/60), FF/RW keys, speed 0.5/0.75/1/1.25/1.5/2, previous/next, playlist
  menu, repeat off/all/one/shuffle (shuffle order built once per cycle), resume (ask/always/never,
  saved when >30 s and <94 % of duration; >=94 % or ended = watched), auto-next, audio-track menu via
  `HTMLMediaElement.audioTracks` ("only one audio track" toast when <2), buffered-range display, error
  box with MediaError code, OSD auto-hide after 5 s, seek toast, play/pause flash, audio mode with
  artwork-less "audio-art" screen, Magic Remote pointer controls. Playlist = the folder in its current
  sort order or the search results.
* Mapping from `player.js`: BACK hides OSD (if playing), else closes; RED = subtitle menu; CH+/CH- =
  next/previous; PLAY/PAUSE/PLAYPAUSE/STOP/FF/RW; long OK = subtitle menu.

## 7. Subtitles (all paths must actually render)

1. **External files** `.srt .vtt .ass .ssa` next to the video. Candidates: same stem first, sorted by
   preferred language (`fileLang(name)` from tags such as `.fa.srt`), then the rest of the folder.
   Server converts to WebVTT: charset detection (BOM UTF-16LE/BE, strict UTF-8 validation, else
   **Windows-1256** table with Persian yeh/kaf normalisation), SRT comma->dot, ASS `Dialogue:` lines
   (tags `{...}` stripped, `\N`, `\h`). **ASS styling/positioning is dropped** (text only).
2. **Embedded text** (MKV `S_TEXT/UTF8|ASCII|ASS|SSA|WEBVTT`; MP4 `tx3g`, `text`, `wvtt`): read through
   the MKV **Cues** index (exact block positions; 8 concurrent block reads; blocks near the playhead
   first) or, without an index, a linear cluster scan limited to files <= 4 GiB (`ENOINDEX` otherwise);
   MP4 via the moov sample table including edit-list shift. ContentCompression (zlib / header-strip)
   undone. ASS text from blocks: fields after the 8th comma; `\p` vector drawings skipped.
3. **Embedded image** `S_HDMV/PGS`: raw display sets sent base64; `pgs.js` parses segments, decodes RLE,
   converts YCbCr to RGBA, draws on a canvas keyed to playback time (+ delay). VobSub/DVB are **not**
   supported in the original.
4. UI: subtitle menu (off / embedded / external), size S/M/L/XL (38/50/64/80 px at 1080p), background
   on/off, delay -5..+5 s, persisted style; **auto-selection rules** (`autoSubtitle`): preferred
   language file -> embedded text before image, full before SDH; untagged same-name file; forced
   subtitles in the audio language; settings `autoSubs`, `subLang` (auto/none/language), `forcedSubs`.
5. Track metadata list: language (ietf/ISO639), name, default flag, forced flag, codec; the track list
   also exposes audio tracks (used to decide the audio language for the subtitle rules).

## 8. Other services

* **Search** (`search()`): breadth-first walk with 4 concurrent `list` calls; scopes *folder / sub /
  all*; normalises Arabic yeh/kaf -> Persian and removes ZWNJ; skips hidden dot-directories; max 2000
  (cap 5000); NDJSON progress `{scanned,queued}`; stops when the client disconnects.
* **Jobs**: sequential queue; copy or move between any two connections; move uses `rename` when
  `canRename`; folder recursion; collision -> `name (2)`; refuses copying a folder into itself; chunked
  write with back-pressure (<=1 MiB chunks); cancel; partial destination removed on failure; progress
  `{files, filesDone, bytes, bytesDone, current, state, error}`; "clear finished".
* **Discovery** (`discover.js`): scans the /24 of each local IPv4 (64 parallel TCP probes to 445, 600 ms),
  names via NetBIOS node-status (UDP 137) then mDNS reverse PTR; DLNA via SSDP.
* **Wake-on-LAN** (`wol.js`): magic packet to UDP 9 and 7 on every broadcast address + limited
  broadcast + the host, 3 rounds; MAC learned from `/proc/net/arp` (also fed by `learnMac`). Offered for
  smb/ftp/ftps/sftp; on `ETIMEDOUT/EHOSTUNREACH/EHOSTDOWN/ENETUNREACH/ECONNREFUSED` the browser wakes
  the host and retries (`wakeAndRetry`).

## 9. DTS -> Dolby Digital conversion

`dts-stream.js` + `dca.js` (port of FFmpeg's DTS core decoder) + `ac3enc.js`
(CBR AC-3 encoder, long blocks only, no coupling/rematrixing; candidate bitrates 96-640 kbps in `dts-stream.js`; channel limits not audited) + `dca-tables.js`. For MKV with `A_DTS`
tracks it rewrites each DTS block into an AC-3 frame **inside the same EBML element size**, filling
gaps with Void elements, so file size, Cues and every Range request stay valid; `startFor()` finds the
cluster to restart from for a Range start; `Transformer` is a push-stream; `prepare()` caches
per-file facts (cache of 32). DTS-HD extension skipped; DTS in MP4/TS **not** converted. Setting
`dtsConvert` (default on). Test: `test/dts-stream.js in.mkv out.mkv` (needs a real MKV; none shipped).

## 10. UI/UX facts to reproduce

* Screen: left **sidebar** (saved servers, discovered devices, rescan, transfers, settings, add),
  top **toolbar** (search, paste, done-selecting, sort/view, more) + breadcrumbs, **content** (list rows
  80 px; grid tiles 236x262, gap 20, thumbnails for images < 12 MiB), hint bar with colour-key hints.
  Focus zones: `side`, `tools`, `list`. RTL mirrors the layout.
* Key map (webOS key codes): arrows 37-40, OK 13, BACK 461 (also ESC 27, Backspace 8 when not typing),
  RED 403, GREEN 404, YELLOW 405, BLUE 406, PLAY 415, PAUSE 19, PLAYPAUSE 179, STOP 413, FF 417, RW 412,
  CH_UP 33, CH_DOWN 34, INFO 457. **Long press OK** is synthesised (`{keyCode: OK, long: true}`).
  In RTL, LEFT means "next" (`dirKey`).
* Remote behaviour per screen is tabulated in the original README ("Using the remote"); file list:
  OK open/play, hold-OK or RED options, GREEN select mode, YELLOW view & sort, BLUE search, CH+/- page,
  PLAY plays the file, BACK = parent folder (then sidebar, then exit-confirm).
* Dialogs: modal layers with fields (text/password/chips), buttons (primary/danger), message line,
  menus with icons/checks/sub-labels/separators/disabled items, prompt, confirm, toasts (error variant).
* Item menu: open/play, play from start, mark watched/unwatched, show in folder (search results), rename,
  copy, move, delete (confirm setting), info (size/date/space). Multi-select menu: copy/move/delete/mark.
  More menu: select, new folder, new file (`Untitled.txt`), paste, go to folder, refresh.
  Sort: name/date/size/type, ascending/descending toggle, folders-first, grid/list.
* Add/edit server dialog per protocol with field sets (`connFields`): SMB host/port/user/pass/name/share/
  MAC; FTP/FTPS/SFTP host/port/user/pass/name/start folder/MAC (+TLS mode); WebDAV url/user/pass;
  Nextcloud base/user/app password; S3 endpoint/region/access/secret/bucket; MEGA email/password;
  DLNA from discovery; cloud via sign-in screen with QR/device code and "use my own app key". Host input
  cleaned (`cleanHost`); user `guest` = anonymous; MAC normalised.
* Photo viewer: fit/fill/actual(100 %)/free zoom (x1.25 steps, max 8x), pan with arrows, slideshow
  3-30 s, CH+/- zoom or page (setting), GREEN cycles fit->fill->actual, RED/INFO/long-OK zoom menu,
  caption with index and zoom label, preload next, wheel/drag/click on the Magic Remote.
  **No EXIF orientation handling** (Chromium 53 `<img>` ignores it).
* Text viewer: <= 1 MiB, charset-decoded, scrolls with arrows/CH.
* Settings (16 + actions): language, show hidden, confirm delete, reopen last folder (`nf.last`), scan
  network on start, resume (ask/always/never), auto-next, skip interval, load matching subtitles, subtitle
  language, forced subtitles, DTS convert, subtitle size, subtitle background, CH zoom, photo zoom (fit/
  fill), slideshow seconds, clear history, forget cloud keys, about.
* Persistence (all `localStorage`, keys): `nf.conns` (connection configs **including plaintext
  passwords/tokens**), `nf.<setting>` for each setting, `nf.sort`, `nf.view`, `nf.lang`, `nf.last`,
  `nf.searchScope`, `nf.subStyle`, `nf.repeat`, `nf.pos` (resume, max 300), `nf.watched` (max 5000),
  `nf.cloudKeys`.
* Visual design: dark theme (`bgColor #0e1116`, accent `#3fb6a8`), Vazirmatn font; see
  `app/style.css` and `docs/screenshots/*.png` (13 images: home, grid, photos, list, player, zoom,
  search, protocols, cloud, settings, languages, Persian, player-fa) - **these are the visual spec**.

## 11. i18n

18 languages (en fa ar de es fr hi id it ja ko my pt ru th tr vi zh), 238 string keys + `errors` map,
`{name}` interpolation, English fallback, RTL for fa/ar, Persian digits and **Jalali calendar** for fa,
size units from the pack (`sizeUnits` has 5 comma-separated units), per-language error texts. Already
converted to `assets/lang/*.json` and verified (see TEST_STATUS.md).

## 12. Things the original got from Chromium/webOS that a native app must replace

| Was provided by | Native replacement needed |
|---|---|
| Layout/CSS/animations/scrolling | Own UI toolkit on GLES2 (focus animation, virtual lists, scroll bars, RTL mirroring) |
| Text shaping, bidi, font fallback for 18 scripts | Shaper (e.g. rustybuzz) + bidi + fonts for Arabic/Persian/Devanagari/Thai/Burmese/CJK |
| Vazirmatn woff2 font (from npm, not in the ZIP) | Bundle Vazirmatn (OFL) + other fonts or use TV system fonts (probe) |
| `<img>` decoding (JPEG/PNG/GIF/WebP/BMP) + lazy loading | Rust decoders, downscaled thumbnail pipeline, memory budget |
| `<video>`/`<audio>` demux/decode/render + audioTracks + playbackRate | webOS media facility (decision gate, RISKS R-06) |
| TextTrack / `::cue` rendering | Native subtitle renderer composited over video |
| Canvas for PGS | Native GL texture of the decoded bitmap |
| `localStorage` | JSON files in a writable directory |
| On-screen keyboard for `<input>` | Own on-screen keyboard (or LG IME service - unverified) |
| Magic Remote pointer/wheel events | SDL mouse events |
| `fetch`, streams, AbortController | Rust async networking |
| TLS, DNS, certificates | Rust TLS + certificate store |
| Node `crypto`, `zlib`, `dgram`, `net` | RustCrypto crates, flate2/miniz, std/tokio sockets |
| Luna `start/keepAlive` | Not needed (single process); LS2 only if a webOS API requires it |

## 13. Observations on the original (affects the port)

1. The original was **developed on webOS 25 and "expected" to work on webOS 6+; older versions are
   untested**. Its service targets Node 8 syntax but its CONTRACT says webOS 6+ ships Node 12. It is
   **not evidence that this approach works on webOS 4.10 / Node 0.12.2**; the native port cannot rely on
   any behaviour of the original on this TV.
2. `keys.js` client IDs are empty (cloud works only with a user-supplied key).
3. No media sample files and no live-server fixtures are shipped; `test/dts-stream.js`, `test/mkv-subs.js`
   need a real MKV; `test/smb-live.js` and `test/backend-contract.js` need live servers.
4. Passwords/tokens are stored in plain text in `localStorage` (the port should at least keep file
   permissions tight; there is no secure store on webOS TV that was verified).
5. Embedded subtitles/DTS only for MKV (subs also MP4); `ENOINDEX` beyond 4 GiB without Cues.
6. The cloud phone page is **HTML served by the TV to a phone's browser** - it is not the TV's UI, but it
   is HTML. Needs an explicit decision from the project owner (KNOWN_ISSUES U-1).
