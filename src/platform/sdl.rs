//! SDL2 through `dlopen` (no link-time dependency, see dl.rs / decision D-01).
//!
//! Only the SDL 2.0.0-2.0.5 API is used (the TV reports SDL 2.0.5). Struct layouts that
//! SDL defines in headers are re-declared here by offset; `parse_event` is pure so the
//! offsets are covered by host unit tests.

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};

use crate::dl::Library;

// ---- constants (SDL_stdinc / SDL_video / SDL_events, stable since 2.0.0) --------------
pub const SDL_INIT_VIDEO: u32 = 0x0000_0020;
pub const SDL_INIT_EVENTS: u32 = 0x0000_4000;

pub const SDL_WINDOW_FULLSCREEN: u32 = 0x0000_0001;
pub const SDL_WINDOW_OPENGL: u32 = 0x0000_0002;
pub const SDL_WINDOW_SHOWN: u32 = 0x0000_0004;
pub const SDL_WINDOW_FULLSCREEN_DESKTOP: u32 = SDL_WINDOW_FULLSCREEN | 0x0000_1000;

pub const SDL_WINDOWPOS_UNDEFINED: c_int = 0x1FFF_0000;

pub const SDL_GL_RED_SIZE: c_int = 0;
pub const SDL_GL_GREEN_SIZE: c_int = 1;
pub const SDL_GL_BLUE_SIZE: c_int = 2;
pub const SDL_GL_ALPHA_SIZE: c_int = 3;
pub const SDL_GL_DOUBLEBUFFER: c_int = 5;
pub const SDL_GL_DEPTH_SIZE: c_int = 6;
pub const SDL_GL_CONTEXT_MAJOR_VERSION: c_int = 17;
pub const SDL_GL_CONTEXT_MINOR_VERSION: c_int = 18;
pub const SDL_GL_CONTEXT_PROFILE_MASK: c_int = 20;
pub const SDL_GL_CONTEXT_PROFILE_ES: c_int = 0x0004;

const EV_QUIT: u32 = 0x100;
const EV_WINDOW: u32 = 0x200;
const EV_KEYDOWN: u32 = 0x300;
const EV_KEYUP: u32 = 0x301;
const EV_MOUSEMOTION: u32 = 0x400;
const EV_MOUSEBUTTONDOWN: u32 = 0x401;
const EV_MOUSEBUTTONUP: u32 = 0x402;
const EV_MOUSEWHEEL: u32 = 0x403;

/// Opaque `SDL_Window*` / `SDL_GLContext`.
pub type Handle = *mut c_void;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct SdlVersion {
    major: u8,
    minor: u8,
    patch: u8,
}

/// `SDL_DisplayMode` on a 32-bit target is 20 bytes.
#[repr(C)]
struct SdlDisplayMode {
    format: u32,
    w: c_int,
    h: c_int,
    refresh_rate: c_int,
    driverdata: *mut c_void,
}

/// Buffer for `SDL_Event`. The real union is 56 bytes in SDL 2.0.5; 64 bytes with 8-byte
/// alignment is safe for every later SDL 2 release too.
#[repr(C, align(8))]
struct RawEvent([u8; 64]);

/// A decoded SDL event (only the kinds Stage 2 uses).
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Quit,
    Window { event: u8, data1: i32, data2: i32 },
    /// `lg_layout` is true when the event had the TV's layout (see `parse_key`).
    Key { down: bool, repeat: bool, scancode: i32, keycode: i32, modifiers: u16, lg_layout: bool },
    MouseMotion { x: i32, y: i32 },
    MouseButton { down: bool, button: u8, x: i32, y: i32 },
    MouseWheel { x: i32, y: i32 },
    Other(u32),
}

fn u32_at(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}
fn i32_at(b: &[u8], off: usize) -> i32 {
    u32_at(b, off) as i32
}

/// Decodes a raw `SDL_Event` buffer (little-endian ARM / x86 layout, SDL 2.0.x).
/// `b` must be at least 32 bytes.
pub fn parse_event(b: &[u8]) -> Event {
    let ty = u32_at(b, 0);
    match ty {
        EV_QUIT => Event::Quit,
        // type, timestamp, windowID, event(u8) @12, pad[3], data1 @16, data2 @20
        EV_WINDOW => Event::Window { event: b[12], data1: i32_at(b, 16), data2: i32_at(b, 20) },
        EV_KEYDOWN | EV_KEYUP => parse_key(b, ty == EV_KEYDOWN),
        // type, timestamp, windowID, which, state, x @20, y @24, xrel, yrel
        EV_MOUSEMOTION => Event::MouseMotion { x: i32_at(b, 20), y: i32_at(b, 24) },
        // type, timestamp, windowID, which, button(u8) @16, state(u8) @17, clicks, pad, x @20, y @24
        EV_MOUSEBUTTONDOWN | EV_MOUSEBUTTONUP => Event::MouseButton {
            down: ty == EV_MOUSEBUTTONDOWN,
            button: b[16],
            x: i32_at(b, 20),
            y: i32_at(b, 24),
        },
        // type, timestamp, windowID, which, x @16, y @20
        EV_MOUSEWHEEL => Event::MouseWheel { x: i32_at(b, 16), y: i32_at(b, 20) },
        other => Event::Other(other),
    }
}

/// Decodes a keyboard event, accepting two layouts.
///
/// Standard SDL 2.0.5: `type, timestamp, windowID, state(u8) @12, repeat(u8) @13, pad, keysym
/// { scancode @16, sym @20, mod(u16) @24 }`.
///
/// LG webOS 4.10 (EVIDENCE, netfiles-stage2.log of 2026-12-08): the TV's SDL carries four extra
/// bytes before `state`, so the same fields sit 4 bytes later: `state @16, repeat @17, scancode
/// @20, sym @24, mod @28`. Read with the standard offsets that gave `scancode` = 1/0 (the
/// press/release state), `sym` = the real SCANCODE (0x4f/0x50/0x51/0x52/0x28) and `mod` = the low
/// 16 bits of the real keycode (OK showed `mod=0xd` = SDLK_RETURN, the arrows 0x4f.. = the low
/// bits of SDLK_RIGHT 0x4000004f ...). That is why Stages 2.0-2.2 appeared to receive "scancode
/// numbers in sym". A real scancode is never 0 or 1 (and never has only bits 0 and 8 set),
/// whereas the state/repeat pair read as a u32 is exactly that, which tells the layouts apart.
fn parse_key(b: &[u8], down: bool) -> Event {
    let first = u32_at(b, 16);
    if (first & !0x0101u32) == 0 {
        Event::Key {
            down,
            repeat: b[17] != 0,
            scancode: i32_at(b, 20),
            keycode: i32_at(b, 24),
            modifiers: u16::from_le_bytes([b[28], b[29]]),
            lg_layout: true,
        }
    } else {
        Event::Key {
            down,
            repeat: b[13] != 0,
            scancode: i32_at(b, 16),
            keycode: i32_at(b, 20),
            modifiers: u16::from_le_bytes([b[24], b[25]]),
            lg_layout: false,
        }
    }
}

/// Human-readable name of an `SDL_WindowEventID`.
pub fn window_event_name(id: u8) -> &'static str {
    match id {
        1 => "SHOWN",
        2 => "HIDDEN",
        3 => "EXPOSED",
        4 => "MOVED",
        5 => "RESIZED",
        6 => "SIZE_CHANGED",
        7 => "MINIMIZED",
        8 => "MAXIMIZED",
        9 => "RESTORED",
        10 => "ENTER",
        11 => "LEAVE",
        12 => "FOCUS_GAINED",
        13 => "FOCUS_LOST",
        14 => "CLOSE",
        _ => "?",
    }
}

type FnGetVersion = unsafe extern "C" fn(*mut SdlVersion);
type FnSetHint = unsafe extern "C" fn(*const c_char, *const c_char) -> c_int;
type FnInit = unsafe extern "C" fn(u32) -> c_int;
type FnVoid = unsafe extern "C" fn();
type FnGetError = unsafe extern "C" fn() -> *const c_char;
type FnCurDriver = unsafe extern "C" fn() -> *const c_char;
type FnNumDrivers = unsafe extern "C" fn() -> c_int;
type FnGetDriver = unsafe extern "C" fn(c_int) -> *const c_char;
type FnGlSetAttr = unsafe extern "C" fn(c_int, c_int) -> c_int;
type FnCreateWindow = unsafe extern "C" fn(*const c_char, c_int, c_int, c_int, c_int, u32) -> Handle;
type FnDestroyWindow = unsafe extern "C" fn(Handle);
type FnGlCreateContext = unsafe extern "C" fn(Handle) -> Handle;
type FnGlDeleteContext = unsafe extern "C" fn(Handle);
type FnGlGetProc = unsafe extern "C" fn(*const c_char) -> *mut c_void;
type FnGlSwap = unsafe extern "C" fn(Handle);
type FnGlSwapInterval = unsafe extern "C" fn(c_int) -> c_int;
type FnPollEvent = unsafe extern "C" fn(*mut RawEvent) -> c_int;
type FnWindowSize = unsafe extern "C" fn(Handle, *mut c_int, *mut c_int);
type FnDisplayMode = unsafe extern "C" fn(c_int, *mut SdlDisplayMode) -> c_int;
type FnTicks = unsafe extern "C" fn() -> u32;
type FnDelay = unsafe extern "C" fn(u32);
type FnKeyName = unsafe extern "C" fn(i32) -> *const c_char;

/// Loads one symbol as a function pointer of type `T`.
///
/// SAFETY: `T` must be an `extern "C"` function pointer type matching the real C
/// signature; this is checked only by size here.
unsafe fn load<T: Copy>(lib: &Library, name: &str) -> Result<T, String> {
    let p = lib.symbol(name).ok_or_else(|| format!("SDL2 does not export {}", name))?;
    if std::mem::size_of::<T>() != std::mem::size_of::<*mut c_void>() {
        return Err(format!("internal error: bad fn pointer type for {}", name));
    }
    Ok(std::mem::transmute_copy::<*mut c_void, T>(&p))
}

fn cstr_to_string(p: *const c_char) -> String {
    if p.is_null() {
        String::new()
    } else {
        // SAFETY: SDL returns NUL-terminated strings that stay valid until the next call.
        unsafe { CStr::from_ptr(p).to_string_lossy().into_owned() }
    }
}

pub struct Sdl {
    _lib: Library,
    get_version: FnGetVersion,
    set_hint: FnSetHint,
    init: FnInit,
    quit: FnVoid,
    get_error: FnGetError,
    cur_driver: FnCurDriver,
    num_drivers: FnNumDrivers,
    get_driver: FnGetDriver,
    gl_set_attr: FnGlSetAttr,
    create_window: FnCreateWindow,
    destroy_window: FnDestroyWindow,
    gl_create_context: FnGlCreateContext,
    gl_delete_context: FnGlDeleteContext,
    gl_get_proc: FnGlGetProc,
    gl_swap: FnGlSwap,
    gl_swap_interval: FnGlSwapInterval,
    poll_event: FnPollEvent,
    window_size: FnWindowSize,
    drawable_size: FnWindowSize,
    display_mode: FnDisplayMode,
    ticks: FnTicks,
    delay: FnDelay,
    key_name: FnKeyName,
}

impl Sdl {
    /// dlopens SDL2 and resolves every function Stage 2 needs.
    pub fn load() -> Result<Sdl, String> {
        let mut last_err = String::new();
        let mut lib: Option<Library> = None;
        for name in ["libSDL2-2.0.so.0", "libSDL2.so", "libSDL2-2.0.so"] {
            match Library::open(name) {
                Ok(l) => {
                    lib = Some(l);
                    break;
                }
                Err(e) => last_err = format!("{}: {}", name, e),
            }
        }
        let lib = lib.ok_or_else(|| format!("cannot load SDL2 ({})", last_err))?;
        // SAFETY: every type alias above matches the SDL 2.0 C prototype of that name.
        unsafe {
            Ok(Sdl {
                get_version: load(&lib, "SDL_GetVersion")?,
                set_hint: load(&lib, "SDL_SetHint")?,
                init: load(&lib, "SDL_Init")?,
                quit: load(&lib, "SDL_Quit")?,
                get_error: load(&lib, "SDL_GetError")?,
                cur_driver: load(&lib, "SDL_GetCurrentVideoDriver")?,
                num_drivers: load(&lib, "SDL_GetNumVideoDrivers")?,
                get_driver: load(&lib, "SDL_GetVideoDriver")?,
                gl_set_attr: load(&lib, "SDL_GL_SetAttribute")?,
                create_window: load(&lib, "SDL_CreateWindow")?,
                destroy_window: load(&lib, "SDL_DestroyWindow")?,
                gl_create_context: load(&lib, "SDL_GL_CreateContext")?,
                gl_delete_context: load(&lib, "SDL_GL_DeleteContext")?,
                gl_get_proc: load(&lib, "SDL_GL_GetProcAddress")?,
                gl_swap: load(&lib, "SDL_GL_SwapWindow")?,
                gl_swap_interval: load(&lib, "SDL_GL_SetSwapInterval")?,
                poll_event: load(&lib, "SDL_PollEvent")?,
                window_size: load(&lib, "SDL_GetWindowSize")?,
                drawable_size: load(&lib, "SDL_GL_GetDrawableSize")?,
                display_mode: load(&lib, "SDL_GetCurrentDisplayMode")?,
                ticks: load(&lib, "SDL_GetTicks")?,
                delay: load(&lib, "SDL_Delay")?,
                key_name: load(&lib, "SDL_GetKeyName")?,
                _lib: lib,
            })
        }
    }

    pub fn version(&self) -> String {
        let mut v = SdlVersion::default();
        // SAFETY: SDL_GetVersion only fills the struct.
        unsafe { (self.get_version)(&mut v) };
        format!("{}.{}.{}", v.major, v.minor, v.patch)
    }

    pub fn error(&self) -> String {
        // SAFETY: SDL_GetError never returns NULL in practice; handled anyway.
        cstr_to_string(unsafe { (self.get_error)() })
    }

    pub fn set_hint(&self, name: &str, value: &str) {
        if let (Ok(n), Ok(v)) = (CString::new(name), CString::new(value)) {
            // SAFETY: both strings are valid and NUL-terminated.
            unsafe { (self.set_hint)(n.as_ptr(), v.as_ptr()) };
        }
    }

    pub fn init(&self, flags: u32) -> Result<(), String> {
        // SAFETY: plain call.
        let rc = unsafe { (self.init)(flags) };
        if rc == 0 {
            Ok(())
        } else {
            Err(format!("SDL_Init(0x{:x}) failed: {}", flags, self.error()))
        }
    }

    pub fn current_video_driver(&self) -> String {
        // SAFETY: plain call; NULL (no video) maps to "".
        let s = cstr_to_string(unsafe { (self.cur_driver)() });
        if s.is_empty() {
            "(none)".to_string()
        } else {
            s
        }
    }

    pub fn compiled_video_drivers(&self) -> Vec<String> {
        // SAFETY: plain calls.
        let n = unsafe { (self.num_drivers)() };
        (0..n.max(0)).map(|i| cstr_to_string(unsafe { (self.get_driver)(i) })).collect()
    }

    pub fn gl_set_attribute(&self, attr: c_int, value: c_int) -> Result<(), String> {
        // SAFETY: plain call.
        let rc = unsafe { (self.gl_set_attr)(attr, value) };
        if rc == 0 {
            Ok(())
        } else {
            Err(format!("SDL_GL_SetAttribute({}, {}) failed: {}", attr, value, self.error()))
        }
    }

    pub fn create_window(&self, title: &str, w: i32, h: i32, flags: u32) -> Result<Handle, String> {
        let t = CString::new(title).map_err(|_| "window title contains NUL".to_string())?;
        // SAFETY: title is a valid C string for the duration of the call.
        let win = unsafe {
            (self.create_window)(t.as_ptr(), SDL_WINDOWPOS_UNDEFINED, SDL_WINDOWPOS_UNDEFINED, w, h, flags)
        };
        if win.is_null() {
            Err(format!("SDL_CreateWindow({}x{}, flags 0x{:x}) failed: {}", w, h, flags, self.error()))
        } else {
            Ok(win)
        }
    }

    pub fn destroy_window(&self, win: Handle) {
        // SAFETY: `win` came from create_window and is destroyed once by the caller.
        unsafe { (self.destroy_window)(win) }
    }

    pub fn gl_create_context(&self, win: Handle) -> Result<Handle, String> {
        // SAFETY: `win` is a live OpenGL window.
        let ctx = unsafe { (self.gl_create_context)(win) };
        if ctx.is_null() {
            Err(format!("SDL_GL_CreateContext failed: {}", self.error()))
        } else {
            Ok(ctx)
        }
    }

    pub fn gl_delete_context(&self, ctx: Handle) {
        // SAFETY: `ctx` came from gl_create_context and is deleted once by the caller.
        unsafe { (self.gl_delete_context)(ctx) }
    }

    /// Address of a GL/EGL function via SDL (null if unknown).
    pub fn gl_proc(&self, name: &str) -> *const c_void {
        match CString::new(name) {
            // SAFETY: valid C string; a GL context is current when this is used.
            Ok(c) => unsafe { (self.gl_get_proc)(c.as_ptr()) as *const c_void },
            Err(_) => std::ptr::null(),
        }
    }

    pub fn gl_swap(&self, win: Handle) {
        // SAFETY: `win` is a live OpenGL window with a current context.
        unsafe { (self.gl_swap)(win) }
    }

    /// Returns 0 on success (SDL convention).
    pub fn gl_set_swap_interval(&self, interval: i32) -> i32 {
        // SAFETY: plain call.
        unsafe { (self.gl_swap_interval)(interval) }
    }

    pub fn poll_event(&self) -> Option<Event> {
        let mut raw = RawEvent([0u8; 64]);
        // SAFETY: SDL writes at most sizeof(SDL_Event) <= 56 bytes into the 64-byte buffer.
        let pending = unsafe { (self.poll_event)(&mut raw) };
        if pending == 0 {
            None
        } else {
            Some(parse_event(&raw.0))
        }
    }

    pub fn window_size(&self, win: Handle) -> (i32, i32) {
        let (mut w, mut h) = (0, 0);
        // SAFETY: out-pointers are valid.
        unsafe { (self.window_size)(win, &mut w, &mut h) };
        (w, h)
    }

    pub fn drawable_size(&self, win: Handle) -> (i32, i32) {
        let (mut w, mut h) = (0, 0);
        // SAFETY: out-pointers are valid.
        unsafe { (self.drawable_size)(win, &mut w, &mut h) };
        (w, h)
    }

    /// (width, height, refresh Hz) of display 0, if SDL can tell.
    pub fn display_mode(&self) -> Option<(i32, i32, i32)> {
        let mut m = SdlDisplayMode {
            format: 0,
            w: 0,
            h: 0,
            refresh_rate: 0,
            driverdata: std::ptr::null_mut(),
        };
        // SAFETY: `m` has the SDL_DisplayMode layout and is valid for writes.
        let rc = unsafe { (self.display_mode)(0, &mut m) };
        if rc == 0 {
            Some((m.w, m.h, m.refresh_rate))
        } else {
            None
        }
    }

    pub fn ticks(&self) -> u32 {
        // SAFETY: plain call.
        unsafe { (self.ticks)() }
    }

    pub fn delay(&self, ms: u32) {
        // SAFETY: plain call.
        unsafe { (self.delay)(ms) }
    }

    pub fn key_name(&self, keycode: i32) -> String {
        // SAFETY: plain call; the returned string is copied immediately.
        cstr_to_string(unsafe { (self.key_name)(keycode) })
    }

    pub fn quit(&self) {
        // SAFETY: plain call; no SDL object may be used afterwards.
        unsafe { (self.quit)() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buf() -> [u8; 56] {
        [0u8; 56]
    }
    fn put32(b: &mut [u8], off: usize, v: u32) {
        b[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }

    #[test]
    fn parses_quit() {
        let mut b = buf();
        put32(&mut b, 0, 0x100);
        assert_eq!(parse_event(&b), Event::Quit);
    }

    #[test]
    fn parses_keydown() {
        let mut b = buf();
        put32(&mut b, 0, 0x300);
        b[12] = 1; // state pressed
        b[13] = 1; // repeat
        put32(&mut b, 16, 82); // scancode UP
        put32(&mut b, 20, 0x4000_0052); // keycode UP
        b[24] = 0x40; // mod
        assert_eq!(
            parse_event(&b),
            Event::Key { down: true, repeat: true, scancode: 82, keycode: 0x4000_0052, modifiers: 0x40, lg_layout: false }
        );
    }

    #[test]
    fn parses_keyup() {
        let mut b = buf();
        put32(&mut b, 0, 0x301);
        put32(&mut b, 16, 40);
        put32(&mut b, 20, 13);
        match parse_event(&b) {
            Event::Key { down, repeat, scancode, keycode, .. } => {
                assert!(!down && !repeat);
                assert_eq!((scancode, keycode), (40, 13));
            }
            e => panic!("unexpected {:?}", e),
        }
    }

    /// Builds an event the way the TV's SDL lays it out (state at 16, scancode 20, sym 24, mod 28).
    fn lg_key(ty: u32, repeat: u8, scancode: u32, sym: u32, modifiers: u16) -> [u8; 56] {
        let mut b = buf();
        put32(&mut b, 0, ty);
        b[16] = if ty == 0x300 { 1 } else { 0 };
        b[17] = repeat;
        put32(&mut b, 20, scancode);
        put32(&mut b, 24, sym);
        b[28..30].copy_from_slice(&modifiers.to_le_bytes());
        b
    }

    #[test]
    fn parses_the_lg_tv_key_layout() {
        // D-pad Up / Down / Left / Right and OK exactly as in the TV log.
        for (sc, sym) in [(82u32, 0x4000_0052u32), (81, 0x4000_0051), (80, 0x4000_0050), (79, 0x4000_004F), (40, 13)] {
            for ty in [0x300u32, 0x301] {
                let b = lg_key(ty, 0, sc, sym, 0);
                assert_eq!(
                    parse_event(&b),
                    Event::Key { down: ty == 0x300, repeat: false, scancode: sc as i32, keycode: sym as i32, modifiers: 0, lg_layout: true }
                );
            }
        }
        // repeat flag
        match parse_event(&lg_key(0x300, 1, 82, 0x4000_0052, 0)) {
            Event::Key { repeat, lg_layout, .. } => assert!(repeat && lg_layout),
            e => panic!("unexpected {:?}", e),
        }
        // the pointer-activation key: scancode 484, no keycode
        match parse_event(&lg_key(0x300, 0, 0x1e4, 0, 0)) {
            Event::Key { scancode, keycode, .. } => assert_eq!((scancode, keycode), (0x1e4, 0)),
            e => panic!("unexpected {:?}", e),
        }
    }

    #[test]
    fn standard_layout_is_not_mistaken_for_the_lg_layout() {
        let mut b = buf();
        put32(&mut b, 0, 0x300);
        b[12] = 1;
        put32(&mut b, 16, 4); // scancode A
        put32(&mut b, 20, 'a' as u32);
        match parse_event(&b) {
            Event::Key { scancode, keycode, lg_layout, .. } => {
                assert_eq!((scancode, keycode, lg_layout), (4, 'a' as i32, false));
            }
            e => panic!("unexpected {:?}", e),
        }
    }

    #[test]
    fn parses_window_event() {
        let mut b = buf();
        put32(&mut b, 0, 0x200);
        b[12] = 6;
        put32(&mut b, 16, 1920);
        put32(&mut b, 20, 1080);
        assert_eq!(parse_event(&b), Event::Window { event: 6, data1: 1920, data2: 1080 });
        assert_eq!(window_event_name(6), "SIZE_CHANGED");
    }

    #[test]
    fn parses_mouse() {
        let mut b = buf();
        put32(&mut b, 0, 0x401);
        b[16] = 3;
        put32(&mut b, 20, 100);
        put32(&mut b, 24, 200);
        assert_eq!(parse_event(&b), Event::MouseButton { down: true, button: 3, x: 100, y: 200 });
        let mut m = buf();
        put32(&mut m, 0, 0x400);
        put32(&mut m, 20, (-5i32) as u32);
        put32(&mut m, 24, 7);
        assert_eq!(parse_event(&m), Event::MouseMotion { x: -5, y: 7 });
    }

    #[test]
    fn unknown_event_is_other() {
        let mut b = buf();
        put32(&mut b, 0, 0x1234);
        assert_eq!(parse_event(&b), Event::Other(0x1234));
    }

    #[test]
    fn display_mode_struct_is_pointer_sized_tail() {
        // 4 ints + a pointer: 20 bytes on 32-bit ARM, 24 on 64-bit hosts.
        let expect = 16 + std::mem::size_of::<*mut c_void>();
        let expect = (expect + std::mem::align_of::<*mut c_void>() - 1)
            / std::mem::align_of::<*mut c_void>()
            * std::mem::align_of::<*mut c_void>();
        assert_eq!(std::mem::size_of::<SdlDisplayMode>(), expect);
    }
}
