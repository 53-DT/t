//! A compact implementation of the Unicode Bidirectional Algorithm (UAX #9) for one line of
//! UI text: implicit levels (rules W1-W7, N1-N2, I1-I2), L1 (trailing whitespace) and L2
//! (visual reordering). Explicit embeddings/isolates (X rules) and bracket pairing (N0) are not
//! implemented; those formatting characters are treated as invisible neutrals.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BidiClass {
    L,
    R,
    AL,
    EN,
    ES,
    ET,
    AN,
    CS,
    NSM,
    BN,
    B,
    S,
    WS,
    ON,
}

use BidiClass::*;

/// Bidi class of one character (the subset of the Unicode data that matters for the scripts
/// this app renders; anything unknown is L if alphabetic, otherwise ON).
pub fn class_of(c: char) -> BidiClass {
    let u = c as u32;
    match u {
        0x0A | 0x0D | 0x1C..=0x1E | 0x85 | 0x2029 => B,
        0x09 | 0x0B | 0x1F => S,
        0x0C | 0x20 | 0x1680 | 0x2000..=0x200A | 0x2028 | 0x205F | 0x3000 => WS,
        0x30..=0x39 => EN,
        0x2B | 0x2D | 0x2212 => ES,
        0x23..=0x25 | 0xA2..=0xA5 | 0xB0 | 0xB1 | 0x2030..=0x2034 | 0x20A0..=0x20CF | 0x66A => ET,
        0x2C | 0x2E | 0x2F | 0x3A | 0xA0 | 0x60C | 0x202F | 0x2044 => CS,
        0x660..=0x669 | 0x66B | 0x66C => AN,
        0x6F0..=0x6F9 => EN,
        0x300..=0x36F | 0x64B..=0x65F | 0x670 | 0x6D6..=0x6DC | 0x6DF..=0x6E4 | 0x6E7 | 0x6E8 | 0x6EA..=0x6ED => NSM,
        0xAD | 0x200B..=0x200D | 0x2060 | 0xFEFF | 0x202A..=0x202E | 0x2066..=0x2069 => BN,
        0x200E => L,
        0x200F => R,
        0x590..=0x5FF | 0x7C0..=0x7FF | 0xFB1D..=0xFB4F => R,
        0x600..=0x6FF | 0x700..=0x77F | 0x8A0..=0x8FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF => AL,
        0x21 | 0x22 | 0x26..=0x2A | 0x3B..=0x40 | 0x5B..=0x60 | 0x7B..=0x7E => ON,
        0xA1 | 0xA6..=0xA9 | 0xAB | 0xAC | 0xAE | 0xAF | 0xB4 | 0xB6..=0xB8 | 0xBB..=0xBF | 0xD7 | 0xF7 => ON,
        0xB2 | 0xB3 | 0xB9 => EN,
        0x2010..=0x2027 | 0x2035..=0x205E | 0x2190..=0x2BFF | 0x2E00..=0x2E7F | 0x3001..=0x3004 | 0xFFFD => ON,
        _ => {
            if u < 0x20 {
                BN
            } else if c.is_alphabetic() || c.is_numeric() {
                L
            } else {
                ON
            }
        }
    }
}

/// Paragraph level from the first strong character: 1 for R/AL, else 0.
pub fn para_level_for(classes: &[BidiClass]) -> u8 {
    for c in classes {
        match c {
            L => return 0,
            R | AL => return 1,
            _ => {}
        }
    }
    0
}

fn strong_dir(c: BidiClass, fallback: BidiClass) -> BidiClass {
    match c {
        L => L,
        R | EN | AN => R,
        _ => fallback,
    }
}

/// Resolves the embedding level of every character of a single line.
/// `orig` are the original classes; `para_level` is 0 (LTR) or 1 (RTL).
pub fn resolve_levels(orig: &[BidiClass], para_level: u8) -> Vec<u8> {
    let n = orig.len();
    let mut t: Vec<BidiClass> = orig.to_vec();
    let sos = if para_level == 0 { L } else { R };

    // W1: NSM (and invisible BN) take the class of the previous character.
    let mut prev = sos;
    for i in 0..n {
        if t[i] == NSM || t[i] == BN {
            t[i] = prev;
        }
        prev = t[i];
    }
    // W2: EN after AL becomes AN.
    let mut last_strong = sos;
    for i in 0..n {
        match t[i] {
            L | R | AL => last_strong = t[i],
            EN => {
                if last_strong == AL {
                    t[i] = AN;
                }
            }
            _ => {}
        }
    }
    // W3: AL becomes R.
    for i in 0..n {
        if t[i] == AL {
            t[i] = R;
        }
    }
    // W4: a single separator between two numbers of the same type joins them.
    if n >= 3 {
        for i in 1..n - 1 {
            if t[i] == ES && t[i - 1] == EN && t[i + 1] == EN {
                t[i] = EN;
            } else if t[i] == CS && t[i - 1] == EN && t[i + 1] == EN {
                t[i] = EN;
            } else if t[i] == CS && t[i - 1] == AN && t[i + 1] == AN {
                t[i] = AN;
            }
        }
    }
    // W5: a run of ET next to EN becomes EN.
    let mut i = 0;
    while i < n {
        if t[i] == ET {
            let s = i;
            while i < n && t[i] == ET {
                i += 1;
            }
            let before = s > 0 && t[s - 1] == EN;
            let after = i < n && t[i] == EN;
            if before || after {
                for k in s..i {
                    t[k] = EN;
                }
            }
        } else {
            i += 1;
        }
    }
    // W6: remaining separators and terminators become ON.
    for i in 0..n {
        if t[i] == ES || t[i] == ET || t[i] == CS {
            t[i] = ON;
        }
    }
    // W7: EN after L (strong) becomes L.
    let mut last_strong = sos;
    for i in 0..n {
        match t[i] {
            L | R => last_strong = t[i],
            EN => {
                if last_strong == L {
                    t[i] = L;
                }
            }
            _ => {}
        }
    }
    // N1 / N2: neutral runs take the surrounding direction if both sides agree, else the
    // embedding direction.
    let embed = sos;
    let is_ni = |c: BidiClass| matches!(c, B | S | WS | ON);
    let mut i = 0;
    while i < n {
        if is_ni(t[i]) {
            let s = i;
            while i < n && is_ni(t[i]) {
                i += 1;
            }
            let before = if s == 0 { sos } else { strong_dir(t[s - 1], embed) };
            let after = if i >= n { sos } else { strong_dir(t[i], embed) };
            let d = if before == after { before } else { embed };
            for k in s..i {
                t[k] = d;
            }
        } else {
            i += 1;
        }
    }
    // I1 / I2: levels.
    let mut lv: Vec<u8> = vec![para_level; n];
    for i in 0..n {
        lv[i] = if para_level % 2 == 0 {
            match t[i] {
                R => para_level + 1,
                AN | EN => para_level + 2,
                _ => para_level,
            }
        } else {
            match t[i] {
                L | EN | AN => para_level + 1,
                _ => para_level,
            }
        };
    }
    // L1: separators, and whitespace at the end of the line, go back to the paragraph level.
    for i in 0..n {
        if orig[i] == S || orig[i] == B {
            lv[i] = para_level;
        }
    }
    let mut k = n;
    while k > 0 && matches!(orig[k - 1], WS | S | B | BN) {
        lv[k - 1] = para_level;
        k -= 1;
    }
    lv
}

/// L2: visual order. `result[v]` is the logical index displayed at visual position `v`.
pub fn reorder_visual(levels: &[u8]) -> Vec<usize> {
    let n = levels.len();
    let mut order: Vec<usize> = (0..n).collect();
    if n == 0 {
        return order;
    }
    let max = levels.iter().copied().max().unwrap_or(0);
    let min_odd = match levels.iter().copied().filter(|l| l % 2 == 1).min() {
        Some(m) => m,
        None => return order,
    };
    let mut lvl = max;
    while lvl >= min_odd {
        let mut i = 0;
        while i < n {
            if levels[order[i]] >= lvl {
                let s = i;
                while i < n && levels[order[i]] >= lvl {
                    i += 1;
                }
                order[s..i].reverse();
            } else {
                i += 1;
            }
        }
        lvl -= 1;
    }
    order
}

/// Mirrored counterpart of a bracket-like code point (for characters at an odd level).
pub fn mirror_cp(cp: u32) -> u32 {
    match cp {
        0x28 => 0x29,
        0x29 => 0x28,
        0x3C => 0x3E,
        0x3E => 0x3C,
        0x5B => 0x5D,
        0x5D => 0x5B,
        0x7B => 0x7D,
        0x7D => 0x7B,
        0xAB => 0xBB,
        0xBB => 0xAB,
        0x2039 => 0x203A,
        0x203A => 0x2039,
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn classes(s: &str) -> Vec<BidiClass> {
        s.chars().map(class_of).collect()
    }
    fn visual(s: &str, para: u8) -> String {
        let chars: Vec<char> = s.chars().collect();
        let lv = resolve_levels(&classes(s), para);
        reorder_visual(&lv).into_iter().map(|i| chars[i]).collect()
    }

    #[test]
    fn classes_of_common_characters() {
        assert_eq!(class_of('a'), L);
        assert_eq!(class_of('7'), EN);
        assert_eq!(class_of('\u{0628}'), AL);
        assert_eq!(class_of('\u{0663}'), AN);
        assert_eq!(class_of('\u{06F3}'), EN);
        assert_eq!(class_of(' '), WS);
        assert_eq!(class_of('('), ON);
        assert_eq!(class_of('\u{064E}'), NSM);
        assert_eq!(class_of('.'), CS);
    }

    #[test]
    fn paragraph_level_comes_from_first_strong() {
        assert_eq!(para_level_for(&classes("abc")), 0);
        assert_eq!(para_level_for(&classes("\u{0628}\u{0627}")), 1);
        assert_eq!(para_level_for(&classes("123 \u{0628}")), 1);
        assert_eq!(para_level_for(&classes("123")), 0);
        assert_eq!(para_level_for(&classes("")), 0);
    }

    #[test]
    fn pure_ltr_is_unchanged() {
        assert_eq!(visual("Hello, world 42", 0), "Hello, world 42");
    }

    #[test]
    fn pure_rtl_is_reversed() {
        assert_eq!(visual("\u{0628}\u{0627}\u{0628}", 1), "\u{0628}\u{0627}\u{0628}".chars().rev().collect::<String>());
    }

    #[test]
    fn rtl_text_with_digits_keeps_digits_left_to_right() {
        // Arabic letter, space, "123": the digits stay in order and are displayed to the LEFT.
        let s = "\u{0628} 123";
        assert_eq!(visual(s, 1), "123 \u{0628}");
    }

    #[test]
    fn latin_inside_rtl_paragraph_keeps_its_order() {
        let s = "\u{0628} abc \u{0627}";
        // logical: B ' ' a b c ' ' A  -> visual (left to right): A ' ' a b c ' ' B
        assert_eq!(visual(s, 1), "\u{0627} abc \u{0628}");
    }

    #[test]
    fn rtl_run_inside_ltr_paragraph_is_reversed_in_place() {
        let s = "ab \u{0628}\u{0627} cd";
        assert_eq!(visual(s, 0), "ab \u{0627}\u{0628} cd");
    }

    #[test]
    fn trailing_whitespace_takes_paragraph_level() {
        let lv = resolve_levels(&classes("\u{0628} "), 0);
        assert_eq!(lv, vec![1, 0]);
    }

    #[test]
    fn reorder_levels_example() {
        assert_eq!(reorder_visual(&[0, 0, 1, 1, 0]), vec![0, 1, 3, 2, 4]);
        assert_eq!(reorder_visual(&[0, 0, 0]), vec![0, 1, 2]);
        assert_eq!(reorder_visual(&[]), Vec::<usize>::new());
        assert_eq!(reorder_visual(&[1, 2, 2, 1]), vec![3, 1, 2, 0]);
    }

    #[test]
    fn mirroring() {
        assert_eq!(mirror_cp('(' as u32), ')' as u32);
        assert_eq!(mirror_cp(']' as u32), '[' as u32);
        assert_eq!(mirror_cp('a' as u32), 'a' as u32);
    }
}
