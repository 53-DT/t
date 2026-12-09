//! Text rendering + keyboard test: shows sample strings in every script the Stage 3a font can
//! draw (so the owner can check shaping and bidi on the TV) and lets the on-screen keyboard be
//! tried out. Right-to-left and mixed text are drawn with the real text engine.

use crate::gfx::renderer::Renderer;
use crate::input::Key;
use crate::text::Align;
use crate::ui::keyboard::{KbEvent, Keyboard};
use crate::ui::theme::theme;

pub const SAMPLES: [(&str, &str); 10] = [
    ("English", "The quick brown fox jumps over the lazy dog 0123456789"),
    ("Accents", "Caf\u{00E9} na\u{00EF}ve \u{00FC}ber \u{00C5}ngstr\u{00F6}m \u{0141}\u{00F3}d\u{017A} \u{015E}i\u{015F}li"),
    ("Cyrillic", "\u{041F}\u{0440}\u{0438}\u{0432}\u{0435}\u{0442}, \u{043C}\u{0438}\u{0440}! \u{0421}\u{044A}\u{0435}\u{0448}\u{044C} \u{0435}\u{0449}\u{0451}"),
    ("Greek", "\u{0393}\u{03B5}\u{03B9}\u{03B1} \u{03C3}\u{03BF}\u{03C5} \u{039A}\u{03CC}\u{03C3}\u{03BC}\u{03B5} \u{03B1}\u{03B2}\u{03B3}\u{03B4}"),
    ("Vietnamese", "Ti\u{1EBF}ng Vi\u{1EC7}t: \u{0111}\u{01B0}\u{1EE3}c \u{1EA2}n \u{1ED5}n ph\u{1EE5}c v\u{1EE5}"),
    ("Arabic", "\u{0645}\u{0631}\u{062D}\u{0628}\u{0627} \u{0628}\u{0627}\u{0644}\u{0639}\u{0627}\u{0644}\u{0645} - \u{0644}\u{0627} \u{064A}\u{0648}\u{062C}\u{062F} \u{0645}\u{0644}\u{0641}"),
    ("Persian", "\u{0633}\u{0644}\u{0627}\u{0645} \u{062F}\u{0646}\u{06CC}\u{0627}\u{060C} \u{0686}\u{0634}\u{0645}\u{0647} \u{067E}\u{0698}\u{0648}\u{0647}\u{0634} \u{06AF}\u{0632}\u{0627}\u{0631}\u{0634} \u{06F1}\u{06F4}\u{06F0}\u{06F4}"),
    ("Mixed (bidi)", "Report - \u{06AF}\u{0632}\u{0627}\u{0631}\u{0634} 2026 (final).pdf"),
    ("Mixed 2", "\u{0641}\u{0627}\u{06CC}\u{0644}\u{200C}\u{0647}\u{0627}: NetFiles v0.3 \u{0628}\u{0627} 12 \u{0645}\u{0648}\u{0631}\u{062F}"),
    ("Not yet drawn", "\u{65E5}\u{672C}\u{8A9E} \u{4E2D}\u{6587} \u{D55C}\u{AD6D}\u{C5B4} \u{0939}\u{093F}\u{0928}\u{094D}\u{0926}\u{0940} \u{0E44}\u{0E17}\u{0E22} (needs another font)"),
];

pub struct TextDemo {
    pub text: String,
    kb: Option<Keyboard>,
}

impl TextDemo {
    pub fn new() -> TextDemo {
        TextDemo { text: String::new(), kb: None }
    }

    pub fn has_keyboard(&self) -> bool {
        self.kb.is_some()
    }

    /// Returns true when the screen should be closed (back to home).
    pub fn on_key(&mut self, key: Key, repeat: bool) -> bool {
        if let Some(mut kb) = self.kb.take() {
            match kb.on_key(key) {
                KbEvent::Done(t) => self.text = t,
                KbEvent::Cancel => {}
                _ => self.kb = Some(kb),
            }
            return false;
        }
        match key {
            Key::Back | Key::Backspace => !repeat,
            Key::Ok if !repeat => {
                self.kb = Some(Keyboard::new("Type something", &self.text));
                false
            }
            _ => false,
        }
    }

    /// System back: close the keyboard first, otherwise leave the screen.
    pub fn back(&mut self) -> bool {
        if self.kb.take().is_some() {
            return false;
        }
        true
    }

    pub fn draw(&self, r: &mut Renderer, now: f64) {
        let t = theme();
        r.gradient(0.0, 0.0, 1920.0, 1080.0, 0.0, t.bg_top, t.bg_bottom);
        r.text(80.0, 40.0, 44.0, true, t.text, "Text rendering test");
        r.text(80.0, 100.0, 24.0, false, t.dim, "Check that every line below is drawn correctly (letters joined for Arabic/Persian, right-to-left order, accents).");
        let mut y = 150.0;
        for (label, s) in SAMPLES.iter() {
            r.rect(80.0, y, 1760.0, 62.0, 14.0, t.panel);
            r.text_aligned(100.0, y + 17.0, 250.0, 24.0, false, t.dim, label, Align::Left);
            r.text_aligned(370.0, y + 11.0, 1450.0, 36.0, false, t.text, s, Align::Start);
            y += 70.0;
        }
        r.rect(80.0, y + 10.0, 1760.0, 76.0, 16.0, t.panel_hi);
        r.text_aligned(100.0, y + 20.0, 250.0, 24.0, false, t.dim, "Typed text", Align::Left);
        let shown = if self.text.is_empty() { "(press OK to open the on-screen keyboard)".to_string() } else { self.text.clone() };
        let col = if self.text.is_empty() { t.dim } else { t.amber };
        r.text_aligned(370.0, y + 24.0, 1450.0, 36.0, false, col, &crate::text::truncate(&shown, 36.0, false, 1440.0), Align::Start);
        r.text(80.0, 1030.0, 22.0, false, t.dim, "OK: keyboard    Back: home");
        if let Some(k) = &self.kb {
            k.draw(r, now);
        }
    }
}

impl Default for TextDemo {
    fn default() -> Self {
        TextDemo::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_round_trip() {
        let mut d = TextDemo::new();
        assert!(!d.on_key(Key::Ok, false));
        assert!(d.has_keyboard());
        d.on_key(Key::Char('h'), false);
        d.on_key(Key::Char('i'), false);
        // Done key
        d.kb.as_mut().unwrap().row = 4;
        d.kb.as_mut().unwrap().col = 6;
        d.on_key(Key::Ok, false);
        assert!(!d.has_keyboard());
        assert_eq!(d.text, "hi");
        assert!(d.on_key(Key::Back, false));
    }

    #[test]
    fn back_closes_keyboard_before_leaving() {
        let mut d = TextDemo::new();
        d.on_key(Key::Ok, false);
        assert!(!d.back());
        assert!(!d.has_keyboard());
        assert!(d.back());
    }

    #[test]
    fn every_sample_character_is_drawable_or_deliberately_not() {
        let f = crate::gfx::font::font();
        for (label, s) in SAMPLES.iter() {
            if *label == "Not yet drawn" {
                continue;
            }
            for c in s.chars() {
                let cp = c as u32;
                if cp == 0x200C {
                    continue;
                }
                assert!(f.has(cp, false), "{}: U+{:04X} missing from the font", label, cp);
            }
        }
    }
}
