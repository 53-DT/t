//! Remote-control / keyboard key model and the mapping from raw SDL key data to it.
//!
//! EVIDENCE (LG 43UM7600PTA, webOS 4.10, `netfiles-stage2.log`): the TV's SDL 2.0.5 sends
//! standard SDL scancodes and keycodes, but its keyboard event has four extra bytes (see
//! `platform::sdl::parse_key`). Stages 2.0-2.2 read the fields at the wrong offsets, which made
//! the scancode look like it was in the `sym` field. With the layout fixed the values are:
//!
//! | physical key | SDL scancode | SDL keycode  | seen on the TV |
//! |--------------|--------------|--------------|----------------|
//! | Up           | 82           | 0x40000052   | yes            |
//! | Down         | 81           | 0x40000051   | yes            |
//! | Left         | 80           | 0x40000050   | yes            |
//! | Right        | 79           | 0x4000004f   | yes            |
//! | OK / centre  | 40 (RETURN)  | 13           | yes (`mod=0xd` in the old log)|
//! | pointer wake | 484          | 0            | yes (appears with the first Magic Remote motion) |
//!
//! The Back button never reaches the app as a key: webOS minimises the window instead
//! (`App::on_system_back` turns that into "go back one level"). Colour keys, numbers, media
//! keys and Exit were NOT pressed in the supplied log, so their codes are unknown; they arrive
//! as `Key::Other` and are logged with their raw codes.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Ok,
    Back,
    /// Keyboard backspace (acts as Back where no text is being edited).
    Backspace,
    /// A printable character from a USB keyboard or the remote's number keys (unverified).
    Char(char),
    Other,
}

impl Key {
    pub fn name(self) -> String {
        match self {
            Key::Up => "Up".to_string(),
            Key::Down => "Down".to_string(),
            Key::Left => "Left".to_string(),
            Key::Right => "Right".to_string(),
            Key::Ok => "OK".to_string(),
            Key::Back => "Back".to_string(),
            Key::Backspace => "Backspace".to_string(),
            Key::Char(c) => format!("Char({})", c),
            Key::Other => "(unmapped)".to_string(),
        }
    }

    /// Index 0..6 into per-key indicator arrays; `None` for the others.
    pub fn index(self) -> Option<usize> {
        match self {
            Key::Up => Some(0),
            Key::Down => Some(1),
            Key::Left => Some(2),
            Key::Right => Some(3),
            Key::Ok => Some(4),
            Key::Back => Some(5),
            _ => None,
        }
    }

    pub fn is_direction(self) -> bool {
        matches!(self, Key::Up | Key::Down | Key::Left | Key::Right)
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
const SC_SPACE: i32 = 44;
const SC_RIGHT: i32 = 79;
const SC_LEFT: i32 = 80;
const SC_DOWN: i32 = 81;
const SC_UP: i32 = 82;
const SC_KP_ENTER: i32 = 88;
const SC_SELECT: i32 = 119;
const SC_AC_BACK: i32 = 270;

/// LG's pointer-activation pseudo key: scancode 484, keycode 0, seen together with
/// `WINDOW ENTER` before the first Magic Remote wheel/motion event. Not a button.
pub const LG_SC_POINTER_ON: i32 = 484;

/// webOS reports the remote's Back button as key code 461 in its web runtime. In case SDL ever
/// passes it through (it did not on the 43UM7600PTA) accept it in both places.
const WEBOS_BACK: i32 = 461;

/// Printable character for a US-layout scancode (letters, digits and a few punctuation keys).
pub fn scancode_char(sc: i32) -> Option<char> {
    match sc {
        4..=29 => Some((b'a' + (sc - 4) as u8) as char),
        30..=38 => Some((b'1' + (sc - 30) as u8) as char),
        39 => Some('0'),
        45 => Some('-'),
        51 => Some(';'),
        52 => Some('\''),
        54 => Some(','),
        55 => Some('.'),
        56 => Some('/'),
        _ => None,
    }
}

pub fn map_key(scancode: i32, keycode: i32) -> Key {
    match scancode {
        SC_UP => return Key::Up,
        SC_DOWN => return Key::Down,
        SC_LEFT => return Key::Left,
        SC_RIGHT => return Key::Right,
        SC_RETURN | SC_KP_ENTER | SC_SELECT | SC_SPACE => return Key::Ok,
        SC_ESCAPE | SC_AC_BACK | WEBOS_BACK => return Key::Back,
        SC_BACKSPACE => return Key::Backspace,
        LG_SC_POINTER_ON => return Key::Other,
        _ => {}
    }
    match keycode {
        SDLK_UP => return Key::Up,
        SDLK_DOWN => return Key::Down,
        SDLK_LEFT => return Key::Left,
        SDLK_RIGHT => return Key::Right,
        SDLK_RETURN | SDLK_KP_ENTER | SDLK_SELECT | SDLK_SPACE => return Key::Ok,
        SDLK_ESCAPE | SDLK_AC_BACK | WEBOS_BACK => return Key::Back,
        SDLK_BACKSPACE => return Key::Backspace,
        k if k == (SCANCODE_MASK | WEBOS_BACK) => return Key::Back,
        _ => {}
    }
    match scancode_char(scancode) {
        Some(c) => Key::Char(c),
        None => Key::Other,
    }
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
    fn lg_remote_dpad_with_the_corrected_event_layout() {
        // scancode / keycode pairs as the TV sends them once the event is parsed correctly
        assert_eq!(map_key(82, 0x4000_0052), Key::Up);
        assert_eq!(map_key(81, 0x4000_0051), Key::Down);
        assert_eq!(map_key(80, 0x4000_0050), Key::Left);
        assert_eq!(map_key(79, 0x4000_004F), Key::Right);
    }

    #[test]
    fn lg_ok_and_pointer_wake() {
        assert_eq!(map_key(40, 13), Key::Ok);
        assert_eq!(map_key(LG_SC_POINTER_ON, 0), Key::Other);
    }

    #[test]
    fn arrows_by_keycode_only_and_scancode_only() {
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
    }

    #[test]
    fn backspace_is_its_own_key() {
        assert_eq!(map_key(SC_BACKSPACE, 8), Key::Backspace);
        assert_eq!(map_key(0, SDLK_BACKSPACE), Key::Backspace);
    }

    #[test]
    fn printable_scancodes() {
        assert_eq!(map_key(4, 'a' as i32), Key::Char('a'));
        assert_eq!(map_key(29, 'z' as i32), Key::Char('z'));
        assert_eq!(map_key(30, '1' as i32), Key::Char('1'));
        assert_eq!(map_key(39, '0' as i32), Key::Char('0'));
        assert_eq!(map_key(55, '.' as i32), Key::Char('.'));
        assert_eq!(scancode_char(3), None);
    }

    #[test]
    fn unknown_keys_are_other() {
        assert_eq!(map_key(0, 0), Key::Other);
        assert_eq!(map_key(1, 0), Key::Other);
        assert_eq!(map_key(200, 0), Key::Other);
    }

    #[test]
    fn indices_are_unique() {
        let keys = [Key::Up, Key::Down, Key::Left, Key::Right, Key::Ok, Key::Back];
        for (i, k) in keys.iter().enumerate() {
            assert_eq!(k.index(), Some(i));
        }
        assert_eq!(Key::Other.index(), None);
        assert_eq!(Key::Char('a').index(), None);
        assert!(Key::Up.is_direction() && !Key::Ok.is_direction());
    }

    #[test]
    fn mouse_buttons() {
        assert_eq!(map_mouse_button(1), Key::Ok);
        assert_eq!(map_mouse_button(3), Key::Back);
        assert_eq!(map_mouse_button(2), Key::Other);
    }
}
