//! UI toolkit (Stage 3a): theme, focus/scroll helpers, dialogs and the on-screen keyboard.
//! Widgets keep their state in plain structs (unit-tested on the host) and draw themselves
//! through `gfx::renderer::Renderer`.
pub mod dialog;
pub mod keyboard;
pub mod nav;
pub mod theme;
