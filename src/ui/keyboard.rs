//! On-screen keyboard (remote-friendly): Latin, Persian/Arabic and Russian letter layouts, a
//! symbols layer, shift, space, backspace, clear, done. It also accepts characters typed on a
//! USB keyboard. State and key handling are pure (unit-tested); `draw` only issues renderer calls.
//!
//! The caret is always at the logical end of the text (no cursor movement inside the text yet).

use crate::gfx::renderer::Renderer;
use crate::input::Key;
use crate::text::{self, Align};
use crate::ui::theme::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    Char(char),
    Space,
    Backspace,
    Shift,
    Symbols,
    Lang,
    Clear,
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KbEvent {
    None,
    Changed,
    Done(String),
    Cancel,
}

pub struct Layout {
    pub name: &'static str,
    pub numbers: &'static str,
    pub rows: [&'static str; 3],
    /// True if letters have an upper-case form (shift applies).
    pub cased: bool,
    /// Extra symbol keys for this layout (shown on the symbols layer).
    pub extra: &'static str,
}

pub static LAYOUTS: [Layout; 3] = [
    Layout { name: "EN", numbers: "1234567890", rows: ["qwertyuiop", "asdfghjkl", "zxcvbnm.-"], cased: true, extra: "" },
    Layout {
        name: "FA",
        numbers: "\u{06F1}\u{06F2}\u{06F3}\u{06F4}\u{06F5}\u{06F6}\u{06F7}\u{06F8}\u{06F9}\u{06F0}",
        rows: [
            "\u{0636}\u{0635}\u{062B}\u{0642}\u{0641}\u{063A}\u{0639}\u{0647}\u{062E}\u{062D}\u{062C}\u{0686}",
            "\u{0634}\u{0633}\u{06CC}\u{0628}\u{0644}\u{0627}\u{062A}\u{0646}\u{0645}\u{06A9}\u{06AF}",
            "\u{0638}\u{0637}\u{0632}\u{0631}\u{0630}\u{062F}\u{067E}\u{0648}\u{0698}\u{0626}",
        ],
        cased: false,
        extra: "\u{060C}\u{061B}\u{061F}\u{0640}\u{00AB}\u{00BB}",
    },
    Layout {
        name: "RU",
        numbers: "1234567890",
        rows: [
            "\u{0439}\u{0446}\u{0443}\u{043A}\u{0435}\u{043D}\u{0433}\u{0448}\u{0449}\u{0437}\u{0445}\u{044A}",
            "\u{0444}\u{044B}\u{0432}\u{0430}\u{043F}\u{0440}\u{043E}\u{043B}\u{0434}\u{0436}\u{044D}",
            "\u{044F}\u{0447}\u{0441}\u{043C}\u{0438}\u{0442}\u{044C}\u{0431}\u{044E}\u{0451}",
        ],
        cased: true,
        extra: "",
    },
];

static SYMBOL_ROWS: [&str; 3] = ["1234567890", "-_.,:;/\\@#", "()[]&+=%~*"];
const MAX_LEN: usize = 255;

pub struct Keyboard {
    pub title: String,
    pub text: String,
    pub layout: usize,
    pub shift: bool,
    pub symbols: bool,
    pub row: usize,
    pub col: usize,
}

fn chars_row(s: &str) -> Vec<Cap> {
    s.chars().map(Cap::Char).collect()
}

fn upper(c: char) -> char {
    c.to_uppercase().next().unwrap_or(c)
}

impl Keyboard {
    pub fn new(title: &str, initial: &str) -> Keyboard {
        Keyboard { title: title.to_string(), text: initial.to_string(), layout: 0, shift: false, symbols: false, row: 1, col: 0 }
    }

    /// The key rows currently shown (letters or symbols layer, with shift applied).
    pub fn rows(&self) -> Vec<Vec<Cap>> {
        let lay = &LAYOUTS[self.layout];
        let mut rows: Vec<Vec<Cap>> = Vec::new();
        if self.symbols {
            for r in SYMBOL_ROWS.iter() {
                rows.push(chars_row(r));
            }
            if !lay.extra.is_empty() {
                rows.push(chars_row(lay.extra));
            }
        } else {
            rows.push(chars_row(lay.numbers));
            for r in lay.rows.iter() {
                let row: Vec<Cap> = r.chars().map(|c| Cap::Char(if self.shift && lay.cased { upper(c) } else { c })).collect();
                rows.push(row);
            }
        }
        rows.push(vec![Cap::Shift, Cap::Symbols, Cap::Lang, Cap::Space, Cap::Backspace, Cap::Clear, Cap::Done]);
        rows
    }

    fn clamp_cursor(&mut self) {
        let rows = self.rows();
        if self.row >= rows.len() {
            self.row = rows.len() - 1;
        }
        let len = rows[self.row].len();
        if self.col >= len {
            self.col = len - 1;
        }
    }

    pub fn focused_cap(&self) -> Cap {
        let rows = self.rows();
        let r = self.row.min(rows.len() - 1);
        let c = self.col.min(rows[r].len() - 1);
        rows[r][c]
    }

    fn push(&mut self, c: char) -> KbEvent {
        if self.text.chars().count() >= MAX_LEN {
            return KbEvent::None;
        }
        self.text.push(c);
        // after typing one capital letter the shift key falls back, like a phone keyboard
        if self.shift {
            self.shift = false;
        }
        KbEvent::Changed
    }

    fn pop(&mut self) -> KbEvent {
        if self.text.pop().is_some() {
            KbEvent::Changed
        } else {
            KbEvent::None
        }
    }

    fn press(&mut self, cap: Cap) -> KbEvent {
        match cap {
            Cap::Char(c) => self.push(c),
            Cap::Space => self.push(' '),
            Cap::Backspace => self.pop(),
            Cap::Clear => {
                if self.text.is_empty() {
                    KbEvent::None
                } else {
                    self.text.clear();
                    KbEvent::Changed
                }
            }
            Cap::Shift => {
                self.shift = !self.shift;
                KbEvent::Changed
            }
            Cap::Symbols => {
                let was_bottom = self.row + 1 == self.rows().len();
                self.symbols = !self.symbols;
                if was_bottom {
                    self.row = self.rows().len() - 1;
                }
                self.clamp_cursor();
                KbEvent::Changed
            }
            Cap::Lang => {
                let was_bottom = self.row + 1 == self.rows().len();
                self.layout = (self.layout + 1) % LAYOUTS.len();
                self.shift = false;
                if was_bottom {
                    self.row = self.rows().len() - 1;
                }
                self.clamp_cursor();
                KbEvent::Changed
            }
            Cap::Done => KbEvent::Done(self.text.clone()),
        }
    }

    pub fn on_key(&mut self, key: Key) -> KbEvent {
        match key {
            Key::Back => KbEvent::Cancel,
            Key::Backspace => self.pop(),
            Key::Char(c) => {
                let c = if self.shift && LAYOUTS[self.layout].cased { upper(c) } else { c };
                self.push(c)
            }
            Key::Left | Key::Right => {
                let rows = self.rows();
                let len = rows[self.row.min(rows.len() - 1)].len();
                if key == Key::Left {
                    self.col = self.col.saturating_sub(1);
                } else if self.col + 1 < len {
                    self.col += 1;
                }
                KbEvent::None
            }
            Key::Up | Key::Down => {
                let rows = self.rows();
                let old_len = rows[self.row.min(rows.len() - 1)].len();
                let new_row = if key == Key::Up { self.row.saturating_sub(1) } else { (self.row + 1).min(rows.len() - 1) };
                if new_row != self.row {
                    let new_len = rows[new_row].len();
                    self.col = ((self.col * 2 + 1) * new_len / (old_len * 2)).min(new_len - 1);
                    self.row = new_row;
                }
                KbEvent::None
            }
            Key::Ok => {
                let cap = self.focused_cap();
                self.press(cap)
            }
            Key::Other => KbEvent::None,
        }
    }

    fn cap_weight(cap: Cap) -> f32 {
        match cap {
            Cap::Char(_) => 1.0,
            Cap::Shift | Cap::Symbols | Cap::Backspace | Cap::Clear => 1.5,
            Cap::Lang => 1.2,
            Cap::Space => 4.0,
            Cap::Done => 2.0,
        }
    }

    fn cap_label(&self, cap: Cap) -> String {
        match cap {
            Cap::Char(c) => c.to_string(),
            Cap::Space => "Space".to_string(),
            Cap::Backspace => "\u{232B}".to_string(),
            Cap::Shift => "\u{21E7}".to_string(),
            Cap::Symbols => if self.symbols { "ABC".to_string() } else { "123".to_string() },
            Cap::Lang => LAYOUTS[self.layout].name.to_string(),
            Cap::Clear => "Clear".to_string(),
            Cap::Done => "\u{2713} Done".to_string(),
        }
    }

    pub fn draw(&self, r: &mut Renderer, now: f64) {
        let t = theme();
        r.rect(0.0, 0.0, 1920.0, 1080.0, 0.0, t.scrim);
        let (px, py, pw) = (230.0f32, 150.0f32, 1460.0f32);
        let rows = self.rows();
        let ph = 250.0 + rows.len() as f32 * 96.0;
        r.rect(px, py, pw, ph, 28.0, t.panel);
        r.text_aligned(px + 40.0, py + 26.0, pw - 80.0, 30.0, true, t.accent, &self.title, Align::Left);
        // text field
        let (fx, fy, fw, fh) = (px + 40.0, py + 80.0, pw - 80.0, 84.0);
        r.rect(fx - 3.0, fy - 3.0, fw + 6.0, fh + 6.0, 20.0, t.accent);
        r.rect(fx, fy, fw, fh, 18.0, rgb_field());
        let shown = text::truncate(&self.text, 40.0, false, fw - 60.0);
        let rtl = text::is_rtl(&shown);
        let tw = r.text_aligned(fx + 24.0, fy + 18.0, fw - 48.0, 40.0, false, t.text, &shown, Align::Start);
        if ((now * 2.0) as i64) % 2 == 0 {
            let cx = if rtl { fx + fw - 24.0 - tw - 4.0 } else { fx + 24.0 + tw + 4.0 };
            r.rect(cx, fy + 16.0, 3.0, 52.0, 0.0, t.accent);
        }
        // keys
        let (kx0, kw_total, gap, kh) = (px + 70.0, pw - 140.0, 10.0f32, 84.0f32);
        let mut y = fy + fh + 30.0;
        for (ri, row) in rows.iter().enumerate() {
            let sum_w: f32 = row.iter().map(|c| Keyboard::cap_weight(*c)).sum();
            let gaps = gap * (row.len() as f32 - 1.0);
            let unit = ((kw_total - gaps) / sum_w).min(112.0);
            let row_w = unit * sum_w + gaps;
            let mut x = kx0 + (kw_total - row_w) / 2.0;
            for (ci, cap) in row.iter().enumerate() {
                let w = unit * Keyboard::cap_weight(*cap);
                let focused = ri == self.row && ci == self.col;
                let active = (*cap == Cap::Shift && self.shift) || (*cap == Cap::Symbols && self.symbols);
                if focused {
                    r.rect(x - 4.0, y - 4.0, w + 8.0, kh + 8.0, 18.0, t.accent);
                }
                let fill = if focused { t.panel_focus } else if active { t.accent } else { t.panel_hi };
                r.rect(x, y, w, kh, 14.0, fill);
                let label = self.cap_label(*cap);
                let color = if active && !focused { t.on_accent } else { t.text };
                let size = if matches!(cap, Cap::Char(_)) { 38.0 } else { 28.0 };
                r.text_aligned(x, y + (kh - size) / 2.0 - 2.0, w, size, true, color, &label, Align::Center);
                x += w + gap;
            }
            y += kh + 12.0;
        }
        r.text_aligned(px + 40.0, py + ph - 52.0, pw - 80.0, 22.0, false, t.dim, "D-pad: move    OK: press key    Back: cancel", Align::Left);
    }
}

fn rgb_field() -> crate::gfx::renderer::Color {
    crate::gfx::renderer::rgb(0x0e1116, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn type_keys(k: &mut Keyboard, s: &str) {
        for c in s.chars() {
            k.on_key(Key::Char(c));
        }
    }

    #[test]
    fn rows_have_the_expected_shape() {
        let k = Keyboard::new("t", "");
        let rows = k.rows();
        assert_eq!(rows.len(), 5); // numbers, 3 letter rows, bottom row
        assert_eq!(rows[0].len(), 10);
        assert_eq!(rows[1][0], Cap::Char('q'));
        assert_eq!(rows[4].len(), 7);
        assert_eq!(rows[4][6], Cap::Done);
    }

    #[test]
    fn typing_and_backspace_through_ok() {
        let mut k = Keyboard::new("t", "");
        // focus starts on row 1 col 0 = 'q'
        assert_eq!(k.on_key(Key::Ok), KbEvent::Changed);
        assert_eq!(k.text, "q");
        k.on_key(Key::Right);
        k.on_key(Key::Ok);
        assert_eq!(k.text, "qw");
        assert_eq!(k.on_key(Key::Backspace), KbEvent::Changed);
        assert_eq!(k.text, "q");
        assert_eq!(k.on_key(Key::Backspace), KbEvent::Changed);
        assert_eq!(k.on_key(Key::Backspace), KbEvent::None);
    }

    #[test]
    fn physical_keyboard_characters() {
        let mut k = Keyboard::new("t", "ab");
        type_keys(&mut k, "cd.1");
        assert_eq!(k.text, "abcd.1");
    }

    #[test]
    fn shift_applies_once() {
        let mut k = Keyboard::new("t", "");
        k.row = 4;
        k.col = 0; // Shift
        assert_eq!(k.focused_cap(), Cap::Shift);
        k.on_key(Key::Ok);
        assert!(k.shift);
        assert_eq!(k.rows()[1][0], Cap::Char('Q'));
        k.on_key(Key::Char('a'));
        assert_eq!(k.text, "A");
        assert!(!k.shift);
    }

    #[test]
    fn symbols_layer_and_language_switch() {
        let mut k = Keyboard::new("t", "");
        k.row = 4;
        k.col = 1;
        k.on_key(Key::Ok); // 123
        assert!(k.symbols);
        assert_eq!(k.rows()[1][0], Cap::Char('-'));
        k.on_key(Key::Ok); // ABC (focus stays on the same key)
        assert!(!k.symbols);
        k.col = 2;
        k.on_key(Key::Ok); // language: FA
        assert_eq!(k.layout, 1);
        assert_eq!(k.rows()[1][0], Cap::Char('\u{0636}'));
        k.on_key(Key::Ok); // RU
        k.on_key(Key::Ok); // back to EN
        assert_eq!(k.layout, 0);
    }

    #[test]
    fn persian_symbols_layer_has_extra_row() {
        let mut k = Keyboard::new("t", "");
        k.layout = 1;
        k.symbols = true;
        assert_eq!(k.rows().len(), 5);
        assert_eq!(k.rows()[3][0], Cap::Char('\u{060C}'));
    }

    #[test]
    fn done_returns_the_text_and_back_cancels() {
        let mut k = Keyboard::new("t", "hello");
        k.row = 4;
        k.col = 6;
        assert_eq!(k.on_key(Key::Ok), KbEvent::Done("hello".to_string()));
        assert_eq!(k.on_key(Key::Back), KbEvent::Cancel);
    }

    #[test]
    fn clear_empties_the_text() {
        let mut k = Keyboard::new("t", "abc");
        k.row = 4;
        k.col = 5;
        assert_eq!(k.focused_cap(), Cap::Clear);
        assert_eq!(k.on_key(Key::Ok), KbEvent::Changed);
        assert_eq!(k.text, "");
        assert_eq!(k.on_key(Key::Ok), KbEvent::None);
    }

    #[test]
    fn cursor_moves_between_rows_of_different_length() {
        let mut k = Keyboard::new("t", "");
        k.row = 1;
        k.col = 9; // 'p' at the right end of the 10-key row
        k.on_key(Key::Down); // row 2 has 9 keys
        assert_eq!(k.row, 2);
        assert_eq!(k.col, 8);
        k.on_key(Key::Down);
        k.on_key(Key::Down); // bottom row (7 keys): right side
        assert_eq!(k.row, 4);
        assert_eq!(k.col, 6);
        k.on_key(Key::Up);
        assert_eq!(k.row, 3);
        for _ in 0..20 {
            k.on_key(Key::Left);
        }
        assert_eq!(k.col, 0);
        for _ in 0..20 {
            k.on_key(Key::Right);
        }
        assert_eq!(k.col, 8);
    }

    #[test]
    fn text_length_is_limited() {
        let mut k = Keyboard::new("t", &"x".repeat(MAX_LEN));
        assert_eq!(k.on_key(Key::Char('y')), KbEvent::None);
        assert_eq!(k.text.chars().count(), MAX_LEN);
    }

    #[test]
    fn every_layout_glyph_exists_in_the_font() {
        let f = crate::gfx::font::font();
        for lay in LAYOUTS.iter() {
            for s in [lay.numbers, lay.rows[0], lay.rows[1], lay.rows[2], lay.extra] {
                for c in s.chars() {
                    assert!(f.has(c as u32, true), "{} lacks U+{:04X}", lay.name, c as u32);
                    assert!(f.has(upper(c) as u32, true));
                }
            }
        }
        for c in SYMBOL_ROWS.iter().flat_map(|s| s.chars()) {
            assert!(f.has(c as u32, true));
        }
        for c in ['\u{232B}', '\u{21E7}', '\u{2713}'] {
            assert!(f.has(c as u32, true));
        }
    }
}
