//! The Stage 2 application screen: a native NetFiles home/diagnostics view.
//!
//! State handling (`App`) is pure and unit-tested on the host. Drawing (`App::draw`) only
//! issues renderer calls, so it needs a GL context and is verified on the TV.

use std::collections::VecDeque;

use crate::gfx::renderer::{fit, rgb, text_width, Renderer};
use crate::input::Key;

pub const APP_NAME: &str = "NetFiles Native";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const TILES: [&str; 3] = ["Servers", "Local files", "Settings"];

const QUIT_CONFIRM_SECS: f64 = 3.0;
const LIGHT_SECS: f64 = 0.25;
const TOAST_SECS: f64 = 2.5;
const LOG_LINES: usize = 6;

/// Facts gathered while bringing up SDL2 and OpenGL ES (all shown on screen).
#[derive(Clone, Debug, Default)]
pub struct SysInfo {
    pub sdl_version: String,
    pub sdl_video_driver: String,
    pub compiled_drivers: String,
    pub window_size: (i32, i32),
    pub drawable_size: (i32, i32),
    pub display_mode: String,
    pub gl_version: String,
    pub gl_renderer: String,
    pub gl_vendor: String,
    pub glsl_version: String,
    pub window_mode: String,
    pub vsync: String,
}

pub struct App {
    pub info: SysInfo,
    now: f64,
    frames: u64,
    fps: f64,
    fps_frames: u64,
    fps_t0: f64,
    last_input: String,
    log: VecDeque<String>,
    focus: usize,
    lit_until: [f64; 6],
    held: [bool; 6],
    quit_armed_until: f64,
    quit: bool,
    toast: Option<(String, f64)>,
    errors: Vec<String>,
}

impl App {
    pub fn new(info: SysInfo) -> App {
        App {
            info,
            now: 0.0,
            frames: 0,
            fps: 0.0,
            fps_frames: 0,
            fps_t0: 0.0,
            last_input: "(none yet - press a remote key)".to_string(),
            log: VecDeque::new(),
            focus: 0,
            lit_until: [0.0; 6],
            held: [false; 6],
            quit_armed_until: 0.0,
            quit: false,
            toast: None,
            errors: Vec::new(),
        }
    }

    pub fn should_quit(&self) -> bool {
        self.quit
    }
    pub fn request_quit(&mut self) {
        self.quit = true;
    }
    pub fn focus(&self) -> usize {
        self.focus
    }
    pub fn frames(&self) -> u64 {
        self.frames
    }
    pub fn fps(&self) -> f64 {
        self.fps
    }
    pub fn quit_armed(&self) -> bool {
        self.now < self.quit_armed_until
    }
    pub fn log_lines(&self) -> Vec<String> {
        self.log.iter().cloned().collect()
    }
    pub fn toast_text(&self) -> Option<&str> {
        match &self.toast {
            Some((t, until)) if self.now < *until => Some(t.as_str()),
            _ => None,
        }
    }

    pub fn push_error(&mut self, e: String) {
        if self.errors.len() >= 3 {
            self.errors.remove(0);
        }
        self.errors.push(e);
    }

    /// Records an input line in the on-screen log and as the "last input" line.
    pub fn note_input(&mut self, line: String, log_it: bool) {
        self.last_input = line.clone();
        if log_it {
            if self.log.len() >= LOG_LINES {
                self.log.pop_front();
            }
            self.log.push_back(line);
        }
    }

    /// Per-frame bookkeeping (frame counter, FPS, expiry timers).
    pub fn update(&mut self, now: f64) {
        self.now = now;
        self.frames += 1;
        self.fps_frames += 1;
        let dt = now - self.fps_t0;
        if dt >= 0.5 {
            self.fps = self.fps_frames as f64 / dt;
            self.fps_frames = 0;
            self.fps_t0 = now;
        }
    }

    /// Handles a mapped remote key. `repeat` events only keep the indicator lit.
    pub fn on_key(&mut self, key: Key, down: bool, repeat: bool, now: f64) {
        self.now = now;
        if let Some(i) = key.index() {
            self.held[i] = down;
            if down {
                self.lit_until[i] = now + LIGHT_SECS;
            }
        }
        if !down || repeat {
            return;
        }
        if key != Key::Back && key != Key::Other {
            self.quit_armed_until = 0.0;
        }
        match key {
            Key::Left => self.focus = self.focus.saturating_sub(1),
            Key::Right => self.focus = (self.focus + 1).min(TILES.len() - 1),
            Key::Ok => {
                self.toast = Some((
                    format!("'{}' arrives in a later stage - input works!", TILES[self.focus]),
                    now + TOAST_SECS,
                ));
            }
            Key::Back => {
                if now < self.quit_armed_until {
                    self.quit = true;
                } else {
                    self.quit_armed_until = now + QUIT_CONFIRM_SECS;
                    self.toast = Some(("Press Back again to exit NetFiles".to_string(), now + QUIT_CONFIRM_SECS));
                }
            }
            Key::Up | Key::Down | Key::Other => {}
        }
    }

    fn key_lit(&self, k: Key) -> bool {
        match k.index() {
            Some(i) => self.held[i] || self.now < self.lit_until[i],
            None => false,
        }
    }

    pub fn draw(&self, r: &mut Renderer, now: f64) {
        let bg_top = rgb(0x0e1116, 1.0);
        let bg_bot = rgb(0x17202b, 1.0);
        let panel = rgb(0x1b232e, 1.0);
        let panel_hi = rgb(0x253140, 1.0);
        let teal = rgb(0x3fb6a8, 1.0);
        let text = rgb(0xe8edf3, 1.0);
        let dim = rgb(0x8d9aab, 1.0);
        let green = rgb(0x4cd07d, 1.0);
        let red = rgb(0xff6b6b, 1.0);
        let amber = rgb(0xffc857, 1.0);

        r.gradient(0.0, 0.0, 1920.0, 1080.0, 0.0, bg_top, bg_bot);

        // ---- header ----------------------------------------------------------------
        r.rect(80.0, 44.0, 84.0, 84.0, 22.0, teal);
        r.text(106.0, 58.0, 56.0, true, rgb(0x0e1116, 1.0), "N");
        r.text(190.0, 40.0, 54.0, true, text, APP_NAME);
        r.text(192.0, 100.0, 26.0, false, dim, &format!("Stage 2 - native SDL2 + OpenGL ES 2.0 - v{}", APP_VERSION));

        let pulse = 0.55 + 0.45 * ((now * 4.0).sin() as f32);
        r.rect(1360.0, 60.0, 480.0, 56.0, 28.0, rgb(0x15402c, 1.0));
        r.rect(1384.0, 80.0, 16.0, 16.0, 8.0, [green[0], green[1], green[2], pulse]);
        r.text(1414.0, 70.0, 28.0, true, green, "RENDER LOOP RUNNING");

        // ---- diagnostics panel -----------------------------------------------------
        let (px, py, pw, ph) = (80.0, 160.0, 940.0, 640.0);
        r.rect(px, py, pw, ph, 24.0, panel);
        r.text(px + 36.0, py + 24.0, 30.0, true, teal, "Runtime diagnostics");
        let i = &self.info;
        let loop_line = format!("running - frame {} - {:.0} fps", self.frames, self.fps);
        let rows: Vec<(&str, String, [f32; 4])> = vec![
            ("Application", format!("{} {}", APP_NAME, APP_VERSION), text),
            ("SDL2 version", i.sdl_version.clone(), text),
            ("SDL video driver", i.sdl_video_driver.clone(), text),
            ("Window / drawable", format!("{}x{} / {}x{} ({})", i.window_size.0, i.window_size.1, i.drawable_size.0, i.drawable_size.1, i.window_mode), text),
            ("Display mode", i.display_mode.clone(), text),
            ("OpenGL ES version", i.gl_version.clone(), text),
            ("GL renderer", i.gl_renderer.clone(), text),
            ("GL vendor", i.gl_vendor.clone(), text),
            ("GLSL / vsync", format!("{} / {}", i.glsl_version, i.vsync), text),
            ("Rendering loop", loop_line, green),
            ("Last input", self.last_input.clone(), amber),
            (
                "Errors",
                match self.errors.last() {
                    Some(e) => e.clone(),
                    None => "none".to_string(),
                },
                if self.errors.is_empty() { green } else { red },
            ),
        ];
        let mut y = py + 82.0;
        for (label, value, color) in rows {
            r.text(px + 36.0, y, 24.0, false, dim, label);
            let v = fit(&value, 25.0, false, pw - 330.0 - 36.0);
            r.text(px + 330.0, y, 25.0, false, color, &v);
            y += 44.0;
        }

        // ---- remote test panel -----------------------------------------------------
        let (rx, ry, rw, rh) = (1060.0, 160.0, 780.0, 330.0);
        r.rect(rx, ry, rw, rh, 24.0, panel);
        r.text(rx + 36.0, ry + 24.0, 30.0, true, teal, "Remote control test");
        let btn = |r: &mut Renderer, k: Key, x: f32, y: f32, w: f32, h: f32, label: &str| {
            let lit = self.key_lit(k);
            r.rect(x, y, w, h, 16.0, if lit { teal } else { panel_hi });
            let c = if lit { rgb(0x0e1116, 1.0) } else { text };
            let tw = text_width(label, 26.0, true);
            r.text(x + (w - tw) / 2.0, y + (h - 26.0) / 2.0 - 2.0, 26.0, true, c, label);
        };
        let cx = rx + 250.0;
        btn(r, Key::Up, cx, ry + 80.0, 130.0, 62.0, "UP");
        btn(r, Key::Left, cx - 150.0, ry + 154.0, 130.0, 62.0, "LEFT");
        btn(r, Key::Ok, cx, ry + 154.0, 130.0, 62.0, "OK");
        btn(r, Key::Right, cx + 150.0, ry + 154.0, 130.0, 62.0, "RIGHT");
        btn(r, Key::Down, cx, ry + 228.0, 130.0, 62.0, "DOWN");
        btn(r, Key::Back, rx + 36.0, ry + 154.0, 120.0, 62.0, "BACK");
        r.text(rx + 36.0, ry + 90.0, 22.0, false, dim, "Press remote keys");

        // ---- focusable tiles -------------------------------------------------------
        let ty = 520.0;
        let tw = 240.0;
        for (n, name) in TILES.iter().enumerate() {
            let x = rx + n as f32 * (tw + 30.0);
            let focused = n == self.focus;
            if focused {
                r.rect(x - 6.0, ty - 6.0, tw + 12.0, 280.0 + 12.0, 26.0, teal);
            }
            r.rect(x, ty, tw, 280.0, 22.0, if focused { rgb(0x20323a, 1.0) } else { panel });
            r.rect(x + tw / 2.0 - 36.0, ty + 50.0, 72.0, 72.0, 18.0, if focused { teal } else { panel_hi });
            let nw = text_width(name, 28.0, true);
            r.text(x + (tw - nw) / 2.0, ty + 160.0, 28.0, true, text, name);
            let hint = "stage 3+";
            let hw = text_width(hint, 20.0, false);
            r.text(x + (tw - hw) / 2.0, ty + 212.0, 20.0, false, dim, hint);
        }

        // ---- input log -------------------------------------------------------------
        let (lx, ly, lw, lh) = (80.0, 830.0, 1760.0, 190.0);
        r.rect(lx, ly, lw, lh, 20.0, panel);
        r.text(lx + 36.0, ly + 14.0, 24.0, true, teal, "Input log (raw SDL scancode / keycode)");
        for (n, line) in self.log.iter().enumerate() {
            let l = fit(line, 22.0, false, lw - 72.0);
            r.text(lx + 36.0, ly + 52.0 + n as f32 * 26.0, 20.0, false, text, &l);
        }

        // ---- footer: progress bar proves the loop is alive ---------------------------
        r.text(80.0, 1040.0, 22.0, false, dim, "D-pad: move focus    OK: select    Back twice: exit");
        let bar_w = 360.0;
        let bx = 1840.0 - bar_w;
        r.rect(bx, 1046.0, bar_w, 10.0, 5.0, panel_hi);
        let pos = ((now * 0.8).fract() as f32) * (bar_w - 80.0);
        r.rect(bx + pos, 1046.0, 80.0, 10.0, 5.0, teal);

        // ---- toast -----------------------------------------------------------------
        if let Some(t) = self.toast_text() {
            let w = text_width(t, 30.0, true) + 80.0;
            let x = (1920.0 - w) / 2.0;
            let col = if self.quit_armed() { rgb(0x5a3b12, 1.0) } else { rgb(0x15402c, 1.0) };
            r.rect(x, 740.0, w, 70.0, 35.0, col);
            r.text(x + 40.0, 758.0, 30.0, true, text, t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        App::new(SysInfo::default())
    }

    #[test]
    fn focus_moves_and_clamps() {
        let mut a = app();
        a.on_key(Key::Left, true, false, 1.0);
        assert_eq!(a.focus(), 0);
        a.on_key(Key::Right, true, false, 1.1);
        a.on_key(Key::Right, true, false, 1.2);
        a.on_key(Key::Right, true, false, 1.3);
        assert_eq!(a.focus(), TILES.len() - 1);
        a.on_key(Key::Left, true, false, 1.4);
        assert_eq!(a.focus(), TILES.len() - 2);
    }

    #[test]
    fn repeat_and_release_do_not_move_focus() {
        let mut a = app();
        a.on_key(Key::Right, true, true, 1.0);
        a.on_key(Key::Right, false, false, 1.1);
        assert_eq!(a.focus(), 0);
    }

    #[test]
    fn back_needs_two_presses_within_window() {
        let mut a = app();
        a.on_key(Key::Back, true, false, 10.0);
        assert!(!a.should_quit() && a.quit_armed());
        a.on_key(Key::Back, false, false, 10.1);
        a.on_key(Key::Back, true, false, 11.0);
        assert!(a.should_quit());
    }

    #[test]
    fn back_confirmation_expires() {
        let mut a = app();
        a.on_key(Key::Back, true, false, 10.0);
        a.on_key(Key::Back, true, false, 14.0); // 4 s later: re-arms instead of quitting
        assert!(!a.should_quit());
    }

    #[test]
    fn other_key_cancels_pending_exit() {
        let mut a = app();
        a.on_key(Key::Back, true, false, 10.0);
        a.on_key(Key::Down, true, false, 10.5);
        a.on_key(Key::Back, true, false, 11.0);
        assert!(!a.should_quit());
    }

    #[test]
    fn ok_shows_toast_that_expires() {
        let mut a = app();
        a.on_key(Key::Ok, true, false, 5.0);
        a.update(5.1);
        assert!(a.toast_text().is_some());
        a.update(9.0);
        assert!(a.toast_text().is_none());
    }

    #[test]
    fn key_indicator_stays_lit_while_held_and_briefly_after() {
        let mut a = app();
        a.on_key(Key::Up, true, false, 3.0);
        a.update(4.0);
        assert!(a.key_lit(Key::Up)); // still held
        a.on_key(Key::Up, false, false, 4.0);
        a.update(4.1);
        assert!(!a.key_lit(Key::Up)); // released, light window (from the press at 3.0) is over
        a.on_key(Key::Up, true, false, 5.0);
        a.on_key(Key::Up, false, false, 5.05);
        a.update(5.1);
        assert!(a.key_lit(Key::Up)); // brief tap stays lit for LIGHT_SECS
        a.update(5.5);
        assert!(!a.key_lit(Key::Up));
    }

    #[test]
    fn fps_is_measured() {
        let mut a = app();
        for n in 0..=60 {
            a.update(n as f64 / 60.0);
        }
        assert!(a.frames() == 61);
        assert!((a.fps() - 60.0).abs() < 5.0, "fps {}", a.fps());
    }

    #[test]
    fn input_log_is_bounded() {
        let mut a = app();
        for n in 0..20 {
            a.note_input(format!("e{}", n), true);
        }
        assert_eq!(a.log_lines().len(), LOG_LINES);
        assert_eq!(a.log_lines().last().unwrap(), "e19");
    }

    #[test]
    fn errors_are_bounded() {
        let mut a = app();
        for n in 0..10 {
            a.push_error(format!("err {}", n));
        }
        assert_eq!(a.errors.len(), 3);
    }
}
