//! Text operation structures for incremental updates.

use crate::line::Line;

/// Describes a text layout update operation.
///
/// This structure contains the information needed to incrementally update
/// a text output buffer when the layout changes.
#[derive(Debug, Clone, Default)]
pub struct TextOperation {
  /// The index of the line from which the update starts
  pub starting_row: usize,

  /// The number of lines that were deleted
  pub deleted_line_count: usize,

  /// The number of lines that were added
  pub added_line_count: usize,

  /// The lines that were added
  pub added_lines: Vec<Line>,
}

impl TextOperation {
  /// Creates a new empty text operation.
  pub fn new() -> Self {
    Self::default()
  }
}

