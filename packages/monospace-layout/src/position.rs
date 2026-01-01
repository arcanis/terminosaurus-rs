//! Position type representing a location in the text layout.

/// A position within the text layout, using (x, y) coordinates.
///
/// - `x` represents the column (horizontal position)
/// - `y` represents the row (vertical position, i.e., line number)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Position {
  /// Column position (0-indexed)
  pub x: usize,
  /// Row/line position (0-indexed)
  pub y: usize,
}

impl Position {
  /// Creates a new position at the given coordinates.
  #[inline]
  pub fn new(x: usize, y: usize) -> Self {
    Self { x, y }
  }

  /// Creates a position at the origin (0, 0).
  #[inline]
  pub fn origin() -> Self {
    Self::default()
  }
}

impl std::fmt::Display for Position {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "<Position x={} y={}>", self.x, self.y)
  }
}

