//! The file browser screen: works on any `Backend` (local storage, the fake demo server, and
//! later SMB/FTP/...). List and grid views, sort, filter (on-screen keyboard), hidden files,
//! background loading, file-info dialog, "go up" with the previously open folder re-selected.
//!
//! Navigation model (remote only, no pointer hit-testing):
//! * D-pad moves the focus; Up from the first row/tile moves to the toolbar, Down returns.
//! * OK on a folder opens it, OK on a file shows its info (viewers/playback come later).
//! * List view: Right opens the focused folder, Left goes up. Back / Backspace / the system
//!   "Back" (the window being minimised) / Magic Remote right click all go up one level.

use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

use crate::backend::{self, sort_entries, Backend, Entry, ListResult, SortKey};
use crate::gfx::renderer::Renderer;
use crate::input::Key;
use crate::text::{self, Align};
use crate::ui::dialog::{Dialog, DialogEvent};
use crate::ui::keyboard::{KbEvent, Keyboard};
use crate::ui::nav::{self, Scroller};
use crate::ui::theme::{kind_color, kind_label, theme};

const VIEW_TOP: f32 = 236.0;
const VIEW_H: f32 = 770.0;
const ROW_H: f32 = 82.0;
const GRID_COLS: usize = 5;
const TILE_W: f32 = 336.0;
const TILE_H: f32 = 214.0;
const TILE_GAP: f32 = 20.0;
const TOOLBAR_ITEMS: usize = 6;
const TOAST_SECS: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewMode {
    List,
    Grid,
}

/// What the app should do after a key press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    None,
    /// Back at the top level of this backend: return to the home screen.
    Home,
}

enum Intent {
    Enter,
    Up { from_path: String },
    Refresh { keep: Option<String> },
}

struct Pending {
    id: u64,
    intent: Intent,
    rx: Receiver<ListResult>,
    since: f64,
}

pub struct Browser {
    backend: Arc<dyn Backend>,
    pub path: String,
    raw: Vec<Entry>,
    view: Vec<usize>,
    pub mode: ViewMode,
    pub sort: SortKey,
    pub ascending: bool,
    pub filter: String,
    pub show_hidden: bool,
    toolbar: Option<usize>,
    last_toolbar: usize,
    pub sel: usize,
    scroll: Scroller,
    pending: Option<Pending>,
    next_id: u64,
    loaded: bool,
    error: Option<String>,
    dialog: Option<Dialog>,
    kb: Option<Keyboard>,
    toast: Option<(String, f64)>,
    now: f64,
}

impl Browser {
    pub fn new(backend: Arc<dyn Backend>, now: f64) -> Browser {
        let root = backend.root();
        let mut b = Browser {
            backend,
            path: root.clone(),
            raw: Vec::new(),
            view: Vec::new(),
            mode: ViewMode::List,
            sort: SortKey::Name,
            ascending: true,
            filter: String::new(),
            show_hidden: false,
            toolbar: None,
            last_toolbar: 0,
            sel: 0,
            scroll: Scroller::new(),
            pending: None,
            next_id: 1,
            loaded: false,
            error: None,
            dialog: None,
            kb: None,
            toast: None,
            now,
        };
        b.request(root, Intent::Refresh { keep: None });
        b
    }

    // ---- state queries (also used by tests) ------------------------------------------------

    pub fn is_loading(&self) -> bool {
        self.pending.is_some()
    }
    pub fn item_count(&self) -> usize {
        self.view.len()
    }
    pub fn total_count(&self) -> usize {
        self.raw.len()
    }
    pub fn error_text(&self) -> Option<&str> {
        self.error.as_deref()
    }
    pub fn has_dialog(&self) -> bool {
        self.dialog.is_some()
    }
    pub fn has_keyboard(&self) -> bool {
        self.kb.is_some()
    }
    pub fn toolbar_focus(&self) -> Option<usize> {
        self.toolbar
    }
    pub fn selected_entry(&self) -> Option<&Entry> {
        self.view.get(self.sel).map(|&i| &self.raw[i])
    }
    pub fn selected_name(&self) -> Option<String> {
        self.selected_entry().map(|e| e.name.clone())
    }
    pub fn visible_names(&self) -> Vec<String> {
        self.view.iter().map(|&i| self.raw[i].name.clone()).collect()
    }
    pub fn backend_title(&self) -> String {
        self.backend.title()
    }

    fn cols(&self) -> usize {
        match self.mode {
            ViewMode::List => 1,
            ViewMode::Grid => GRID_COLS,
        }
    }

    fn pitch(&self) -> f32 {
        match self.mode {
            ViewMode::List => ROW_H,
            ViewMode::Grid => TILE_H + TILE_GAP,
        }
    }

    fn content_h(&self) -> f32 {
        nav::rows_for(self.view.len(), self.cols()) as f32 * self.pitch()
    }

    fn ensure_visible(&mut self, jump: bool) {
        if self.view.is_empty() {
            self.scroll.jump(0.0);
            return;
        }
        let row = self.sel / self.cols();
        let top = row as f32 * self.pitch();
        let h = match self.mode {
            ViewMode::List => ROW_H,
            ViewMode::Grid => TILE_H,
        };
        let content = self.content_h();
        self.scroll.ensure_visible(top, h, VIEW_H, content);
        if jump {
            self.scroll.pos = self.scroll.target;
        }
    }

    fn toast(&mut self, msg: &str) {
        self.toast = Some((msg.to_string(), self.now + TOAST_SECS));
    }

    // ---- loading ----------------------------------------------------------------------------

    fn request(&mut self, target: String, intent: Intent) {
        let id = self.next_id;
        self.next_id += 1;
        let rx = backend::spawn_list(self.backend.clone(), id, target);
        self.pending = Some(Pending { id, intent, rx, since: self.now });
    }

    /// Per-frame: polls the background listing and animates the scroll position.
    pub fn update(&mut self, now: f64, dt: f32) {
        self.now = now;
        self.scroll.update(dt);
        let mut result: Option<ListResult> = None;
        let mut lost = false;
        if let Some(p) = &self.pending {
            match p.rx.try_recv() {
                Ok(r) => result = Some(r),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => lost = true,
            }
        }
        if let Some(r) = result {
            if let Some(p) = self.pending.take() {
                if p.id == r.id {
                    self.finish(r, p.intent);
                } else {
                    self.pending = Some(p); // a stale answer; keep waiting for ours
                }
            }
        } else if lost {
            self.pending = None;
            self.fail("The listing task ended unexpectedly".to_string());
        }
        let expired = matches!(&self.toast, Some((_, until)) if now >= *until);
        if expired {
            self.toast = None;
        }
    }

    fn fail(&mut self, msg: String) {
        if !self.loaded {
            self.error = Some(msg.clone());
        }
        self.dialog = Some(Dialog::new("Cannot open this folder", vec![msg], vec!["Close"]));
    }

    fn finish(&mut self, res: ListResult, intent: Intent) {
        match res.result {
            Err(e) => self.fail(e),
            Ok(entries) => {
                let keep: Option<String> = match &intent {
                    Intent::Enter => None,
                    Intent::Refresh { keep } => keep.clone(),
                    Intent::Up { from_path } => entries
                        .iter()
                        .find(|e| self.backend.child(&res.path, &e.name) == *from_path)
                        .map(|e| e.name.clone()),
                };
                if !matches!(intent, Intent::Refresh { .. }) {
                    self.filter.clear();
                }
                self.path = res.path;
                self.raw = entries;
                self.loaded = true;
                self.error = None;
                self.rebuild_view(keep);
            }
        }
    }

    fn rebuild_view(&mut self, keep: Option<String>) {
        sort_entries(&mut self.raw, self.sort, self.ascending);
        let f = self.filter.to_lowercase();
        let show_hidden = self.show_hidden;
        let raw = &self.raw;
        let view: Vec<usize> = (0..raw.len())
            .filter(|&i| {
                let n = &raw[i].name;
                (show_hidden || !n.starts_with('.')) && (f.is_empty() || n.to_lowercase().contains(&f))
            })
            .collect();
        self.view = view;
        let sel = match keep {
            Some(n) => self.view.iter().position(|&i| self.raw[i].name == n),
            None => None,
        };
        self.sel = sel.unwrap_or(0);
        self.scroll.jump(0.0);
        self.ensure_visible(true);
    }

    // ---- actions ----------------------------------------------------------------------------

    fn enter(&mut self, name: &str) {
        let target = self.backend.child(&self.path, name);
        self.request(target, Intent::Enter);
    }

    /// Goes up one level; `Exit::Home` if already at the top.
    fn up(&mut self) -> Exit {
        match self.backend.parent(&self.path) {
            Some(parent) => {
                let from = self.path.clone();
                self.request(parent, Intent::Up { from_path: from });
                Exit::None
            }
            None => Exit::Home,
        }
    }

    fn refresh(&mut self) {
        let keep = self.selected_name();
        let p = self.path.clone();
        self.request(p, Intent::Refresh { keep });
    }

    fn set_filter(&mut self, f: String) {
        self.filter = f;
        self.rebuild_view(None);
        if self.filter.is_empty() {
            self.toast("Filter cleared");
        } else {
            let n = self.view.len();
            self.toast(&format!("{} item(s) match", n));
        }
    }

    fn show_info(&mut self) {
        let e = match self.selected_entry() {
            Some(e) => e.clone(),
            None => return,
        };
        let full = self.backend.child(&self.path, &e.name);
        let mut lines = vec![e.name.clone()];
        lines.push(format!("Type: {}", kind_label(e.kind)));
        lines.push(format!("Size: {} ({} bytes)", backend::format_size(e.size), e.size));
        if let Some(m) = e.modified {
            lines.push(format!("Modified: {} UTC", backend::format_date(m)));
        }
        lines.push(format!("Path: {}", full));
        lines.push("Viewing and playback arrive in later checkpoints.".to_string());
        self.dialog = Some(Dialog::new("File information", lines, vec!["Close"]));
    }

    fn activate(&mut self) {
        if self.pending.is_some() {
            return;
        }
        let e = match self.selected_entry() {
            Some(e) => e.clone(),
            None => return,
        };
        if e.is_dir {
            self.enter(&e.name);
        } else {
            self.show_info();
        }
    }

    fn toolbar_action(&mut self, i: usize) {
        self.last_toolbar = i;
        let keep = self.selected_name();
        match i {
            0 => {
                self.mode = if self.mode == ViewMode::List { ViewMode::Grid } else { ViewMode::List };
                self.rebuild_view(keep);
            }
            1 => {
                self.sort = self.sort.next();
                self.rebuild_view(keep);
            }
            2 => {
                self.ascending = !self.ascending;
                self.rebuild_view(keep);
            }
            3 => {
                self.kb = Some(Keyboard::new("Filter by name", &self.filter));
            }
            4 => {
                self.show_hidden = !self.show_hidden;
                self.rebuild_view(keep);
            }
            _ => self.refresh(),
        }
    }

    /// The system "Back" (webOS minimises the window) or any other Back request.
    /// Closes a dialog/keyboard first, otherwise goes up one level.
    pub fn back(&mut self) -> Exit {
        if self.dialog.is_some() {
            self.dialog = None;
            return Exit::None;
        }
        if self.kb.is_some() {
            self.kb = None;
            return Exit::None;
        }
        if self.pending.is_some() {
            // cancel the wait: the worker's late answer is ignored (its id no longer matches)
            self.pending = None;
            return Exit::None;
        }
        self.up()
    }

    pub fn on_key(&mut self, key: Key, repeat: bool, now: f64) -> Exit {
        self.now = now;
        if let Some(mut d) = self.dialog.take() {
            if d.on_key(key) == DialogEvent::None {
                self.dialog = Some(d);
            }
            return Exit::None;
        }
        if let Some(mut kb) = self.kb.take() {
            match kb.on_key(key) {
                KbEvent::Done(t) => self.set_filter(t),
                KbEvent::Cancel => {}
                _ => self.kb = Some(kb),
            }
            return Exit::None;
        }
        if key == Key::Back || key == Key::Backspace {
            if repeat {
                return Exit::None;
            }
            return self.back();
        }
        if let Key::Char(c) = key {
            if !repeat {
                self.kb = Some(Keyboard::new("Filter by name", &c.to_string()));
            }
            return Exit::None;
        }
        if let Some(t) = self.toolbar {
            match key {
                Key::Left => self.toolbar = Some(t.saturating_sub(1)),
                Key::Right => self.toolbar = Some((t + 1).min(TOOLBAR_ITEMS - 1)),
                Key::Down => self.toolbar = None,
                Key::Ok => {
                    if !repeat {
                        self.toolbar_action(t);
                    }
                }
                _ => {}
            }
            return Exit::None;
        }
        let count = self.view.len();
        let cols = self.cols();
        match key {
            Key::Up => {
                if self.sel < cols {
                    self.toolbar = Some(self.last_toolbar);
                } else if cols == 1 {
                    self.sel = nav::list_move(self.sel, count, key, 1);
                } else {
                    self.sel = nav::grid_move(self.sel, count, cols, key);
                }
            }
            Key::Down => {
                if cols == 1 {
                    self.sel = nav::list_move(self.sel, count, key, 1);
                } else {
                    self.sel = nav::grid_move(self.sel, count, cols, key);
                }
            }
            Key::Left => {
                if cols == 1 {
                    if !repeat {
                        return self.up();
                    }
                } else {
                    self.sel = nav::grid_move(self.sel, count, cols, key);
                }
            }
            Key::Right => {
                if cols == 1 {
                    if !repeat && self.selected_entry().map(|e| e.is_dir).unwrap_or(false) {
                        self.activate();
                    }
                } else {
                    self.sel = nav::grid_move(self.sel, count, cols, key);
                }
            }
            Key::Ok => {
                if !repeat {
                    self.activate();
                }
            }
            _ => {}
        }
        self.ensure_visible(false);
        Exit::None
    }

    // ---- drawing ----------------------------------------------------------------------------

    fn toolbar_label(&self, i: usize) -> String {
        match i {
            0 => format!("View: {}", if self.mode == ViewMode::List { "List" } else { "Grid" }),
            1 => format!("Sort: {}", self.sort.label()),
            2 => format!("Order: {}", if self.ascending { "\u{2191} Asc" } else { "\u{2193} Desc" }),
            3 => {
                if self.filter.is_empty() {
                    "Filter: off".to_string()
                } else {
                    text::truncate(&format!("Filter: {}", self.filter), 26.0, true, 230.0)
                }
            }
            4 => format!("Hidden: {}", if self.show_hidden { "on" } else { "off" }),
            _ => "Refresh".to_string(),
        }
    }

    pub fn draw(&self, r: &mut Renderer, now: f64) {
        let t = theme();
        r.gradient(0.0, 0.0, 1920.0, 1080.0, 0.0, t.bg_top, t.bg_bottom);

        // ---- content (drawn first; the header/toolbar/footer bands cover its overflow) ----
        if self.view.is_empty() {
            let msg = if let Some(e) = &self.error {
                format!("Could not load: {}", e)
            } else if self.pending.is_some() && !self.loaded {
                "Loading\u{2026}".to_string()
            } else if !self.loaded {
                "Nothing loaded".to_string()
            } else if self.raw.is_empty() {
                "This folder is empty".to_string()
            } else {
                "No items match the filter / hidden-files setting".to_string()
            };
            let col = if self.error.is_some() { t.red } else { t.dim };
            r.text_aligned(160.0, VIEW_TOP + 300.0, 1600.0, 36.0, true, col, &msg, Align::Center);
        } else {
            match self.mode {
                ViewMode::List => self.draw_list(r),
                ViewMode::Grid => self.draw_grid(r),
            }
        }

        // ---- bands ----
        r.rect(0.0, 0.0, 1920.0, VIEW_TOP - 6.0, 0.0, t.bg_top);
        r.rect(0.0, VIEW_TOP + VIEW_H, 1920.0, 1080.0 - VIEW_TOP - VIEW_H, 0.0, t.bg_bottom);

        // header
        r.text_aligned(80.0, 28.0, 1100.0, 40.0, true, t.text, &self.backend.title(), Align::Left);
        let shown_path = if self.path.is_empty() { "Locations".to_string() } else { self.path.clone() };
        let p = text::truncate(&shown_path, 28.0, false, 1300.0);
        r.text_aligned(80.0, 84.0, 1300.0, 28.0, false, t.accent, &p, Align::Start);
        let count_text = if self.filter.is_empty() && self.view.len() == self.raw.len() {
            format!("{} items", self.raw.len())
        } else {
            format!("{} of {} items", self.view.len(), self.raw.len())
        };
        r.text_aligned(1300.0, 34.0, 540.0, 28.0, false, t.dim, &count_text, Align::Right);
        if self.pending.is_some() {
            let dots = ".".repeat(1 + ((now * 3.0) as usize) % 3);
            let secs = self.pending.as_ref().map(|p| now - p.since).unwrap_or(0.0);
            let label = format!("Loading{} {:.0}s", dots, secs);
            r.text_aligned(1300.0, 76.0, 540.0, 26.0, true, t.amber, &label, Align::Right);
        }

        // toolbar
        let item_w = 270.0;
        let gap = 16.0;
        for i in 0..TOOLBAR_ITEMS {
            let x = 80.0 + i as f32 * (item_w + gap);
            let focused = self.toolbar == Some(i);
            if focused {
                r.rect(x - 4.0, 148.0 - 4.0, item_w + 8.0, 66.0 + 8.0, 20.0, t.accent);
            }
            r.rect(x, 148.0, item_w, 66.0, 16.0, if focused { t.panel_focus } else { t.panel });
            r.text_aligned(x + 10.0, 148.0 + 18.0, item_w - 20.0, 26.0, true, t.text, &self.toolbar_label(i), Align::Center);
        }

        // footer
        let hint = "D-pad: move   OK: open / select   Back: up one level   Left/Right (list): up / open";
        r.text_aligned(80.0, 1030.0, 1300.0, 22.0, false, t.dim, hint, Align::Left);
        if !self.view.is_empty() {
            let pos = format!("{} / {}", self.sel + 1, self.view.len());
            r.text_aligned(1500.0, 1030.0, 340.0, 24.0, true, t.dim, &pos, Align::Right);
        }

        // scroll bar
        let content = self.content_h();
        if content > VIEW_H {
            let track_h = VIEW_H - 20.0;
            let bar_h = (VIEW_H / content * track_h).max(40.0);
            let max_scroll = content - VIEW_H;
            let y = VIEW_TOP + 10.0 + (self.scroll.pos / max_scroll).clamp(0.0, 1.0) * (track_h - bar_h);
            r.rect(1868.0, VIEW_TOP + 10.0, 8.0, track_h, 4.0, t.panel);
            r.rect(1868.0, y, 8.0, bar_h, 4.0, t.accent);
        }

        // toast
        if let Some((msg, until)) = &self.toast {
            if now < *until {
                let w = text::width(msg, 28.0, true) + 80.0;
                let x = (1920.0 - w) / 2.0;
                r.rect(x, 940.0, w, 64.0, 32.0, rgb_toast());
                r.text(x + 40.0, 954.0, 28.0, true, t.text, msg);
            }
        }

        if let Some(d) = &self.dialog {
            d.draw(r);
        }
        if let Some(k) = &self.kb {
            k.draw(r, now);
        }
    }

    fn draw_list(&self, r: &mut Renderer) {
        let t = theme();
        let first = (self.scroll.pos / ROW_H).floor().max(0.0) as usize;
        let last = (((self.scroll.pos + VIEW_H) / ROW_H).ceil() as usize + 1).min(self.view.len());
        for i in first..last {
            let e = &self.raw[self.view[i]];
            let y = VIEW_TOP + i as f32 * ROW_H - self.scroll.pos;
            let focused = i == self.sel && self.toolbar.is_none();
            if focused {
                r.rect(76.0, y - 2.0, 1768.0, ROW_H - 4.0, 18.0, t.accent);
                r.rect(80.0, y + 2.0, 1760.0, ROW_H - 12.0, 15.0, t.panel_focus);
            } else if i % 2 == 0 {
                r.rect(80.0, y + 2.0, 1760.0, ROW_H - 12.0, 15.0, t.panel);
            }
            let kc = kind_color(e.kind);
            r.rect(100.0, y + 8.0, 70.0, ROW_H - 28.0, 10.0, kc);
            r.text_aligned(100.0, y + 18.0, 70.0, 20.0, true, t.on_accent, kind_label(e.kind), Align::Center);
            let name = text::truncate(&e.name, 30.0, false, 1040.0);
            r.text_aligned(190.0, y + 16.0, 1050.0, 30.0, false, t.text, &name, Align::Start);
            let size = if e.is_dir { "Folder".to_string() } else { backend::format_size(e.size) };
            r.text_aligned(1260.0, y + 19.0, 190.0, 26.0, false, t.dim, &size, Align::Right);
            if let Some(m) = e.modified {
                r.text_aligned(1480.0, y + 19.0, 330.0, 26.0, false, t.dim, &backend::format_date(m), Align::Right);
            }
        }
    }

    fn draw_grid(&self, r: &mut Renderer) {
        let t = theme();
        let pitch = TILE_H + TILE_GAP;
        let first_row = (self.scroll.pos / pitch).floor().max(0.0) as usize;
        let last_row = ((self.scroll.pos + VIEW_H) / pitch).ceil() as usize + 1;
        let first = first_row * GRID_COLS;
        let last = (last_row * GRID_COLS).min(self.view.len());
        for i in first..last {
            let e = &self.raw[self.view[i]];
            let col = i % GRID_COLS;
            let row = i / GRID_COLS;
            let x = 80.0 + col as f32 * (TILE_W + TILE_GAP);
            let y = VIEW_TOP + row as f32 * pitch - self.scroll.pos;
            let focused = i == self.sel && self.toolbar.is_none();
            if focused {
                r.rect(x - 5.0, y - 5.0, TILE_W + 10.0, TILE_H + 10.0, 22.0, t.accent);
            }
            r.rect(x, y, TILE_W, TILE_H, 18.0, if focused { t.panel_focus } else { t.panel });
            r.rect(x + TILE_W / 2.0 - 50.0, y + 16.0, 100.0, 84.0, 14.0, kind_color(e.kind));
            r.text_aligned(x + TILE_W / 2.0 - 50.0, y + 44.0, 100.0, 26.0, true, t.on_accent, kind_label(e.kind), Align::Center);
            let lines = text::wrap(&e.name, 23.0, false, TILE_W - 28.0, 2);
            for (li, l) in lines.iter().enumerate() {
                r.text_aligned(x + 14.0, y + 112.0 + li as f32 * 28.0, TILE_W - 28.0, 23.0, false, t.text, l, Align::Center);
            }
            let sub = if e.is_dir { "Folder".to_string() } else { backend::format_size(e.size) };
            r.text_aligned(x + 14.0, y + TILE_H - 36.0, TILE_W - 28.0, 20.0, false, t.dim, &sub, Align::Center);
        }
    }
}

fn rgb_toast() -> crate::gfx::renderer::Color {
    crate::gfx::renderer::rgb(0x15402c, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::fake::{self, FakeBackend};
    use crate::backend::local::LocalBackend;

    fn fake_browser() -> Browser {
        Browser::new(Arc::new(FakeBackend::instant()), 0.0)
    }

    /// Runs the frame loop until the pending listing arrives.
    fn settle(b: &mut Browser) {
        let mut t = b.now;
        for _ in 0..2000 {
            t += 0.016;
            b.update(t, 0.016);
            if !b.is_loading() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("listing did not finish");
    }

    fn press(b: &mut Browser, key: Key) -> Exit {
        let now = b.now + 0.1;
        let e = b.on_key(key, false, now);
        settle(b);
        e
    }

    fn goto(b: &mut Browser, name: &str) {
        let idx = b.visible_names().iter().position(|n| n == name).unwrap_or_else(|| panic!("no entry {}", name));
        b.sel = idx;
        press(b, Key::Ok);
    }

    #[test]
    fn loads_the_root_in_the_background() {
        let mut b = fake_browser();
        assert!(b.is_loading());
        settle(&mut b);
        assert!(b.error_text().is_none());
        assert_eq!(b.path, "/");
        // hidden file is not shown; everything else is
        let names = b.visible_names();
        assert!(!names.iter().any(|n| n.starts_with('.')));
        assert_eq!(b.item_count() + 1, b.total_count());
        // folders first, sorted naturally
        assert!(b.selected_entry().unwrap().is_dir);
        assert_eq!(names[0], fake::BIG_FOLDER);
    }

    #[test]
    fn enter_a_folder_and_go_back_with_the_folder_reselected() {
        let mut b = fake_browser();
        settle(&mut b);
        goto(&mut b, "Movies");
        assert_eq!(b.path, "/Movies");
        assert!(b.visible_names().contains(&"Sintel (2010).mp4".to_string()));
        assert_eq!(press(&mut b, Key::Back), Exit::None);
        assert_eq!(b.path, "/");
        assert_eq!(b.selected_name().as_deref(), Some("Movies"));
    }

    #[test]
    fn back_at_the_top_returns_home() {
        let mut b = fake_browser();
        settle(&mut b);
        assert_eq!(press(&mut b, Key::Back), Exit::Home);
        assert_eq!(b.back(), Exit::Home);
    }

    #[test]
    fn list_view_left_goes_up_and_right_opens_folders() {
        let mut b = fake_browser();
        settle(&mut b);
        b.sel = b.visible_names().iter().position(|n| n == "Music").unwrap();
        press(&mut b, Key::Right);
        assert_eq!(b.path, "/Music");
        press(&mut b, Key::Left);
        assert_eq!(b.path, "/");
        assert_eq!(b.selected_name().as_deref(), Some("Music"));
    }

    #[test]
    fn broken_folder_shows_an_error_dialog_and_stays_put() {
        let mut b = fake_browser();
        settle(&mut b);
        goto(&mut b, fake::BROKEN_FOLDER);
        assert_eq!(b.path, "/");
        assert!(b.has_dialog());
        assert_eq!(b.error_text(), None); // the previous listing is still shown
        press(&mut b, Key::Ok); // Close
        assert!(!b.has_dialog());
    }

    #[test]
    fn info_dialog_for_files() {
        let mut b = fake_browser();
        settle(&mut b);
        goto(&mut b, "readme.txt");
        assert!(b.has_dialog());
        assert_eq!(press(&mut b, Key::Back), Exit::None);
        assert!(!b.has_dialog());
        assert_eq!(b.path, "/");
    }

    #[test]
    fn sort_order_and_selection_follow() {
        let mut b = fake_browser();
        settle(&mut b);
        goto(&mut b, "Movies");
        b.sel = b.visible_names().iter().position(|n| n == "Tears of Steel.mkv").unwrap();
        // toolbar: Up from row 0 focuses it; here jump straight in
        b.toolbar = Some(1);
        press(&mut b, Key::Ok); // sort by size
        assert_eq!(b.sort, SortKey::Size);
        assert_eq!(b.selected_name().as_deref(), Some("Tears of Steel.mkv"));
        // files after the folder, ascending by size: the .srt (96 KB) is the first file
        assert_eq!(b.visible_names()[1], "Sintel (2010).srt");
        b.toolbar = Some(2);
        press(&mut b, Key::Ok); // descending
        assert!(!b.ascending);
        assert_eq!(b.visible_names()[0], "Subtitles");
        assert_eq!(b.visible_names()[1], "Episode S01E10.mkv"); // 1410 MB is the largest
    }

    #[test]
    fn filter_through_the_keyboard() {
        let mut b = fake_browser();
        settle(&mut b);
        goto(&mut b, "Movies");
        b.toolbar = Some(3);
        press(&mut b, Key::Ok);
        assert!(b.has_keyboard());
        for c in "epis".chars() {
            press(&mut b, Key::Char(c));
        }
        // focus the Done key (bottom row, last) and press OK
        {
            let kb = b.kb.as_mut().unwrap();
            kb.row = 4;
            kb.col = 6;
        }
        press(&mut b, Key::Ok);
        assert!(!b.has_keyboard());
        assert_eq!(b.filter, "epis");
        assert_eq!(b.item_count(), 3);
        // leaving the folder clears the filter
        b.toolbar = None;
        press(&mut b, Key::Back);
        assert_eq!(b.filter, "");
    }

    #[test]
    fn typing_a_character_opens_the_filter_keyboard() {
        let mut b = fake_browser();
        settle(&mut b);
        press(&mut b, Key::Char('m'));
        assert!(b.has_keyboard());
        assert_eq!(b.kb.as_ref().unwrap().text, "m");
        press(&mut b, Key::Back);
        assert!(!b.has_keyboard());
    }

    #[test]
    fn hidden_files_toggle() {
        let mut b = fake_browser();
        settle(&mut b);
        let before = b.item_count();
        b.toolbar = Some(4);
        press(&mut b, Key::Ok);
        assert!(b.show_hidden);
        assert_eq!(b.item_count(), before + 1);
    }

    #[test]
    fn grid_mode_navigation_and_view_toggle_keep_the_selection() {
        let mut b = fake_browser();
        settle(&mut b);
        goto(&mut b, "Photos");
        b.sel = b.visible_names().iter().position(|n| n == "IMG_0007.jpg").unwrap();
        b.toolbar = Some(0);
        press(&mut b, Key::Ok);
        assert_eq!(b.mode, ViewMode::Grid);
        assert_eq!(b.selected_name().as_deref(), Some("IMG_0007.jpg"));
        let before = b.sel;
        // The view toggle keeps toolbar focus. First Down returns focus to the
        // content area; the next Down moves one grid row.
        press(&mut b, Key::Down);
        assert_eq!(b.toolbar_focus(), None);
        assert_eq!(b.sel, before);
        press(&mut b, Key::Down);
        assert_eq!(b.sel, before + GRID_COLS);
        press(&mut b, Key::Right);
        assert_eq!(b.sel, before + GRID_COLS + 1);
        press(&mut b, Key::Up);
        press(&mut b, Key::Up);
        assert_eq!(b.sel, before + 1 - GRID_COLS);
    }

    #[test]
    fn up_from_the_first_row_focuses_the_toolbar_and_down_returns() {
        let mut b = fake_browser();
        settle(&mut b);
        b.sel = 0;
        press(&mut b, Key::Up);
        assert_eq!(b.toolbar_focus(), Some(0));
        press(&mut b, Key::Right);
        press(&mut b, Key::Right);
        assert_eq!(b.toolbar_focus(), Some(2));
        press(&mut b, Key::Down);
        assert_eq!(b.toolbar_focus(), None);
    }

    #[test]
    fn big_folder_scrolls_and_keeps_the_selection_visible() {
        let mut b = fake_browser();
        settle(&mut b);
        goto(&mut b, fake::BIG_FOLDER);
        assert_eq!(b.item_count(), fake::BIG_COUNT);
        for _ in 0..100 {
            b.on_key(Key::Down, true, b.now + 0.01);
        }
        assert_eq!(b.sel, 100);
        let top = b.sel as f32 * ROW_H;
        assert!(b.scroll.target <= top && top + ROW_H <= b.scroll.target + VIEW_H);
        b.sel = fake::BIG_COUNT - 1;
        b.ensure_visible(true);
        assert_eq!(b.scroll.pos, fake::BIG_COUNT as f32 * ROW_H - VIEW_H);
    }

    #[test]
    fn system_back_cancels_a_pending_load_first() {
        let mut b = Browser::new(Arc::new(FakeBackend::new()), 0.0);
        settle(&mut b);
        // the slow folder takes 2 s: start it, then press back while it is loading
        let idx = b.visible_names().iter().position(|n| n == fake::SLOW_FOLDER).unwrap();
        b.sel = idx;
        b.on_key(Key::Ok, false, 1.0);
        assert!(b.is_loading());
        assert_eq!(b.back(), Exit::None);
        assert!(!b.is_loading());
        assert_eq!(b.path, "/");
    }

    #[test]
    fn local_backend_top_level_and_navigation() {
        let mut b = Browser::new(Arc::new(LocalBackend::with_candidates(vec!["/tmp".to_string()])), 0.0);
        settle(&mut b);
        assert_eq!(b.path, "");
        assert_eq!(b.visible_names(), vec!["/".to_string(), "/tmp".to_string()]);
        goto(&mut b, "/tmp");
        assert_eq!(b.path, "/tmp");
        assert_eq!(press(&mut b, Key::Back), Exit::None);
        assert_eq!(b.path, "");
        assert_eq!(b.selected_name().as_deref(), Some("/tmp"));
        assert_eq!(press(&mut b, Key::Back), Exit::Home);
    }
}
