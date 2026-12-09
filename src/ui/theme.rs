//! Colours shared by every screen (same palette as the Stage 2 shell).

use crate::gfx::renderer::{rgb, Color};

#[derive(Clone, Copy)]
pub struct Theme {
    pub bg_top: Color,
    pub bg_bottom: Color,
    pub panel: Color,
    pub panel_hi: Color,
    pub panel_focus: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub text: Color,
    pub dim: Color,
    pub green: Color,
    pub red: Color,
    pub amber: Color,
    pub scrim: Color,
}

pub fn theme() -> Theme {
    Theme {
        bg_top: rgb(0x0e1116, 1.0),
        bg_bottom: rgb(0x17202b, 1.0),
        panel: rgb(0x1b232e, 1.0),
        panel_hi: rgb(0x253140, 1.0),
        panel_focus: rgb(0x20323a, 1.0),
        accent: rgb(0x3fb6a8, 1.0),
        on_accent: rgb(0x0e1116, 1.0),
        text: rgb(0xe8edf3, 1.0),
        dim: rgb(0x8d9aab, 1.0),
        green: rgb(0x4cd07d, 1.0),
        red: rgb(0xff6b6b, 1.0),
        amber: rgb(0xffc857, 1.0),
        scrim: rgb(0x000000, 0.62),
    }
}

/// Colour used for the badge of a file kind in lists and grids.
pub fn kind_color(kind: crate::backend::Kind) -> Color {
    use crate::backend::Kind;
    match kind {
        Kind::Folder => rgb(0xf2b84b, 1.0),
        Kind::Image => rgb(0x6cc070, 1.0),
        Kind::Video => rgb(0xe0645c, 1.0),
        Kind::Audio => rgb(0xb07be0, 1.0),
        Kind::Text => rgb(0x7fa8e8, 1.0),
        Kind::Subtitle => rgb(0x5cc8d8, 1.0),
        Kind::Archive => rgb(0xd88f5c, 1.0),
        Kind::Document => rgb(0x8f9fe8, 1.0),
        Kind::Other => rgb(0x8d9aab, 1.0),
    }
}

/// Short label drawn inside a kind badge.
pub fn kind_label(kind: crate::backend::Kind) -> &'static str {
    use crate::backend::Kind;
    match kind {
        Kind::Folder => "DIR",
        Kind::Image => "IMG",
        Kind::Video => "VID",
        Kind::Audio => "AUD",
        Kind::Text => "TXT",
        Kind::Subtitle => "SUB",
        Kind::Archive => "ZIP",
        Kind::Document => "DOC",
        Kind::Other => "FILE",
    }
}
