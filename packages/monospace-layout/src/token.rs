//! Token types and structures for text layout.

use crate::string_container::StringContainer;

/// The type of a token in the text layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TokenType {
  /// A dynamic token (placeholder, invisible content)
  #[default]
  Dynamic,
  /// A whitespace token (spaces, tabs, etc.)
  Whitespaces,
  /// A word token (non-whitespace content)
  Word,
}

/// A token represents a segment of text with associated metadata.
///
/// Tokens track both input (original source) and output (rendered) positions
/// and lengths, allowing for transformations like tab expansion and whitespace
/// collapsing.
#[derive(Debug, Clone, Default)]
pub struct Token {
  /// The type of this token
  pub token_type: TokenType,

  /// Offset within the input (source) text for this line
  pub input_offset: usize,
  /// Length in the input (source) text
  pub input_length: usize,

  /// Offset within the output (rendered) text for this line
  pub output_offset: usize,
  /// Length in the output (rendered) text
  pub output_length: usize,

  /// Whether the cursor can be placed within this token
  pub can_be_subdivided: bool,

  /// The rendered string content of this token
  pub string: StringContainer,
}

impl Token {
  /// Creates a new token with the given type.
  pub fn new(token_type: TokenType) -> Self {
    Self {
      token_type,
      ..Default::default()
    }
  }

  /// Creates a new dynamic token.
  pub fn dynamic() -> Self {
    Self::new(TokenType::Dynamic)
  }

  /// Creates a new whitespace token.
  pub fn whitespaces() -> Self {
    Self::new(TokenType::Whitespaces)
  }

  /// Creates a new word token.
  pub fn word() -> Self {
    Self::new(TokenType::Word)
  }
}

