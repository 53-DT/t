//! A modal message dialog with a row of buttons.

use crate::gfx::renderer::Renderer;
use crate::input::Key;
use crate::text::{wrap, Align};
use crate::ui::theme::theme;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DialogEvent {
    None,
    /// Index of the chosen button.
    Chosen(usize),
    Cancelled,
}

#[derive(Clone, Debug)]
pub struct Dialog {
    pub title: String,
    /// Each entry is one paragraph; long ones are wrapped when drawn.
    pub lines: Vec<String>,
    pub buttons: Vec<String>,
    pub focus: usize,
}

impl Dialog {
    pub fn new(title: &str, lines: Vec<String>, buttons: Vec<&str>) -> Dialog {
        Dialog { title: title.to_string(), lines, buttons: buttons.into_iter().map(|b| b.to_string()).collect(), focus: 0 }
    }

    pub fn on_key(&mut self, key: Key) -> DialogEvent {
        match key {
            Key::Left => {
                self.focus = self.focus.saturating_sub(1);
                DialogEvent::None
            }
            Key::Right => {
                if self.focus + 1 < self.buttons.len() {
                    self.focus += 1;
                }
                DialogEvent::None
            }
            Key::Ok => DialogEvent::Chosen(self.focus),
            Key::Back | Key::Backspace => DialogEvent::Cancelled,
            _ => DialogEvent::None,
        }
    }

    pub fn draw(&self, r: &mut Renderer) {
        let t = theme();
        r.rect(0.0, 0.0, 1920.0, 1080.0, 0.0, t.scrim);
        let (w, text_w) = (1100.0f32, 1020.0f32);
        let mut body: Vec<String> = Vec::new();
        for l in &self.lines {
            body.extend(wrap(l, 28.0, false, text_w, 6));
        }
        let h = 150.0 + body.len() as f32 * 40.0 + 110.0;
        let x = (1920.0 - w) / 2.0;
        let y = (1080.0 - h) / 2.0;
        r.rect(x, y, w, h, 26.0, t.panel);
        r.text_aligned(x + 40.0, y + 34.0, text_w, 36.0, true, t.accent, &self.title, Align::Start);
        for (i, l) in body.iter().enumerate() {
            r.text_aligned(x + 40.0, y + 110.0 + i as f32 * 40.0, text_w, 28.0, false, t.text, l, Align::Start);
        }
        let n = self.buttons.len().max(1) as f32;
        let bw = 240.0;
        let total = n * bw + (n - 1.0) * 24.0;
        let mut bx = x + (w - total) / 2.0;
        let by = y + h - 90.0;
        for (i, b) in self.buttons.iter().enumerate() {
            let focused = i == self.focus;
            if focused {
                r.rect(bx - 5.0, by - 5.0, bw + 10.0, 70.0, 22.0, t.accent);
            }
            r.rect(bx, by, bw, 60.0, 18.0, if focused { t.panel_focus } else { t.panel_hi });
            r.text_aligned(bx, by + 13.0, bw, 30.0, true, t.text, b, Align::Center);
            bx += bw + 24.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d() -> Dialog {
        Dialog::new("Title", vec!["line".to_string()], vec!["OK", "Cancel"])
    }

    #[test]
    fn buttons_move_and_choose() {
        let mut d = d();
        assert_eq!(d.on_key(Key::Ok), DialogEvent::Chosen(0));
        d.on_key(Key::Right);
        assert_eq!(d.focus, 1);
        d.on_key(Key::Right);
        assert_eq!(d.focus, 1);
        assert_eq!(d.on_key(Key::Ok), DialogEvent::Chosen(1));
        d.on_key(Key::Left);
        d.on_key(Key::Left);
        assert_eq!(d.focus, 0);
    }

    #[test]
    fn back_cancels_and_other_keys_are_ignored() {
        let mut d = d();
        assert_eq!(d.on_key(Key::Back), DialogEvent::Cancelled);
        assert_eq!(d.on_key(Key::Backspace), DialogEvent::Cancelled);
        assert_eq!(d.on_key(Key::Up), DialogEvent::None);
        assert_eq!(d.on_key(Key::Char('x')), DialogEvent::None);
    }
}
