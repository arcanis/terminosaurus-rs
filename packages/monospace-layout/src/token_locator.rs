//! Token locator for finding tokens at positions.

use crate::line::Line;
use crate::token::Token;

/// A reference to a token at a specific location.
///
/// This is used internally to track which token a position falls within.
pub struct TokenLocator<'a> {
  /// The index of the token within the line
  pub token_index: usize,
  /// Reference to the line
  pub line: &'a Line,
  /// Reference to the token
  pub token: &'a Token,
}

impl<'a> TokenLocator<'a> {
  /// Creates a new token locator.
  pub fn new(_row: usize, token_index: usize, line: &'a Line, token: &'a Token) -> Self {
    Self {
      token_index,
      line,
      token,
    }
  }
}

