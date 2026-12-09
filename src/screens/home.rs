//! The home screen: choose a storage backend (or a test screen).

use crate::gfx::renderer::Renderer;
use crate::input::Key;
use crate::text::Align;
use crate::ui::theme::theme;

pub const TILES: [(&str, &str); 5] = [
    ("Local files", "TV and USB storage"),
    ("Demo server", "Fake backend, no network"),
    ("Text test", "Fonts, bidi, keyboard"),
    ("Diagnostics", "Remote keys, GL, log"),
    ("Exit", "Close NetFiles"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HomeCmd {
    None,
    Local,
    Fake,
    TextTest,
    Diagnostics,
    Exit,
}

pub struct Home {
    pub focus: usize,
}

impl Home {
    pub fn new() -> Home {
        Home { focus: 0 }
    }

    pub fn on_key(&mut self, key: Key, repeat: bool) -> HomeCmd {
        match key {
            Key::Left => {
                self.focus = self.focus.saturating_sub(1);
                HomeCmd::None
            }
            Key::Right => {
                self.focus = (self.focus + 1).min(TILES.len() - 1);
                HomeCmd::None
            }
            Key::Ok if !repeat => match self.focus {
                0 => HomeCmd::Local,
                1 => HomeCmd::Fake,
                2 => HomeCmd::TextTest,
                3 => HomeCmd::Diagnostics,
                _ => HomeCmd::Exit,
            },
            _ => HomeCmd::None,
        }
    }

    pub fn draw(&self, r: &mut Renderer, now: f64, version: &str) {
        let t = theme();
        r.gradient(0.0, 0.0, 1920.0, 1080.0, 0.0, t.bg_top, t.bg_bottom);
        r.rect(80.0, 60.0, 96.0, 96.0, 24.0, t.accent);
        r.text_aligned(80.0, 76.0, 96.0, 64.0, true, t.on_accent, "N", Align::Center);
        r.text(206.0, 56.0, 60.0, true, t.text, "NetFiles Native");
        r.text(208.0, 124.0, 28.0, false, t.dim, &format!("Stage 3a checkpoint - v{} - native SDL2 + OpenGL ES 2.0", version));

        let (tw, th, gap) = (320.0f32, 340.0f32, 40.0f32);
        let total = TILES.len() as f32 * tw + (TILES.len() as f32 - 1.0) * gap;
        let x0 = (1920.0 - total) / 2.0;
        let y = 300.0;
        for (i, (name, sub)) in TILES.iter().enumerate() {
            let x = x0 + i as f32 * (tw + gap);
            let focused = i == self.focus;
            if focused {
                r.rect(x - 7.0, y - 7.0, tw + 14.0, th + 14.0, 30.0, t.accent);
            }
            r.rect(x, y, tw, th, 24.0, if focused { t.panel_focus } else { t.panel });
            r.rect(x + tw / 2.0 - 46.0, y + 50.0, 92.0, 92.0, 22.0, if focused { t.accent } else { t.panel_hi });
            let glyph = name.chars().next().map(|c| c.to_string()).unwrap_or_default();
            r.text_aligned(x + tw / 2.0 - 46.0, y + 68.0, 92.0, 54.0, true, if focused { t.on_accent } else { t.text }, &glyph, Align::Center);
            r.text_aligned(x + 10.0, y + 178.0, tw - 20.0, 34.0, true, t.text, name, Align::Center);
            r.text_aligned(x + 14.0, y + 232.0, tw - 28.0, 22.0, false, t.dim, sub, Align::Center);
        }

        let pulse = 0.55 + 0.45 * ((now * 4.0).sin() as f32);
        r.rect(80.0, 740.0, 14.0, 14.0, 7.0, [t.green[0], t.green[1], t.green[2], pulse]);
        r.text(108.0, 730.0, 24.0, false, t.dim, "Render loop running");
        r.text(80.0, 800.0, 24.0, false, t.dim, "Back / Home (the TV minimises the app): goes up one level; at this screen the app closes after a few seconds.");
        r.text(80.0, 840.0, 24.0, false, t.dim, "SMB servers, thumbnails, copy/move/delete, search and the photo/text viewers arrive in the next checkpoints (3b, 3c).");
        r.text(80.0, 1030.0, 22.0, false, t.dim, "D-pad: move    OK: open");
    }
}

impl Default for Home {
    fn default() -> Self {
        Home::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_moves_and_clamps() {
        let mut h = Home::new();
        h.on_key(Key::Left, false);
        assert_eq!(h.focus, 0);
        for _ in 0..10 {
            h.on_key(Key::Right, false);
        }
        assert_eq!(h.focus, TILES.len() - 1);
    }

    #[test]
    fn ok_selects_each_tile() {
        let expect = [HomeCmd::Local, HomeCmd::Fake, HomeCmd::TextTest, HomeCmd::Diagnostics, HomeCmd::Exit];
        for (i, e) in expect.iter().enumerate() {
            let mut h = Home { focus: i };
            assert_eq!(h.on_key(Key::Ok, false), *e);
            assert_eq!(h.on_key(Key::Ok, true), HomeCmd::None);
        }
    }
}
