//! `--selftest`: exercises the pure (non-GL) logic of the app on any machine, including
//! the ARM binary under qemu-user in CI. It does not touch SDL, EGL or a display.

use crate::app::{App, SysInfo, TILES};
use crate::gfx::renderer::{fit, text_width};
use crate::input::{map_key, Key};
use crate::platform::sdl::{parse_event, Event};

/// Runs all checks; returns the number of failures.
pub fn run() -> usize {
    let mut failures = 0;
    let mut check = |name: &str, ok: bool| {
        println!("{} {}", if ok { "pass" } else { "FAIL" }, name);
        if !ok {
            failures += 1;
        }
    };

    check("key map: SDL arrow keycodes", map_key(0, 0x4000_0052) == Key::Up && map_key(0, 0x4000_0051) == Key::Down);
    check("key map: Enter / Escape / webOS Back 461", map_key(0, 13) == Key::Ok && map_key(0, 27) == Key::Back && map_key(0, 461) == Key::Back);

    check(
        "key map: LG remote D-pad symbols (R=Up Q=Down P=Left O=Right) and OK (0x28)",
        map_key(1, 0x52) == Key::Up && map_key(1, 0x51) == Key::Down && map_key(1, 0x50) == Key::Left && map_key(1, 0x4f) == Key::Right && map_key(1, 0x28) == Key::Ok,
    );

    let mut raw = [0u8; 56];
    raw[0..4].copy_from_slice(&0x300u32.to_le_bytes());
    raw[16..20].copy_from_slice(&82i32.to_le_bytes());
    raw[20..24].copy_from_slice(&0x4000_0052i32.to_le_bytes());
    check(
        "SDL_Event keyboard layout",
        parse_event(&raw) == Event::Key { down: true, repeat: false, scancode: 82, keycode: 0x4000_0052, modifiers: 0 },
    );

    check("text width is positive and monotonic", text_width("ab", 24.0, false) > text_width("a", 24.0, false));
    check("fit() shortens", fit("a very long diagnostic value that cannot fit", 24.0, false, 200.0).ends_with("..."));

    let mut app = App::new(SysInfo::default());
    app.on_key(Key::Right, true, false, 1.0);
    check("focus moves right", app.focus() == 1);
    app.on_key(Key::Back, true, false, 2.0);
    check("first Back only arms exit", !app.should_quit());
    app.on_key(Key::Back, true, false, 3.0);
    check("second Back quits", app.should_quit());
    check("tile list is not empty", !TILES.is_empty());

    println!("pointer width {} bits, endianness {}", usize::BITS, if cfg!(target_endian = "little") { "little" } else { "big" });
    failures
}
