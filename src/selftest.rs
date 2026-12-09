//! `--selftest`: exercises the pure (non-GL) logic of the app on any machine, including
//! the ARM binary under qemu-user in CI. It does not touch SDL, EGL or a display.

use std::sync::Arc;
use std::time::Duration;

use crate::app::{App, SysInfo};
use crate::backend::fake::FakeBackend;
use crate::backend::{self, Backend};
use crate::gfx::font::font;
use crate::gfx::renderer::{fit, text_width};
use crate::input::{map_key, Key};
use crate::platform::sdl::{parse_event, Event};
use crate::text::shape::{shape_uncached, Dir};

/// Runs all checks; returns the number of failures.
pub fn run() -> usize {
    let mut failures = 0;
    let mut check = |name: &str, ok: bool| {
        println!("{} {}", if ok { "pass" } else { "FAIL" }, name);
        if !ok {
            failures += 1;
        }
    };

    check("key map: SDL arrow scancodes", map_key(82, 0x4000_0052) == Key::Up && map_key(81, 0x4000_0051) == Key::Down);
    check("key map: LG remote D-pad + OK (scancodes 82/81/80/79/40)", map_key(82, 0) == Key::Up && map_key(81, 0) == Key::Down && map_key(80, 0) == Key::Left && map_key(79, 0) == Key::Right && map_key(40, 13) == Key::Ok);
    check("key map: Escape / webOS Back 461 / Backspace", map_key(41, 27) == Key::Back && map_key(0, 461) == Key::Back && map_key(42, 8) == Key::Backspace);

    // The TV's keyboard event layout (state at 16, scancode at 20, keycode at 24).
    let mut raw = [0u8; 56];
    raw[0..4].copy_from_slice(&0x300u32.to_le_bytes());
    raw[16] = 1;
    raw[20..24].copy_from_slice(&82i32.to_le_bytes());
    raw[24..28].copy_from_slice(&0x4000_0052i32.to_le_bytes());
    check(
        "SDL_Event keyboard layout (LG TV)",
        parse_event(&raw) == Event::Key { down: true, repeat: false, scancode: 82, keycode: 0x4000_0052, modifiers: 0, lg_layout: true },
    );
    let mut std_raw = [0u8; 56];
    std_raw[0..4].copy_from_slice(&0x300u32.to_le_bytes());
    std_raw[16..20].copy_from_slice(&82i32.to_le_bytes());
    std_raw[20..24].copy_from_slice(&0x4000_0052i32.to_le_bytes());
    check(
        "SDL_Event keyboard layout (standard)",
        parse_event(&std_raw) == Event::Key { down: true, repeat: false, scancode: 82, keycode: 0x4000_0052, modifiers: 0, lg_layout: false },
    );

    check("font data loads", font().glyph_count() > 900);
    check("text width is positive and monotonic", text_width("ab", 24.0, false) > text_width("a", 24.0, false));
    check("fit() shortens", fit("a very long diagnostic value that cannot fit", 24.0, false, 200.0).ends_with('\u{2026}'));
    let ar = shape_uncached("\u{0628}\u{0628}\u{0628}", false, Dir::Auto);
    check("Arabic text is shaped right-to-left (3 glyphs)", ar.rtl && ar.glyphs.len() == 3);
    let mixed = shape_uncached("ab \u{0628}\u{0627} cd", false, Dir::Auto);
    check("mixed bidi text shapes", !mixed.rtl && mixed.glyphs.len() == 6);

    let fake: Arc<dyn Backend> = Arc::new(FakeBackend::instant());
    let rx = backend::spawn_list(fake, 1, "/".to_string());
    let listed = match rx.recv_timeout(Duration::from_secs(5)) {
        Ok(r) => r.result.map(|v| v.len()).unwrap_or(0),
        Err(_) => 0,
    };
    check("fake backend lists the root on a worker thread", listed > 5);
    check("size / date formatting", backend::format_size(1536) == "1.5 KB" && backend::format_date(1_700_000_000) == "2023-11-14 22:13");

    let mut app = App::new(SysInfo::default());
    check("app starts on the home screen", app.screen_name() == "home");
    app.on_key(Key::Right, true, false, 1.0);
    app.on_key(Key::Ok, true, false, 1.1);
    check("OK on the second tile opens the browser", app.screen_name() == "browser");
    app.on_system_back(2.0); // cancels a listing that is still loading, or goes up
    app.on_system_back(3.0); // leaves the top level of the browser
    check("system Back returns to the home screen", app.screen_name() == "home");
    app.on_key(Key::Back, true, false, 10.0);
    check("first Back at home only arms exit", !app.should_quit());
    app.on_key(Key::Back, true, false, 11.0);
    check("second Back quits", app.should_quit());

    println!("pointer width {} bits, endianness {}", usize::BITS, if cfg!(target_endian = "little") { "little" } else { "big" });
    failures
}
