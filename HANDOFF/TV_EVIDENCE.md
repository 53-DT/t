# CORRECTION (Stage 3a, from the 0.2.1 log `tv-logs/stage2-tv-session-02-v021.txt`)
The statement below that "LG's SDL reports the scancode number in the sym field" is **wrong**. The TV's `SDL_KeyboardEvent` has 4 extra
bytes before `state` (`state @16, repeat @17, scancode @20, sym @24, mod @28`); the old parser read every field 4 bytes early. Evidence: OK shows
`mod=0xd` (= SDLK_RETURN) and the arrows' `mod` is the low 16 bits of `0x4000004f..52`. Real values: Up sc 82 / sym 0x40000052, Down 81, Left 80,
Right 79, OK 40 / 13, pointer-wake scancode 484 / sym 0. Back is still not a key (window minimised). Details: STAGE3A_HANDOFF.md section 1.
Not yet pressed on the TV: colour/number/Exit/Info/media/CH keys. Magic Remote click coordinates are unreliable (down 687,731 / up 1914,843).

# TV evidence (owner-run, LG 43UM7600PTA, webOS 4.10.2, 2026-12-08)

Source: `HANDOFF/tv-logs/stage2-tv-session-01.txt` (terminal capture of `/media/developer/netfiles-stage2.log` + Stage 1 probe).
Everything in the "Confirmed" column comes from that log or from the owner's direct observation.

## Confirmed on the TV
| Item | Evidence |
|---|---|
| Stage 2 IPK installs and launches (soft-float) | log starts; argv `{"@system_native_app":true,"nid":"com.netfiles.native"}` |
| SDL 2.0.5, only compiled-in driver `wayland`, `SDL_Init(VIDEO)` ok | log |
| Fullscreen-desktop window 1920x1080 + GLES context on the **first** attempt (alpha 8) | log; vsync on |
| GL: `OpenGL ES 3.2 v1.r11p0`, renderer `Mali-TDVX`, vendor `ARM`, GLSL ES 3.20 | log |
| Render loop ~60 fps for 520 s, no GL errors | `alive:` lines |
| Env when launched by the system: `XDG_RUNTIME_DIR=/tmp/xdg`, `WAYLAND_DISPLAY` unset (works anyway) | log |
| Mouse/Magic-Remote wheel events, both directions | `MOUSE wheel 0,1 / 0,-1` |
| App keeps running after being minimised and is restored | MINIMIZED @28.07 ... RESTORED @31.22, loop continued (fps dipped to 40 while hidden) |

## Remote key findings (this is what `src/input.rs` now encodes)
LG's SDL reports the **SDL scancode number in the `sym` field** and only 1/0 (down/up) in `scancode`; the `mod` field repeats `sym`.
| sym (hex/dec) | SDL name shown | Meaning |
|---|---|---|
| 0x52 / 82 'R' | | SDL_SCANCODE_UP -> **Up** |
| 0x51 / 81 'Q' | | SDL_SCANCODE_DOWN -> **Down** |
| 0x50 / 80 'P' | | SDL_SCANCODE_LEFT -> **Left** |
| 0x4f / 79 'O' | | SDL_SCANCODE_RIGHT -> **Right** |
| 0x28 / 40 '(' (`mod=0xd`) | | SDL_SCANCODE_RETURN -> **OK** (INFERRED, not yet confirmed on screen) |
| 0x1e4 / 484 | | pointer activation (appears with `WINDOW ENTER` before the first wheel event); not a button |

Why the first D-pad fix was reversed: it assumed the letters Q/R/O/P stood for Up/Down/Left/Right in that order. The numbers are SDL scancodes, where 79=Right, 80=Left, 81=Down, 82=Up. The owner's observation (all four reversed) matches this table on both axes. The log itself cannot say which physical button produced which symbol (it was not annotated); the table rests on the scancode numbering plus the observed inversion. Re-confirm with the 0.2.1 build.

## Back button
Pressing Back produced `WINDOW SIZE_CHANGED`, `WINDOW MINIMIZED`, `FOCUS_LOST`, `LEAVE` **with no key event before them** (the only key event nearby is the key-up of the pointer-activation key). So, for this one capture, webOS handles Back itself (minimises the app) and the app receives no Back key. Home would look the same. The app is not killed; it keeps running hidden. 0.2.1 pauses rendering while minimised.
Open design question for Stage 3: how to give the app its own "Back"/exit (options: Magic Remote right-click if it arrives as a mouse button, a colour/Exit key if one arrives as a key, a dedicated on-screen Back/Exit tile, or treating MINIMIZED as "go back one level, exit when at the top"). Press every remaining remote key once with the 0.2.1 build and send the log to find out which ones reach the app.

## Not yet established
OK mapping on screen; Back/colour/media/number keys; text input; Luna lifecycle; whether the process should exit instead of lingering when minimised.
