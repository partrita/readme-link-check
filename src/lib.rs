//! readme-link-check: offline checker for broken links, anchors, images and URLs in Markdown.
//!
//! Pure Rust rewrite (v0.2.0) of the v0.1.0 Python CLI; reports, exit codes and
//! findings are byte-identical to the Python implementation.

pub mod checker;
pub mod cli;
pub mod fsutil;
pub mod json;
pub mod markdown;
pub mod render;
pub mod rules;
pub mod slug;

mod helptext;
mod printable_table;
pub mod pytext;

pub const TOOL_NAME: &str = "readme-link-check";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
