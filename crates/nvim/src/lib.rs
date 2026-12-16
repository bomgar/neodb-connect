//! Embedded Neovim: discovery, version check, process and UI session.

pub mod discovery;
pub mod grid;
pub mod redraw;
pub mod runtime;
pub mod session;
pub mod style;
pub mod ui;
pub mod version;

pub use nvim_rs::Value;
