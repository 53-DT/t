//! Focus movement in lists and grids, and smooth scrolling.

use crate::input::Key;

/// Moves the focus in a vertical list. Returns the new index (clamped, never wraps).
pub fn list_move(index: usize, count: usize, key: Key, page: usize) -> usize {
    if count == 0 {
        return 0;
    }
    let last = count - 1;
    match key {
        Key::Up => index.saturating_sub(1),
        Key::Down => (index + 1).min(last),
        // Left/Right are used for paging only by callers that ask for it via `page`.
        Key::Left => index.saturating_sub(page),
        Key::Right => (index + page).min(last),
        _ => index.min(last),
    }
}

/// Moves the focus in a grid with `cols` columns. Down from a partial last row lands on the last item.
pub fn grid_move(index: usize, count: usize, cols: usize, key: Key) -> usize {
    if count == 0 || cols == 0 {
        return 0;
    }
    let last = count - 1;
    let index = index.min(last);
    match key {
        Key::Left => {
            if index % cols == 0 {
                index
            } else {
                index - 1
            }
        }
        Key::Right => {
            if index % cols == cols - 1 || index == last {
                index
            } else {
                index + 1
            }
        }
        Key::Up => {
            if index >= cols {
                index - cols
            } else {
                index
            }
        }
        Key::Down => {
            if index + cols <= last {
                index + cols
            } else if index / cols < last / cols {
                last
            } else {
                index
            }
        }
        _ => index,
    }
}

/// Number of rows needed for `count` items in `cols` columns.
pub fn rows_for(count: usize, cols: usize) -> usize {
    if cols == 0 {
        0
    } else {
        (count + cols - 1) / cols
    }
}

/// Animated vertical scroll offset (layout pixels).
#[derive(Clone, Debug)]
pub struct Scroller {
    pub pos: f32,
    pub target: f32,
}

impl Scroller {
    pub fn new() -> Scroller {
        Scroller { pos: 0.0, target: 0.0 }
    }

    /// Scrolls so that the item at `item_top..item_top + item_h` is fully inside a viewport of
    /// height `view_h` showing content of total height `content_h`.
    pub fn ensure_visible(&mut self, item_top: f32, item_h: f32, view_h: f32, content_h: f32) {
        if item_top < self.target {
            self.target = item_top;
        } else if item_top + item_h > self.target + view_h {
            self.target = item_top + item_h - view_h;
        }
        let max = (content_h - view_h).max(0.0);
        self.target = self.target.clamp(0.0, max);
    }

    pub fn jump(&mut self, pos: f32) {
        self.pos = pos;
        self.target = pos;
    }

    /// Exponential approach to the target; `dt` in seconds.
    pub fn update(&mut self, dt: f32) {
        let k = (dt * 14.0).clamp(0.0, 1.0);
        self.pos += (self.target - self.pos) * k;
        if (self.target - self.pos).abs() < 0.5 {
            self.pos = self.target;
        }
    }
}

impl Default for Scroller {
    fn default() -> Self {
        Scroller::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_moves_and_clamps() {
        assert_eq!(list_move(0, 5, Key::Up, 8), 0);
        assert_eq!(list_move(0, 5, Key::Down, 8), 1);
        assert_eq!(list_move(4, 5, Key::Down, 8), 4);
        assert_eq!(list_move(2, 5, Key::Right, 8), 4);
        assert_eq!(list_move(20, 30, Key::Left, 8), 12);
        assert_eq!(list_move(3, 0, Key::Down, 8), 0);
        assert_eq!(list_move(9, 5, Key::Ok, 8), 4);
    }

    #[test]
    fn grid_moves_in_both_axes() {
        // 7 items, 3 columns: rows [0 1 2] [3 4 5] [6]
        assert_eq!(grid_move(0, 7, 3, Key::Right), 1);
        assert_eq!(grid_move(2, 7, 3, Key::Right), 2);
        assert_eq!(grid_move(3, 7, 3, Key::Left), 3);
        assert_eq!(grid_move(4, 7, 3, Key::Left), 3);
        assert_eq!(grid_move(1, 7, 3, Key::Down), 4);
        assert_eq!(grid_move(5, 7, 3, Key::Down), 6); // partial last row -> last item
        assert_eq!(grid_move(6, 7, 3, Key::Down), 6);
        assert_eq!(grid_move(6, 7, 3, Key::Right), 6);
        assert_eq!(grid_move(4, 7, 3, Key::Up), 1);
        assert_eq!(grid_move(1, 7, 3, Key::Up), 1);
        assert_eq!(grid_move(0, 0, 3, Key::Down), 0);
    }

    #[test]
    fn row_count() {
        assert_eq!(rows_for(7, 3), 3);
        assert_eq!(rows_for(6, 3), 2);
        assert_eq!(rows_for(0, 3), 0);
        assert_eq!(rows_for(5, 0), 0);
    }

    #[test]
    fn scroller_keeps_the_focus_visible() {
        let mut s = Scroller::new();
        // 100 rows of 80 px in a 640 px viewport
        s.ensure_visible(0.0, 80.0, 640.0, 8000.0);
        assert_eq!(s.target, 0.0);
        s.ensure_visible(560.0, 80.0, 640.0, 8000.0); // last fully visible row
        assert_eq!(s.target, 0.0);
        s.ensure_visible(640.0, 80.0, 640.0, 8000.0); // first row below the viewport
        assert_eq!(s.target, 80.0);
        s.ensure_visible(0.0, 80.0, 640.0, 8000.0); // back to the top
        assert_eq!(s.target, 0.0);
        s.ensure_visible(7920.0, 80.0, 640.0, 8000.0); // end of the content
        assert_eq!(s.target, 7360.0);
        s.ensure_visible(0.0, 80.0, 640.0, 300.0); // content shorter than the viewport
        assert_eq!(s.target, 0.0);
    }

    #[test]
    fn scroller_converges() {
        let mut s = Scroller::new();
        s.target = 400.0;
        for _ in 0..120 {
            s.update(1.0 / 60.0);
        }
        assert_eq!(s.pos, 400.0);
        s.jump(10.0);
        assert_eq!((s.pos, s.target), (10.0, 10.0));
    }
}
