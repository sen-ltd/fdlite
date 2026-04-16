//! fdlite — a small fd-style file finder.
//!
//! Four small modules, one tiny glue layer. This is *not* a replacement for
//! `fd` (sharkdp/fd); it is a teaching subset intended to make the internals
//! of fd legible by showing what you get "for free" when you stand on
//! `walkdir`, `ignore`, and `regex`.

pub mod cli;
pub mod formatter;
pub mod matcher;
pub mod walker;

pub use cli::{Cli, EntryType};
pub use formatter::{Formatter, OutputStyle};
pub use matcher::Matcher;
pub use walker::{walk, WalkOptions};
