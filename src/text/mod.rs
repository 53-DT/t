//! Text engine (Stage 3a): Unicode bidirectional reordering, Arabic/Persian contextual
//! shaping, single-line shaping into atlas glyphs, truncation and word wrap.
//!
//! Scope and limits (see HANDOFF/STAGE3A_HANDOFF.md): Latin, Vietnamese, Greek, Cyrillic,
//! Arabic and Persian are supported with the built-in DejaVu atlas. CJK, Devanagari, Thai and
//! Burmese need other fonts and (for the Indic scripts and Burmese) a real shaper; they render
//! as the replacement glyph for now. No GPOS kerning/mark positioning; no explicit bidi
//! embeddings/isolates and no bracket pairing (UAX #9 rule N0).
pub mod arabic;
mod arabic_tables;
pub mod bidi;
pub mod shape;

pub use shape::{align_x, is_rtl, truncate, width, wrap, Align, Dir};
