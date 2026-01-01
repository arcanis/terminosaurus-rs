//! Line structures for text layout.

use crate::string_container::StringContainer;
use crate::token::Token;

/// A line in the text layout, containing tokens and metadata.
#[derive(Debug, Clone, Default)]
pub struct Line {
  /// Offset within the input (source) text
  pub input_offset: usize,
  /// Length in the input (source) text
  pub input_length: usize,

  /// Offset within the output (rendered) text
  pub output_offset: usize,
  /// Length in the output (rendered) text (number of columns)
  pub output_length: usize,

  /// Whether this line soft-wraps to the next line
  pub does_soft_wrap: bool,
  /// Whether this line ends with a newline character
  pub has_newline: bool,

  /// The tokens that make up this line
  pub tokens: Vec<Token>,
  /// The rendered string content of this line
  pub string: StringContainer,
}

impl Line {
  /// Creates a new empty line.
  pub fn new() -> Self {
    Self::default()
  }

  /// Creates a new line with the given tokens.
  pub fn with_tokens(tokens: Vec<Token>) -> Self {
    let mut line = Self {
      tokens,
      ..Default::default()
    };

    // Build the string from tokens
    for token in &line.tokens {
      line.string.extend(&token.string);
    }

    line
  }
}

