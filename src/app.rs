//! The application: screen router + shared diagnostics state.
//!
//! Stage 2 was a single diagnostics screen. Stage 3a keeps it (as the "Diagnostics" screen, so
//! remote-key and GL facts stay visible) and adds the home screen, the file browser and the text
//! test. State handling is pure and unit-tested on the host; drawing only issues renderer calls.

use std::collections::VecDeque;
use std::sync::Arc;

use crate::backend::fake::FakeBackend;
use crate::backend::local::LocalBackend;
use crate::gfx::renderer::{fit, rgb, text_width, Renderer};
use crate::input::Key;
use crate::screens::browser::{Browser, Exit};
use crate::screens::home::{Home, HomeCmd};
use crate::screens::textdemo::TextDemo;
use crate::text::Align;
use crate::ui::theme::theme;

pub const APP_NAME: &str = "NetFiles Native";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

const QUIT_CONFIRM_SECS: f64 = 3.0;
const LIGHT_SECS: f64 = 0.25;
const TOAST_SECS: f64 = 2.5;
const LOG_LINES: usize = 8;

/// Facts gathered while bringing up SDL2 and OpenGL ES (all shown on the diagnostics screen).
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

pub enum Screen {
    Home(Home),
    Browser(Box<Browser>),
    TextDemo(TextDemo),
    Diagnostics,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    None,
    Home,
    HomeBack,
    OpenLocal,
    OpenFake,
    OpenText,
    OpenDiagnostics,
    Exit,
}

pub struct App {
    pub info: SysInfo,
    now: f64,
    last_update: f64,
    frames: u64,
    fps: f64,
    fps_frames: u64,
    fps_t0: f64,
    last_input: String,
    log: VecDeque<String>,
    lit_until: [f64; 6],
    held: [bool; 6],
    quit_armed_until: f64,
    quit: bool,
    toast: Option<(String, f64)>,
    errors: Vec<String>,
    screen: Screen,
    home_focus: usize,
}

impl App {
    pub fn new(info: SysInfo) -> App {
        App {
            info,
            now: 0.0,
            last_update: 0.0,
            frames: 0,
            fps: 0.0,
            fps_frames: 0,
            fps_t0: 0.0,
            last_input: "(none yet - press a remote key)".to_string(),
            log: VecDeque::new(),
            lit_until: [0.0; 6],
            held: [false; 6],
            quit_armed_until: 0.0,
            quit: false,
            toast: None,
            errors: Vec::new(),
            screen: Screen::Home(Home::new()),
            home_focus: 0,
        }
    }

    pub fn should_quit(&self) -> bool {
        self.quit
    }
    pub fn request_quit(&mut self) {
        self.quit = true;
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
    pub fn screen_name(&self) -> &'static str {
        match &self.screen {
            Screen::Home(_) => "home",
            Screen::Browser(_) => "browser",
            Screen::TextDemo(_) => "textdemo",
            Screen::Diagnostics => "diagnostics",
        }
    }
    /// True while the home screen is showing (nothing left to go back to).
    pub fn at_home(&self) -> bool {
        matches!(self.screen, Screen::Home(_))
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

    /// Per-frame bookkeeping (frame counter, FPS, animation, background results).
    pub fn update(&mut self, now: f64) {
        let dt = ((now - self.last_update).max(0.0).min(0.1)) as f32;
        self.last_update = now;
        self.now = now;
        self.frames += 1;
        self.fps_frames += 1;
        let span = now - self.fps_t0;
        if span >= 0.5 {
            self.fps = self.fps_frames as f64 / span;
            self.fps_frames = 0;
            self.fps_t0 = now;
        }
        if let Screen::Browser(b) = &mut self.screen {
            b.update(now, dt);
        }
    }

    /// Handles a mapped remote key. `repeat` events only keep the indicator lit and move focus.
    pub fn on_key(&mut self, key: Key, down: bool, repeat: bool, now: f64) {
        self.now = now;
        if let Some(i) = key.index() {
            self.held[i] = down;
            if down {
                self.lit_until[i] = now + LIGHT_SECS;
            }
        }
        if !down || key == Key::Other {
            return;
        }
        let is_back = key == Key::Back || key == Key::Backspace;
        if !(is_back && matches!(self.screen, Screen::Home(_))) {
            self.quit_armed_until = 0.0;
        }
        let act = match &mut self.screen {
            Screen::Home(h) => match h.on_key(key, repeat) {
                HomeCmd::Local => Act::OpenLocal,
                HomeCmd::Fake => Act::OpenFake,
                HomeCmd::TextTest => Act::OpenText,
                HomeCmd::Diagnostics => Act::OpenDiagnostics,
                HomeCmd::Exit => Act::Exit,
                HomeCmd::None => {
                    if is_back && !repeat {
                        Act::HomeBack
                    } else {
                        Act::None
                    }
                }
            },
            Screen::Browser(b) => match b.on_key(key, repeat, now) {
                Exit::Home => Act::Home,
                Exit::None => Act::None,
            },
            Screen::TextDemo(d) => {
                if d.on_key(key, repeat) {
                    Act::Home
                } else {
                    Act::None
                }
            }
            Screen::Diagnostics => {
                if is_back && !repeat {
                    Act::Home
                } else {
                    Act::None
                }
            }
        };
        self.apply(act, now);
    }

    /// webOS handles the Back button itself by minimising the window (EVIDENCE, TV log), so the
    /// app turns "window minimised" into "go back one level". Returns true if something was
    /// popped; false at the home screen (nothing to go back to: the caller may close the app).
    pub fn on_system_back(&mut self, now: f64) -> bool {
        self.now = now;
        let act = match &mut self.screen {
            Screen::Home(_) => return false,
            Screen::Browser(b) => match b.back() {
                Exit::Home => Act::Home,
                Exit::None => Act::None,
            },
            Screen::TextDemo(d) => {
                if d.back() {
                    Act::Home
                } else {
                    Act::None
                }
            }
            Screen::Diagnostics => Act::Home,
        };
        self.apply(act, now);
        true
    }

    fn apply(&mut self, act: Act, now: f64) {
        if let Screen::Home(h) = &self.screen {
            self.home_focus = h.focus;
        }
        match act {
            Act::None => {}
            Act::Home => self.screen = Screen::Home(Home { focus: self.home_focus }),
            Act::HomeBack => {
                if now < self.quit_armed_until {
                    self.quit = true;
                } else {
                    self.quit_armed_until = now + QUIT_CONFIRM_SECS;
                    self.toast = Some(("Press Back again to exit NetFiles".to_string(), now + QUIT_CONFIRM_SECS));
                }
            }
            Act::OpenLocal => self.screen = Screen::Browser(Box::new(Browser::new(Arc::new(LocalBackend::new()), now))),
            Act::OpenFake => self.screen = Screen::Browser(Box::new(Browser::new(Arc::new(FakeBackend::new()), now))),
            Act::OpenText => self.screen = Screen::TextDemo(TextDemo::new()),
            Act::OpenDiagnostics => self.screen = Screen::Diagnostics,
            Act::Exit => self.quit = true,
        }
    }

    fn key_lit(&self, k: Key) -> bool {
        match k.index() {
            Some(i) => self.held[i] || self.now < self.lit_until[i],
            None => false,
        }
    }

    pub fn draw(&self, r: &mut Renderer, now: f64) {
        match &self.screen {
            Screen::Home(h) => h.draw(r, now, APP_VERSION),
            Screen::Browser(b) => b.draw(r, now),
            Screen::TextDemo(d) => d.draw(r, now),
            Screen::Diagnostics => self.draw_diagnostics(r, now),
        }
        if let Some(t) = self.toast_text() {
            let w = text_width(t, 30.0, true) + 80.0;
            let x = (1920.0 - w) / 2.0;
            let col = if self.quit_armed() { rgb(0x5a3b12, 1.0) } else { rgb(0x15402c, 1.0) };
            r.rect(x, 740.0, w, 70.0, 35.0, col);
            r.text(x + 40.0, 758.0, 30.0, true, theme().text, t);
        }
    }

    fn draw_diagnostics(&self, r: &mut Renderer, now: f64) {
        let t = theme();
        r.gradient(0.0, 0.0, 1920.0, 1080.0, 0.0, t.bg_top, t.bg_bottom);
        r.text(80.0, 40.0, 50.0, true, t.text, "Diagnostics");
        r.text(82.0, 98.0, 26.0, false, t.dim, &format!("{} v{} - Stage 3a", APP_NAME, APP_VERSION));

        let (px, py, pw, ph) = (80.0, 160.0, 940.0, 640.0);
        r.rect(px, py, pw, ph, 24.0, t.panel);
        r.text(px + 36.0, py + 24.0, 30.0, true, t.accent, "Runtime diagnostics");
        let i = &self.info;
        let loop_line = format!("running - frame {} - {:.0} fps", self.frames, self.fps);
        let rows: Vec<(&str, String, [f32; 4])> = vec![
            ("Application", format!("{} {}", APP_NAME, APP_VERSION), t.text),
            ("SDL2 version", i.sdl_version.clone(), t.text),
            ("SDL video driver", i.sdl_video_driver.clone(), t.text),
            ("Window / drawable", format!("{}x{} / {}x{} ({})", i.window_size.0, i.window_size.1, i.drawable_size.0, i.drawable_size.1, i.window_mode), t.text),
            ("Display mode", i.display_mode.clone(), t.text),
            ("OpenGL ES version", i.gl_version.clone(), t.text),
            ("GL renderer", i.gl_renderer.clone(), t.text),
            ("GL vendor", i.gl_vendor.clone(), t.text),
            ("GLSL / vsync", format!("{} / {}", i.glsl_version, i.vsync), t.text),
            ("Rendering loop", loop_line, t.green),
            ("Last input", self.last_input.clone(), t.amber),
            (
                "Errors",
                match self.errors.last() {
                    Some(e) => e.clone(),
                    None => "none".to_string(),
                },
                if self.errors.is_empty() { t.green } else { t.red },
            ),
        ];
        let mut y = py + 82.0;
        for (label, value, color) in rows {
            r.text(px + 36.0, y, 24.0, false, t.dim, label);
            let v = fit(&value, 25.0, false, pw - 330.0 - 36.0);
            r.text(px + 330.0, y, 25.0, false, color, &v);
            y += 44.0;
        }

        let (rx, ry, rw, rh) = (1060.0, 160.0, 780.0, 330.0);
        r.rect(rx, ry, rw, rh, 24.0, t.panel);
        r.text(rx + 36.0, ry + 24.0, 30.0, true, t.accent, "Remote control test");
        let btn = |r: &mut Renderer, k: Key, x: f32, y: f32, w: f32, h: f32, label: &str| {
            let lit = self.key_lit(k);
            r.rect(x, y, w, h, 16.0, if lit { t.accent } else { t.panel_hi });
            let c = if lit { t.on_accent } else { t.text };
            r.text_aligned(x, y + (h - 26.0) / 2.0 - 2.0, w, 26.0, true, c, label, Align::Center);
        };
        let cx = rx + 250.0;
        btn(r, Key::Up, cx, ry + 80.0, 130.0, 62.0, "UP");
        btn(r, Key::Left, cx - 150.0, ry + 154.0, 130.0, 62.0, "LEFT");
        btn(r, Key::Ok, cx, ry + 154.0, 130.0, 62.0, "OK");
        btn(r, Key::Right, cx + 150.0, ry + 154.0, 130.0, 62.0, "RIGHT");
        btn(r, Key::Down, cx, ry + 228.0, 130.0, 62.0, "DOWN");
        btn(r, Key::Back, rx + 36.0, ry + 154.0, 120.0, 62.0, "BACK");
        r.text(rx + 36.0, ry + 90.0, 22.0, false, t.dim, "Press remote keys");

        let (nx, ny, nw, nh) = (1060.0, 510.0, 780.0, 290.0);
        r.rect(nx, ny, nw, nh, 24.0, t.panel);
        r.text(nx + 36.0, ny + 20.0, 28.0, true, t.accent, "Please test and report");
        let notes = [
            "1. Press every other remote key once: colour keys,",
            "   numbers, Exit, Info, media keys, channel +/-.",
            "2. Hold a D-pad key for 2 s: does '(repeat)' appear?",
            "3. Press Back / Home: the app should go up a level.",
            "4. Right-click the Magic Remote (button 3 = Back).",
            "Everything is written to the log file as well.",
        ];
        for (n, line) in notes.iter().enumerate() {
            r.text(nx + 36.0, ny + 66.0 + n as f32 * 36.0, 23.0, false, t.text, line);
        }

        let (lx, ly, lw, lh) = (80.0, 830.0, 1760.0, 190.0);
        r.rect(lx, ly, lw, lh, 20.0, t.panel);
        r.text(lx + 36.0, ly + 10.0, 22.0, true, t.accent, "Input log (SDL scancode / keycode / mapped key)");
        for (n, line) in self.log.iter().enumerate() {
            let l = fit(line, 18.0, false, lw - 72.0);
            r.text(lx + 36.0, ly + 40.0 + n as f32 * 18.0, 16.0, false, t.text, &l);
        }
        r.text(80.0, 1040.0, 22.0, false, t.dim, "Back: home");
        let bar_w = 360.0;
        let bx = 1840.0 - bar_w;
        r.rect(bx, 1046.0, bar_w, 10.0, 5.0, t.panel_hi);
        let pos = ((now * 0.8).fract() as f32) * (bar_w - 80.0);
        r.rect(bx + pos, 1046.0, 80.0, 10.0, 5.0, t.accent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        App::new(SysInfo::default())
    }

    fn tap(a: &mut App, k: Key, t: f64) {
        a.on_key(k, true, false, t);
        a.on_key(k, false, false, t + 0.05);
    }

    #[test]
    fn starts_at_home_and_moves_focus() {
        let mut a = app();
        assert_eq!(a.screen_name(), "home");
        tap(&mut a, Key::Right, 1.0);
        tap(&mut a, Key::Right, 1.1);
        if let Screen::Home(h) = &a.screen {
            assert_eq!(h.focus, 2);
        } else {
            panic!("not home");
        }
    }

    #[test]
    fn opens_the_demo_browser_and_returns_home_with_the_tile_remembered() {
        let mut a = app();
        tap(&mut a, Key::Right, 1.0); // Demo server
        tap(&mut a, Key::Ok, 1.2);
        assert_eq!(a.screen_name(), "browser");
        // Back at the top level of the browser returns home (after the first listing arrived)
        for n in 0..300 {
            a.update(2.0 + n as f64 * 0.016);
            std::thread::sleep(std::time::Duration::from_millis(2));
            if let Screen::Browser(b) = &a.screen {
                if !b.is_loading() {
                    break;
                }
            }
        }
        tap(&mut a, Key::Back, 10.0);
        assert_eq!(a.screen_name(), "home");
        if let Screen::Home(h) = &a.screen {
            assert_eq!(h.focus, 1);
        }
    }

    #[test]
    fn system_back_pops_screens_but_not_the_home_screen() {
        let mut a = app();
        assert!(!a.on_system_back(1.0));
        tap(&mut a, Key::Right, 1.0);
        tap(&mut a, Key::Right, 1.1);
        tap(&mut a, Key::Ok, 1.2); // text test
        assert_eq!(a.screen_name(), "textdemo");
        assert!(a.on_system_back(2.0));
        assert_eq!(a.screen_name(), "home");
        assert!(!a.on_system_back(3.0));
    }

    #[test]
    fn system_back_closes_the_keyboard_before_leaving_the_text_test() {
        let mut a = app();
        tap(&mut a, Key::Right, 1.0);
        tap(&mut a, Key::Right, 1.1);
        tap(&mut a, Key::Ok, 1.2);
        tap(&mut a, Key::Ok, 1.4); // opens the keyboard
        assert!(a.on_system_back(2.0));
        assert_eq!(a.screen_name(), "textdemo");
        assert!(a.on_system_back(3.0));
        assert_eq!(a.screen_name(), "home");
    }

    #[test]
    fn exit_tile_quits() {
        let mut a = app();
        for n in 0..4 {
            tap(&mut a, Key::Right, 1.0 + n as f64 * 0.1);
        }
        tap(&mut a, Key::Ok, 2.0);
        assert!(a.should_quit());
    }

    #[test]
    fn diagnostics_screen_opens_and_closes() {
        let mut a = app();
        for n in 0..3 {
            tap(&mut a, Key::Right, 1.0 + n as f64 * 0.1);
        }
        tap(&mut a, Key::Ok, 2.0);
        assert_eq!(a.screen_name(), "diagnostics");
        tap(&mut a, Key::Back, 3.0);
        assert_eq!(a.screen_name(), "home");
    }

    #[test]
    fn back_at_home_needs_two_presses_within_the_window() {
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
        a.on_key(Key::Right, true, false, 10.5);
        a.on_key(Key::Back, true, false, 11.0);
        assert!(!a.should_quit());
    }

    #[test]
    fn toast_expires() {
        let mut a = app();
        a.on_key(Key::Back, true, false, 5.0);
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
        assert!(a.key_lit(Key::Up));
        a.on_key(Key::Up, false, false, 4.0);
        a.update(4.1);
        assert!(!a.key_lit(Key::Up));
        a.on_key(Key::Up, true, false, 5.0);
        a.on_key(Key::Up, false, false, 5.05);
        a.update(5.1);
        assert!(a.key_lit(Key::Up));
        a.update(5.5);
        assert!(!a.key_lit(Key::Up));
    }

    #[test]
    fn unmapped_keys_do_nothing() {
        let mut a = app();
        a.on_key(Key::Other, true, false, 1.0);
        assert_eq!(a.screen_name(), "home");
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
