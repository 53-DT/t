//! Single-line text shaping: bidi + Arabic forms + atlas glyph lookup, with caches.
//! All widths here are in atlas pixels (font size 40); callers scale by `size / FONT_SIZE`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use super::{arabic, bidi};
use crate::gfx::font::{font, FONT_SIZE};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    /// Direction of the first strong character.
    Auto,
    Ltr,
    Rtl,
}

/// Horizontal alignment inside a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    /// Left for left-to-right text, right for right-to-left text.
    Start,
    Left,
    Center,
    Right,
}

/// One drawable glyph (atlas rectangle + placement relative to the line origin).
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedGlyph {
    pub pen: f32,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub bx: i16,
    pub by: i16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shaped {
    pub glyphs: Vec<PlacedGlyph>,
    /// Total advance in atlas pixels.
    pub width: f32,
    /// True if the paragraph direction is right-to-left.
    pub rtl: bool,
}

fn is_mark(cp: u32) -> bool {
    matches!(cp, 0x300..=0x36F | 0x64B..=0x65F | 0x670 | 0x6D6..=0x6DC | 0x6DF..=0x6E4 | 0x6E7 | 0x6E8 | 0x6EA..=0x6ED)
}

fn is_arabic_mark(cp: u32) -> bool {
    matches!(cp, 0x64B..=0x65F | 0x670 | 0x6D6..=0x6DC | 0x6DF..=0x6E4 | 0x6E7 | 0x6E8 | 0x6EA..=0x6ED)
}

fn is_invisible(cp: u32) -> bool {
    matches!(cp, 0xAD | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060 | 0x2066..=0x2069 | 0xFEFF)
}

/// Shapes without using the cache.
pub fn shape_uncached(text: &str, bold: bool, dir: Dir) -> Shaped {
    let f = font();
    let chars: Vec<char> = text
        .chars()
        .map(|c| if c == '\n' || c == '\r' || c == '\t' { ' ' } else { c })
        .collect();
    if chars.is_empty() {
        return Shaped { glyphs: Vec::new(), width: 0.0, rtl: false };
    }
    let classes: Vec<bidi::BidiClass> = chars.iter().map(|c| bidi::class_of(*c)).collect();
    let para: u8 = match dir {
        Dir::Ltr => 0,
        Dir::Rtl => 1,
        Dir::Auto => bidi::para_level_for(&classes),
    };
    let levels = bidi::resolve_levels(&classes, para);
    let shaped = arabic::shape(&chars);
    let logical: Vec<(u32, u8)> = shaped.iter().map(|e| (e.0, levels[e.1])).collect();
    let lv: Vec<u8> = logical.iter().map(|e| e.1).collect();
    let order = bidi::reorder_visual(&lv);
    let mut seq: Vec<(u32, u8)> = order.iter().map(|&i| logical[i]).collect();
    for it in seq.iter_mut() {
        if it.1 % 2 == 1 {
            it.0 = bidi::mirror_cp(it.0);
        }
    }
    // In right-to-left runs reordering puts a combining mark in front of its base; move it behind
    // (marks have zero advance and are drawn over the preceding glyph).
    let mut i = 0;
    while i < seq.len() {
        if is_mark(seq[i].0) && seq[i].1 % 2 == 1 {
            let mut j = i;
            while j < seq.len() && is_mark(seq[j].0) && seq[j].1 % 2 == 1 {
                j += 1;
            }
            if j < seq.len() {
                seq[i..=j].rotate_right(1);
                i = j + 1;
            } else {
                i = j;
            }
        } else {
            i += 1;
        }
    }
    let mut pen = 0.0f32;
    let mut glyphs: Vec<PlacedGlyph> = Vec::with_capacity(seq.len());
    // The most recent base (non-mark) glyph: Arabic marks are centred over it (the font's
    // Arabic marks carry no positioning of their own and there is no GPOS support).
    let mut base_pen = 0.0f32;
    let mut base_adv = 0.0f32;
    let mut have_base = false;
    for (cp, _) in seq {
        if is_invisible(cp) {
            continue;
        }
        if let Some(g) = f.resolve(cp, bold) {
            if is_arabic_mark(cp) && have_base && g.w > 0 {
                let p = base_pen + base_adv / 2.0 - (g.bx as f32 + g.w as f32 / 2.0);
                glyphs.push(PlacedGlyph { pen: p, x: g.x, y: g.y, w: g.w, h: g.h, bx: g.bx, by: g.by });
                continue;
            }
            if g.w > 0 {
                glyphs.push(PlacedGlyph { pen, x: g.x, y: g.y, w: g.w, h: g.h, bx: g.bx, by: g.by });
            }
            if !is_mark(cp) {
                base_pen = pen;
                base_adv = g.adv;
                have_base = true;
            }
            pen += g.adv;
        }
    }
    Shaped { glyphs, width: pen, rtl: para == 1 }
}

type ShapeKey = (String, bool, u8);
type TruncKey = (String, u32, bool, u32);

thread_local! {
    static SHAPE_CACHE: RefCell<HashMap<ShapeKey, Rc<Shaped>>> = RefCell::new(HashMap::new());
    static TRUNC_CACHE: RefCell<HashMap<TruncKey, String>> = RefCell::new(HashMap::new());
}

/// Shapes with a per-thread cache (the UI thread draws the same strings every frame).
pub fn shape(text: &str, bold: bool, dir: Dir) -> Rc<Shaped> {
    let key: ShapeKey = (text.to_string(), bold, dir as u8);
    SHAPE_CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if let Some(s) = c.get(&key) {
            return s.clone();
        }
        if c.len() > 4096 {
            c.clear();
        }
        let s = Rc::new(shape_uncached(text, bold, dir));
        c.insert(key, s.clone());
        s
    })
}

/// Width of `text` in layout pixels at font size `size`.
pub fn width(text: &str, size: f32, bold: bool) -> f32 {
    shape(text, bold, Dir::Auto).width * size / FONT_SIZE
}

/// True if the text's first strong character is right-to-left.
pub fn is_rtl(text: &str) -> bool {
    let classes: Vec<bidi::BidiClass> = text.chars().map(bidi::class_of).collect();
    bidi::para_level_for(&classes) == 1
}

fn collect(chars: &[char]) -> String {
    chars.iter().collect()
}

/// Shortens `text` with an ellipsis so that it fits in `max_w` layout pixels. For right-to-left
/// text the ellipsis ends up at the visual left, because the logical end is cut.
pub fn truncate(text: &str, size: f32, bold: bool, max_w: f32) -> String {
    let key: TruncKey = (text.to_string(), size.to_bits(), bold, max_w.to_bits());
    let cached = TRUNC_CACHE.with(|c| c.borrow().get(&key).cloned());
    if let Some(s) = cached {
        return s;
    }
    let result = truncate_uncached(text, size, bold, max_w);
    TRUNC_CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > 2048 {
            c.clear();
        }
        c.insert(key, result.clone());
    });
    result
}

fn truncate_uncached(text: &str, size: f32, bold: bool, max_w: f32) -> String {
    if width(text, size, bold) <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let t = format!("{}\u{2026}", collect(&chars[..mid]));
        if width(&t, size, bold) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    format!("{}\u{2026}", collect(&chars[..lo]))
}

/// Greedy word wrap into at most `max_lines` lines (the last one is cut with an ellipsis when
/// the text does not fit). Over-long words are split by characters.
pub fn wrap(text: &str, size: f32, bold: bool, max_w: f32, max_lines: usize) -> Vec<String> {
    let max_lines = max_lines.max(1);
    let mut lines: Vec<String> = Vec::new();
    for para in text.split('\n') {
        let mut cur = String::new();
        for word in para.split(' ') {
            let cand = if cur.is_empty() { word.to_string() } else { format!("{} {}", cur, word) };
            if cur.is_empty() || width(&cand, size, bold) <= max_w {
                cur = cand;
                // hard-break a single word that is wider than the box
                while width(&cur, size, bold) > max_w && cur.chars().count() > 1 {
                    let chars: Vec<char> = cur.chars().collect();
                    let mut k = chars.len() - 1;
                    while k > 1 && width(&collect(&chars[..k]), size, bold) > max_w {
                        k -= 1;
                    }
                    lines.push(collect(&chars[..k]));
                    cur = collect(&chars[k..]);
                }
            } else {
                lines.push(std::mem::take(&mut cur));
                cur = word.to_string();
            }
        }
        lines.push(cur);
    }
    if lines.len() > max_lines {
        lines.truncate(max_lines);
        let last = format!("{}\u{2026}", lines[max_lines - 1].trim_end());
        lines[max_lines - 1] = truncate(&last, size, bold, max_w);
    }
    lines
}

/// X offset of a run of `text_w` pixels inside a box starting at `x` with width `box_w`.
pub fn align_x(x: f32, box_w: f32, text_w: f32, align: Align, rtl: bool) -> f32 {
    let a = match align {
        Align::Start => {
            if rtl {
                Align::Right
            } else {
                Align::Left
            }
        }
        other => other,
    };
    match a {
        Align::Center => x + (box_w - text_w) / 2.0,
        Align::Right => x + box_w - text_w,
        _ => x,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latin_text_has_width_and_glyphs() {
        let s = shape_uncached("Hello", false, Dir::Auto);
        assert_eq!(s.glyphs.len(), 5);
        assert!(s.width > 80.0 && !s.rtl);
        assert!(s.glyphs.windows(2).all(|w| w[1].pen > w[0].pen));
    }

    #[test]
    fn spaces_advance_but_draw_nothing() {
        let a = shape_uncached("a b", false, Dir::Auto);
        assert_eq!(a.glyphs.len(), 2);
        assert!(a.width > shape_uncached("ab", false, Dir::Auto).width);
    }

    #[test]
    fn empty_text() {
        let s = shape_uncached("", false, Dir::Auto);
        assert!(s.glyphs.is_empty() && s.width == 0.0);
    }

    #[test]
    fn arabic_is_rtl_and_uses_presentation_forms() {
        // "beh beh" joined: 2 glyphs, direction right-to-left
        let s = shape_uncached("\u{0628}\u{0628}", false, Dir::Auto);
        assert!(s.rtl);
        assert_eq!(s.glyphs.len(), 2);
        // visual order is reversed: the first drawn glyph is the final form (FE90)
        let f = font();
        let fin = f.resolve(0xFE90, false).unwrap();
        assert_eq!((s.glyphs[0].x, s.glyphs[0].y), (fin.x, fin.y));
    }

    #[test]
    fn lam_alef_is_one_glyph() {
        let s = shape_uncached("\u{0644}\u{0627}", false, Dir::Auto);
        assert_eq!(s.glyphs.len(), 1);
    }

    #[test]
    fn arabic_mark_is_centred_over_its_base_and_adds_no_width() {
        let plain = shape_uncached("\u{0628}", false, Dir::Auto);
        let marked = shape_uncached("\u{0628}\u{064E}", false, Dir::Auto);
        assert_eq!(plain.width, marked.width);
        assert_eq!(marked.glyphs.len(), 2);
        let base = &marked.glyphs[0];
        let mark = &marked.glyphs[1];
        let mark_centre = mark.pen + mark.bx as f32 + mark.w as f32 / 2.0;
        assert!(mark_centre > 0.0 && mark_centre < plain.width, "mark centre {} width {}", mark_centre, plain.width);
        assert_eq!(base.pen, 0.0);
    }

    #[test]
    fn invisible_characters_take_no_space() {
        let a = shape_uncached("ab", false, Dir::Auto);
        let b = shape_uncached("a\u{200B}b", false, Dir::Auto);
        assert_eq!(a.width, b.width);
    }

    #[test]
    fn unknown_script_uses_replacement_glyph() {
        let s = shape_uncached("\u{4E2D}", false, Dir::Auto);
        assert_eq!(s.glyphs.len(), 1);
    }

    #[test]
    fn width_scales_with_size_and_bold_is_wider() {
        let a = width("NetFiles", 20.0, false);
        let b = width("NetFiles", 40.0, false);
        assert!((b - 2.0 * a).abs() < 0.01);
        assert!(width("NetFiles", 20.0, true) > a);
        assert_eq!(width("", 20.0, false), 0.0);
    }

    #[test]
    fn cache_returns_the_same_result() {
        let a = shape("cached text", false, Dir::Auto);
        let b = shape("cached text", false, Dir::Auto);
        assert!(Rc::ptr_eq(&a, &b));
        let c = shape("cached text", true, Dir::Auto);
        assert!(!Rc::ptr_eq(&a, &c));
    }

    #[test]
    fn truncate_fits_and_marks_the_cut() {
        let long = "A-very-long-file-name-that-cannot-fit-in-this-box.mkv";
        let t = truncate(long, 26.0, false, 300.0);
        assert!(t.ends_with('\u{2026}'));
        assert!(width(&t, 26.0, false) <= 300.0);
        assert_eq!(truncate("short", 26.0, false, 300.0), "short");
        // zero width still terminates
        let z = truncate(long, 26.0, false, 0.0);
        assert!(z.ends_with('\u{2026}'));
    }

    #[test]
    fn wrap_breaks_on_spaces_and_limits_lines() {
        let text = "one two three four five six seven eight nine ten eleven twelve";
        let lines = wrap(text, 26.0, false, 260.0, 10);
        assert!(lines.len() > 2);
        for l in &lines {
            assert!(width(l, 26.0, false) <= 260.0 + 0.01, "line too wide: {}", l);
        }
        let limited = wrap(text, 26.0, false, 260.0, 2);
        assert_eq!(limited.len(), 2);
        assert!(limited[1].ends_with('\u{2026}'));
        assert_eq!(wrap("a\nb", 26.0, false, 500.0, 5), vec!["a".to_string(), "b".to_string()]);
    }

    #[test]
    fn wrap_splits_overlong_words() {
        let lines = wrap("Supercalifragilisticexpialidocious", 26.0, false, 150.0, 10);
        assert!(lines.len() > 1);
        for l in &lines {
            assert!(width(l, 26.0, false) <= 150.0 + 0.01);
        }
    }

    #[test]
    fn alignment() {
        assert_eq!(align_x(100.0, 400.0, 100.0, Align::Left, false), 100.0);
        assert_eq!(align_x(100.0, 400.0, 100.0, Align::Right, false), 400.0);
        assert_eq!(align_x(100.0, 400.0, 100.0, Align::Center, false), 250.0);
        assert_eq!(align_x(100.0, 400.0, 100.0, Align::Start, true), 400.0);
        assert_eq!(align_x(100.0, 400.0, 100.0, Align::Start, false), 100.0);
    }

    #[test]
    fn rtl_detection() {
        assert!(is_rtl("\u{0628}abc"));
        assert!(!is_rtl("abc\u{0628}"));
    }
}
