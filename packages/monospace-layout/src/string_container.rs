//! Unicode grapheme-aware string container.

use unicode_segmentation::UnicodeSegmentation;

/// A single grapheme cluster.
///
/// This represents a user-perceived character, which may consist of multiple
/// Unicode code points (e.g., emoji, combining characters).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grapheme {
  string: String,
}

impl Grapheme {
  /// Creates a new grapheme from a string slice.
  pub fn new(s: &str) -> Self {
    Self {
      string: s.to_string(),
    }
  }

  /// Returns the byte length of this grapheme.
  pub fn len(&self) -> usize {
    self.string.len()
  }

  /// Returns whether this grapheme is empty.
  pub fn is_empty(&self) -> bool {
    self.string.is_empty()
  }

  /// Returns the string representation of this grapheme.
  pub fn as_str(&self) -> &str {
    &self.string
  }

  /// Returns the first character of this grapheme, if any.
  pub fn first_char(&self) -> Option<char> {
    self.string.chars().next()
  }
}

impl std::fmt::Display for Grapheme {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "{}", self.string)
  }
}

impl From<&str> for Grapheme {
  fn from(s: &str) -> Self {
    Self::new(s)
  }
}

impl From<String> for Grapheme {
  fn from(s: String) -> Self {
    Self { string: s }
  }
}

impl From<char> for Grapheme {
  fn from(c: char) -> Self {
    Self {
      string: c.to_string(),
    }
  }
}

/// A container for strings that operates on grapheme clusters.
///
/// This provides Unicode-aware string operations where indices refer to
/// grapheme clusters rather than bytes or code points.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StringContainer {
  graphemes: Vec<Grapheme>,
}

impl StringContainer {
  /// Creates a new empty string container.
  pub fn new() -> Self {
    Self::default()
  }

  /// Creates a string container from a string slice.
  pub fn from_str(s: &str) -> Self {
    let graphemes = s
      .graphemes(true)
      .map(|g| Grapheme::new(g))
      .collect();
    Self { graphemes }
  }

  /// Returns the number of graphemes in this container.
  pub fn len(&self) -> usize {
    self.graphemes.len()
  }

  /// Returns whether this container is empty.
  pub fn is_empty(&self) -> bool {
    self.graphemes.is_empty()
  }

  /// Returns the grapheme at the given index.
  pub fn get(&self, index: usize) -> Option<&Grapheme> {
    self.graphemes.get(index)
  }

  /// Returns the grapheme at the given index, panicking if out of bounds.
  pub fn at(&self, index: usize) -> &Grapheme {
    &self.graphemes[index]
  }

  /// Returns a slice of this container from `start` to `end`.
  pub fn slice(&self, start: usize, end: usize) -> Self {
    let end = end.min(self.graphemes.len());
    let start = start.min(end);
    Self {
      graphemes: self.graphemes[start..end].to_vec(),
    }
  }

  /// Returns a slice of this container from `start` to the end.
  pub fn slice_from(&self, start: usize) -> Self {
    let start = start.min(self.graphemes.len());
    Self {
      graphemes: self.graphemes[start..].to_vec(),
    }
  }

  /// Appends a grapheme to this container.
  pub fn push(&mut self, grapheme: Grapheme) {
    self.graphemes.push(grapheme);
  }

  /// Appends a string (converted to graphemes) to this container.
  pub fn push_str(&mut self, s: &str) {
    for g in s.graphemes(true) {
      self.graphemes.push(Grapheme::new(g));
    }
  }

  /// Extends this container with another container's graphemes.
  pub fn extend(&mut self, other: &StringContainer) {
    self.graphemes.extend(other.graphemes.iter().cloned());
  }

  /// Splices the container, removing `removed` graphemes starting at `start`
  /// and inserting the graphemes from `added`.
  pub fn splice(&mut self, start: usize, removed: usize, added: &str) {
    let added_graphemes: Vec<Grapheme> = added
      .graphemes(true)
      .map(|g| Grapheme::new(g))
      .collect();

    let end = (start + removed).min(self.graphemes.len());
    self.graphemes.splice(start..end, added_graphemes);
  }

  /// Converts this container to a String.
  pub fn to_string(&self) -> String {
    let mut result = String::new();
    for g in &self.graphemes {
      result.push_str(g.as_str());
    }
    result
  }

  /// Returns an iterator over the graphemes.
  pub fn iter(&self) -> impl Iterator<Item = &Grapheme> {
    self.graphemes.iter()
  }

  /// Clears the container.
  pub fn clear(&mut self) {
    self.graphemes.clear();
  }
}

impl std::fmt::Display for StringContainer {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    for g in &self.graphemes {
      write!(f, "{}", g)?;
    }
    Ok(())
  }
}

impl From<&str> for StringContainer {
  fn from(s: &str) -> Self {
    Self::from_str(s)
  }
}

impl From<String> for StringContainer {
  fn from(s: String) -> Self {
    Self::from_str(&s)
  }
}

impl<'a> IntoIterator for &'a StringContainer {
  type Item = &'a Grapheme;
  type IntoIter = std::slice::Iter<'a, Grapheme>;

  fn into_iter(self) -> Self::IntoIter {
    self.graphemes.iter()
  }
}

impl IntoIterator for StringContainer {
  type Item = Grapheme;
  type IntoIter = std::vec::IntoIter<Grapheme>;

  fn into_iter(self) -> Self::IntoIter {
    self.graphemes.into_iter()
  }
}

impl std::ops::AddAssign<&StringContainer> for StringContainer {
  fn add_assign(&mut self, other: &StringContainer) {
    self.extend(other);
  }
}

impl std::ops::AddAssign<Grapheme> for StringContainer {
  fn add_assign(&mut self, grapheme: Grapheme) {
    self.push(grapheme);
  }
}

