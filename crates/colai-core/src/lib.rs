//! Colaí core: everything that doesn't touch the OS.
//!
//! - [`parse`] markdown into a small [`Document`] tree;
//! - [`detect`] whether clipboard text is markdown worth converting;
//! - [`convert`] / [`render`] it for a target app ([`Format`]).
//!
//! Pure functions, no I/O, no global state. Nothing here logs: clipboard content must
//! never reach a log.

pub mod ast;
pub mod detect;
pub mod render;

pub use ast::{Document, parse};
pub use detect::{Score, Sensitivity, Signals, detect};
pub use render::{
    CodeStyle, Format, HeadingStyle, HtmlOptions, HtmlTables, Labels, LiteralMarkers, NestedLists,
    Output, TelegramOptions, TextTables, WhatsappOptions, convert, render,
};
