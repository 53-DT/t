//! Remote-control key model and the mapping from raw SDL key data to it.
//!
//! The mapping is deliberately generous (SDL keycode *and* scancode, desktop keys and
//! the webOS-style codes) because what SDL 2.0.5 actually reports for the LG remote is
//! not yet confirmed on the TV. Stage 2 logs every raw event on screen and in the log
//! file so the table below can be corrected from evidence (HANDOFF/NEXT_STEPS.md).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Ok,
    Back,
    Other,
}

impl Key {
    pub fn name(self) -> &'static str {
        match self {
            Key::Up => "Up",
            Key::Down => "Down",
            Key::Left => "Left",
            Key::Right => "Right",
            Key::Ok => "OK",
            Key::Back => "Back",
            Key::Other => "(unmapped)",
        }
    }

    /// Index 0..6 into per-key indicator arrays; `None` for `Other`.
    pub fn index(self) -> Option<usize> {
        match self {
            Key::Up => Some(0),
            Key::Down => Some(1),
            Key::Left => Some(2),
            Key::Right => Some(3),
            Key::Ok => Some(4),
            Key::Back => Some(5),
            Key::Other => None,
        }
    }
}

/// `SDL_SCANCODE_TO_KEYCODE` flag.
const SCANCODE_MASK: i32 = 1 << 30;

// SDL_Keycode values (SDL 2.0.x, stable ABI).
const SDLK_RETURN: i32 = 13;
const SDLK_ESCAPE: i32 = 27;
const SDLK_BACKSPACE: i32 = 8;
const SDLK_SPACE: i32 = 32;
const SDLK_RIGHT: i32 = SCANCODE_MASK | 79;
const SDLK_LEFT: i32 = SCANCODE_MASK | 80;
const SDLK_DOWN: i32 = SCANCODE_MASK | 81;
const SDLK_UP: i32 = SCANCODE_MASK | 82;
const SDLK_KP_ENTER: i32 = SCANCODE_MASK | 88;
const SDLK_SELECT: i32 = SCANCODE_MASK | 119;
const SDLK_AC_BACK: i32 = SCANCODE_MASK | 270;

// SDL_Scancode values.
const SC_RETURN: i32 = 40;
const SC_ESCAPE: i32 = 41;
const SC_BACKSPACE: i32 = 42;
const SC_RIGHT: i32 = 79;
const SC_LEFT: i32 = 80;
const SC_DOWN: i32 = 81;
const SC_UP: i32 = 82;
const SC_KP_ENTER: i32 = 88;
const SC_SELECT: i32 = 119;
const SC_AC_BACK: i32 = 270;

// ---- LG webOS 4.10 (43UM7600PTA) remote, EVIDENCE from /media/developer/netfiles-stage2.log ----
// LG's SDL 2.0.5 reports remote keys with the SDL *scancode number* in the keycode (`sym`)
// field, not the SDL keycode, and its `scancode` field only carries 1 (down) / 0 (up).
//   sym 0x4f (79, shown as 'O') = SDL_SCANCODE_RIGHT
//   sym 0x50 (80, shown as 'P') = SDL_SCANCODE_LEFT
//   sym 0x51 (81, shown as 'Q') = SDL_SCANCODE_DOWN
//   sym 0x52 (82, shown as 'R') = SDL_SCANCODE_UP
//   sym 0x28 (40, shown as '(') = SDL_SCANCODE_RETURN
// The four arrows are CONFIRMED on the TV: an earlier build that mapped Q->Up, R->Down,
// O->Left, P->Right moved every direction backwards, which is exactly what this table
// predicts. 0x28 = OK is INFERRED from the same numbering (it was the only other key seen
// besides the D-pad and the pointer-activation key) and is not yet confirmed by an
// on-screen OK indicator.
const LG_SYM_RIGHT: i32 = 0x4f;
const LG_SYM_LEFT: i32 = 0x50;
const LG_SYM_DOWN: i32 = 0x51;
const LG_SYM_UP: i32 = 0x52;
const LG_SYM_OK: i32 = 0x28;

/// LG's pointer-activation pseudo key (seen right before the first mouse-wheel event when
/// the Magic Remote is used). It is NOT a button; kept unmapped on purpose.
pub const LG_SYM_POINTER_ON: i32 = 0x1e4;

/// webOS reports the remote's Back button as key code 461 in its web runtime. SDL may
/// pass it through as a raw scancode or keycode, so accept it in both places.
const WEBOS_BACK: i32 = 461;

pub fn map_key(scancode: i32, keycode: i32) -> Key {
    // LG webOS 4.10 remote (see the evidence block above). Exact values only.
    match keycode {
        LG_SYM_UP => return Key::Up,
        LG_SYM_DOWN => return Key::Down,
        LG_SYM_LEFT => return Key::Left,
        LG_SYM_RIGHT => return Key::Right,
        LG_SYM_OK => return Key::Ok,
        LG_SYM_POINTER_ON => return Key::Other,
        _ => {}
    }
    if keycode == SDLK_UP || scancode == SC_UP {
        return Key::Up;
    }
    if keycode == SDLK_DOWN || scancode == SC_DOWN {
        return Key::Down;
    }
    if keycode == SDLK_LEFT || scancode == SC_LEFT {
        return Key::Left;
    }
    if keycode == SDLK_RIGHT || scancode == SC_RIGHT {
        return Key::Right;
    }
    if keycode == SDLK_RETURN
        || keycode == SDLK_KP_ENTER
        || keycode == SDLK_SELECT
        || keycode == SDLK_SPACE
        || scancode == SC_RETURN
        || scancode == SC_KP_ENTER
        || scancode == SC_SELECT
    {
        return Key::Ok;
    }
    if keycode == SDLK_ESCAPE
        || keycode == SDLK_BACKSPACE
        || keycode == SDLK_AC_BACK
        || keycode == WEBOS_BACK
        || keycode == (SCANCODE_MASK | WEBOS_BACK)
        || scancode == SC_ESCAPE
        || scancode == SC_BACKSPACE
        || scancode == SC_AC_BACK
        || scancode == WEBOS_BACK
    {
        return Key::Back;
    }
    Key::Other
}

/// Mouse / Magic Remote pointer buttons: left = OK, right = Back.
pub fn map_mouse_button(button: u8) -> Key {
    match button {
        1 => Key::Ok,
        3 => Key::Back,
        _ => Key::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_by_keycode_and_scancode() {
        assert_eq!(map_key(0, SDLK_UP), Key::Up);
        assert_eq!(map_key(0, SDLK_DOWN), Key::Down);
        assert_eq!(map_key(0, SDLK_LEFT), Key::Left);
        assert_eq!(map_key(0, SDLK_RIGHT), Key::Right);
        assert_eq!(map_key(SC_UP, 0), Key::Up);
        assert_eq!(map_key(SC_DOWN, 0), Key::Down);
        assert_eq!(map_key(SC_LEFT, 0), Key::Left);
        assert_eq!(map_key(SC_RIGHT, 0), Key::Right);
    }

    #[test]
    fn ok_and_back_variants() {
        assert_eq!(map_key(SC_RETURN, 13), Key::Ok);
        assert_eq!(map_key(SC_KP_ENTER, SDLK_KP_ENTER), Key::Ok);
        assert_eq!(map_key(SC_ESCAPE, 27), Key::Back);
        assert_eq!(map_key(0, 461), Key::Back);
        assert_eq!(map_key(461, 0), Key::Back);
        assert_eq!(map_key(SC_AC_BACK, SDLK_AC_BACK), Key::Back);
        assert_eq!(map_key(SC_BACKSPACE, 8), Key::Back);
    }

    #[test]
    fn lg_webos_410_remote_dpad_symbols() {
        // Values taken from the TV log: down events carry scancode 1, up events scancode 0.
        for sc in [1, 0] {
            assert_eq!(map_key(sc, 0x52), Key::Up, "R / 0x52 is SDL_SCANCODE_UP");
            assert_eq!(map_key(sc, 0x51), Key::Down, "Q / 0x51 is SDL_SCANCODE_DOWN");
            assert_eq!(map_key(sc, 0x50), Key::Left, "P / 0x50 is SDL_SCANCODE_LEFT");
            assert_eq!(map_key(sc, 0x4f), Key::Right, "O / 0x4f is SDL_SCANCODE_RIGHT");
        }
    }

    #[test]
    fn lg_ok_and_pointer_keys() {
        assert_eq!(map_key(1, 0x28), Key::Ok);
        assert_eq!(map_key(1, LG_SYM_POINTER_ON), Key::Other);
        assert_eq!(map_key(6225920, LG_SYM_POINTER_ON), Key::Other);
    }

    #[test]
    fn unknown_keys_are_other() {
        assert_eq!(map_key(4, 'a' as i32), Key::Other);
        assert_eq!(map_key(0, 0), Key::Other);
    }

    #[test]
    fn indices_are_unique() {
        let keys = [Key::Up, Key::Down, Key::Left, Key::Right, Key::Ok, Key::Back];
        for (i, k) in keys.iter().enumerate() {
            assert_eq!(k.index(), Some(i));
        }
        assert_eq!(Key::Other.index(), None);
    }

    #[test]
    fn mouse_buttons() {
        assert_eq!(map_mouse_button(1), Key::Ok);
        assert_eq!(map_mouse_button(3), Key::Back);
        assert_eq!(map_mouse_button(2), Key::Other);
    }
}
