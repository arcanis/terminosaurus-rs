//! Container for tracking maximum line sizes efficiently.

use std::collections::BTreeMap;

/// A container that tracks line sizes and can efficiently report the maximum.
///
/// This uses a sorted map to track how many lines have each size, allowing
/// O(log n) updates and O(1) max queries.
#[derive(Debug, Clone)]
pub struct LineSizeContainer {
  /// Maps size -> count of lines with that size
  container: BTreeMap<usize, usize>,
}

impl Default for LineSizeContainer {
  fn default() -> Self {
    Self::new()
  }
}

impl LineSizeContainer {
  /// Creates a new container with an initial zero-size entry.
  pub fn new() -> Self {
    let mut container = BTreeMap::new();
    container.insert(0, 1);
    Self { container }
  }

  /// Increments the count for the given size.
  pub fn increase(&mut self, size: usize) {
    *self.container.entry(size).or_insert(0) += 1;
  }

  /// Decrements the count for the given size, removing the entry if it reaches zero.
  pub fn decrease(&mut self, size: usize) {
    if let Some(count) = self.container.get_mut(&size) {
      *count -= 1;
      if *count == 0 {
        self.container.remove(&size);
      }
    }
  }

  /// Returns the maximum size currently tracked.
  pub fn max_size(&self) -> usize {
    self.container
      .keys()
      .next_back()
      .copied()
      .unwrap_or(0)
  }
}

