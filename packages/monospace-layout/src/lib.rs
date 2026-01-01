//! Monospace text layout engine
//!
//! This crate provides a text layout engine for monospace fonts, supporting:
//! - Soft wrapping with configurable column width
//! - Whitespace collapsing
//! - Leading/trailing space preservation options
//! - Word break control
//! - Text justification
//! - Grapheme-aware text processing (Unicode support)
//!
//! # Example
//!
//! ```
//! use monospace_layout::TextLayout;
//!
//! let mut layout = TextLayout::new();
//! layout.set_columns(80);
//! layout.set_soft_wrap(true);
//! layout.set_source("Hello World! This is a test of the text layout engine.");
//!
//! assert_eq!(layout.row_count(), 1);
//! ```

mod line;
mod line_size_container;
mod position;
mod string_container;
mod text_layout;
mod text_operation;
mod token;
mod token_locator;

pub use line::Line;
pub use position::Position;
pub use string_container::{Grapheme, StringContainer};
pub use text_layout::TextLayout;
pub use text_operation::TextOperation;
pub use token::{Token, TokenType};

#[cfg(test)]
mod tests;

