//! Arabic / Persian contextual shaping: letters are replaced by their isolated / final /
//! initial / medial presentation forms (the font has those glyphs) and lam+alef is merged into
//! its ligature. The tables are generated from Unicode data by tools/gen-font-atlas.py.

use super::arabic_tables::{FORMS, LAM_ALEF};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    /// Does not connect to anything (also every non-Arabic character).
    None,
    /// Connects to the previous letter only (alef, dal, reh, waw ...).
    Right,
    /// Connects on both sides.
    Dual,
    /// Combining marks: skipped when looking for neighbours.
    Transparent,
}

pub fn is_mark(c: char) -> bool {
    matches!(c as u32, 0x64B..=0x65F | 0x670 | 0x6D6..=0x6DC | 0x6DF..=0x6E4 | 0x6E7 | 0x6E8 | 0x6EA..=0x6ED)
}

/// `(base, isolated, final, initial, medial)` for a letter that has contextual forms.
pub fn forms_of(c: char) -> Option<(u32, u32, u32, u32, u32)> {
    match FORMS.binary_search_by_key(&(c as u32), |e| e.0) {
        Ok(i) => Some(FORMS[i]),
        Err(_) => None,
    }
}

pub fn join_type(c: char) -> Join {
    if is_mark(c) {
        return Join::Transparent;
    }
    if c as u32 == 0x200D {
        return Join::Dual; // zero width joiner
    }
    match forms_of(c) {
        Some((_, _, fin, ini, med)) => {
            if ini != 0 || med != 0 {
                Join::Dual
            } else if fin != 0 {
                Join::Right
            } else {
                Join::None
            }
        }
        None => Join::None,
    }
}

/// Shapes `chars` (logical order). Returns `(code point to draw, index of the source char)`;
/// a lam+alef pair yields one entry whose source index is the lam's.
pub fn shape(chars: &[char]) -> Vec<(u32, usize)> {
    let n = chars.len();
    let mut out: Vec<(u32, usize)> = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        let c = chars[i];
        let forms = match forms_of(c) {
            Some(f) => f,
            None => {
                out.push((c as u32, i));
                i += 1;
                continue;
            }
        };
        let jt = join_type(c);
        // Does the previous non-mark letter connect forward into this one?
        let mut prev_dual = false;
        let mut j = i;
        while j > 0 {
            j -= 1;
            let t = join_type(chars[j]);
            if t == Join::Transparent {
                continue;
            }
            prev_dual = t == Join::Dual;
            break;
        }
        let joins_prev = prev_dual && (jt == Join::Right || jt == Join::Dual);

        // lam + alef ligature (alef must directly follow the lam)
        if c as u32 == 0x0644 && i + 1 < n {
            let next = chars[i + 1] as u32;
            if let Some(entry) = LAM_ALEF.iter().find(|e| e.0 == next) {
                out.push((if joins_prev { entry.2 } else { entry.1 }, i));
                i += 2;
                continue;
            }
        }

        let mut k = i + 1;
        while k < n && join_type(chars[k]) == Join::Transparent {
            k += 1;
        }
        let next_type = if k < n { join_type(chars[k]) } else { Join::None };
        let joins_next = jt == Join::Dual && (next_type == Join::Right || next_type == Join::Dual);

        let (_, iso, fin, ini, med) = forms;
        let pick = match (joins_prev, joins_next) {
            (true, true) => med,
            (true, false) => fin,
            (false, true) => ini,
            (false, false) => iso,
        };
        let pick = if pick != 0 {
            pick
        } else if iso != 0 {
            iso
        } else {
            c as u32
        };
        out.push((pick, i));
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shaped(s: &str) -> Vec<u32> {
        let chars: Vec<char> = s.chars().collect();
        shape(&chars).into_iter().map(|e| e.0).collect()
    }

    #[test]
    fn join_types() {
        assert_eq!(join_type('\u{0628}'), Join::Dual); // beh
        assert_eq!(join_type('\u{0627}'), Join::Right); // alef
        assert_eq!(join_type('\u{0621}'), Join::None); // hamza
        assert_eq!(join_type('\u{064E}'), Join::Transparent); // fatha
        assert_eq!(join_type('a'), Join::None);
        assert_eq!(join_type('\u{067E}'), Join::Dual); // peh
    }

    #[test]
    fn single_letter_is_isolated() {
        assert_eq!(shaped("\u{0628}"), vec![0xFE8F]);
    }

    #[test]
    fn dual_letters_form_initial_medial_final() {
        // beh beh beh -> initial, medial, final
        assert_eq!(shaped("\u{0628}\u{0628}\u{0628}"), vec![0xFE91, 0xFE92, 0xFE90]);
    }

    #[test]
    fn right_joining_letter_breaks_the_chain() {
        // beh alef beh -> beh initial, alef final, beh isolated
        assert_eq!(shaped("\u{0628}\u{0627}\u{0628}"), vec![0xFE91, 0xFE8E, 0xFE8F]);
    }

    #[test]
    fn lam_alef_ligature() {
        assert_eq!(shaped("\u{0644}\u{0627}"), vec![0xFEFB]);
        // beh lam alef -> beh initial + final ligature
        assert_eq!(shaped("\u{0628}\u{0644}\u{0627}"), vec![0xFE91, 0xFEFC]);
    }

    #[test]
    fn marks_do_not_break_joining() {
        // beh fatha beh -> initial, fatha unchanged, final
        assert_eq!(shaped("\u{0628}\u{064E}\u{0628}"), vec![0xFE91, 0x064E, 0xFE90]);
    }

    #[test]
    fn persian_letters_use_their_own_forms() {
        // peh alone -> isolated peh
        assert_eq!(shaped("\u{067E}"), vec![0xFB56]);
        // farsi yeh at the end of a word after beh -> final yeh
        assert_eq!(shaped("\u{0628}\u{06CC}"), vec![0xFE91, 0xFBFD]);
    }

    #[test]
    fn non_arabic_passes_through_with_source_indices() {
        let chars: Vec<char> = "a\u{0628}b".chars().collect();
        let out = shape(&chars);
        assert_eq!(out, vec![('a' as u32, 0), (0xFE8F, 1), ('b' as u32, 2)]);
    }

    #[test]
    fn table_is_sorted_for_binary_search() {
        for w in FORMS.windows(2) {
            assert!(w[0].0 < w[1].0);
        }
    }
}
