//! Main text layout engine.

use crate::line::Line;
use crate::line_size_container::LineSizeContainer;
use crate::position::Position;
use crate::string_container::{Grapheme, StringContainer};
use crate::text_operation::TextOperation;
use crate::token::{Token, TokenType};
use crate::token_locator::TokenLocator;

/// A monospace text layout engine.
///
/// This struct manages the layout of text with configurable options for:
/// - Column width and soft wrapping
/// - Tab expansion
/// - Whitespace collapsing
/// - Leading/trailing space preservation
/// - Word break behavior
/// - Text justification
#[derive(Debug)]
pub struct TextLayout {
  // Configuration options
  columns: usize,
  tab_width: usize,
  soft_wrap: bool,
  collapse_whitespaces: bool,
  preserve_leading_spaces: bool,
  preserve_trailing_spaces: bool,
  allow_word_breaks: bool,
  demote_newlines: bool,
  justify_text: bool,

  // State
  source: StringContainer,
  line_size_container: LineSizeContainer,
  soft_wrap_count: usize,
  lines: Vec<Line>,
}

impl Default for TextLayout {
  fn default() -> Self {
    Self::new()
  }
}

impl TextLayout {
  /// Creates a new text layout with default settings.
  pub fn new() -> Self {
    let layout = Self {
      columns: usize::MAX,
      tab_width: 4,
      soft_wrap: false,
      collapse_whitespaces: false,
      preserve_leading_spaces: false,
      preserve_trailing_spaces: false,
      allow_word_breaks: false,
      demote_newlines: false,
      justify_text: false,
      source: StringContainer::new(),
      line_size_container: LineSizeContainer::new(),
      soft_wrap_count: 0,
      lines: vec![Line::with_tokens(vec![Token::dynamic()])],
    };
    debug_assert!(!layout.lines.is_empty());
    layout
  }

  // =========================================================================
  // Options getters
  // =========================================================================

  /// Returns the maximum number of columns for soft wrapping.
  pub fn columns(&self) -> usize {
    self.columns
  }

  /// Returns the tab width (number of spaces per tab).
  pub fn tab_width(&self) -> usize {
    self.tab_width
  }

  /// Returns whether soft wrapping is enabled.
  pub fn soft_wrap(&self) -> bool {
    self.soft_wrap
  }

  /// Returns whether whitespace collapsing is enabled.
  pub fn collapse_whitespaces(&self) -> bool {
    self.collapse_whitespaces
  }

  /// Returns whether leading spaces are preserved.
  pub fn preserve_leading_spaces(&self) -> bool {
    self.preserve_leading_spaces
  }

  /// Returns whether trailing spaces are preserved.
  pub fn preserve_trailing_spaces(&self) -> bool {
    self.preserve_trailing_spaces
  }

  /// Returns whether word breaks are allowed during wrapping.
  pub fn allow_word_breaks(&self) -> bool {
    self.allow_word_breaks
  }

  /// Returns whether newlines are treated as regular whitespace.
  pub fn demote_newlines(&self) -> bool {
    self.demote_newlines
  }

  /// Returns whether text justification is enabled.
  pub fn justify_text(&self) -> bool {
    self.justify_text
  }

  // =========================================================================
  // Options setters (return true if a re-layout is needed)
  // =========================================================================

  /// Sets the maximum number of columns for soft wrapping.
  /// Returns `true` if the layout needs to be recomputed.
  pub fn set_columns(&mut self, columns: usize) -> bool {
    if self.columns == columns {
      return false;
    }

    self.columns = columns;

    // When soft wrapping isn't enabled, changing the max number of columns doesn't change anything
    if !self.soft_wrap {
      return false;
    }

    // When soft wrapping is enabled but the number of columns is lower or equal to the new
    // number of columns, we don't have to reset the layout if none of the lines are soft-wrapping.
    // Note that we also need to check to make sure that column_count() is higher than zero,
    // because it's a special case that can be reached if the previous maximal number of columns is 0.
    // Finally, we cannot apply this heuristic when the text is justified, since it might cause
    // the layout to change.
    if self.column_count() > 0 && self.column_count() <= self.columns && self.soft_wrap_count() == 0 {
      return false;
    }

    true
  }

  /// Sets the tab width (number of spaces per tab).
  /// Returns `true` if the layout needs to be recomputed.
  pub fn set_tab_width(&mut self, tab_width: usize) -> bool {
    if self.tab_width == tab_width {
      return false;
    }

    self.tab_width = tab_width;
    true
  }

  /// Enables or disables soft wrapping.
  /// Returns `true` if the layout needs to be recomputed.
  pub fn set_soft_wrap(&mut self, soft_wrap: bool) -> bool {
    if self.soft_wrap == soft_wrap {
      return false;
    }

    self.soft_wrap = soft_wrap;

    if self.soft_wrap && self.column_count() <= self.columns {
      return false;
    }

    if !self.soft_wrap && self.soft_wrap_count() == 0 {
      return false;
    }

    true
  }

  /// Enables or disables whitespace collapsing.
  /// Returns `true` if the layout needs to be recomputed.
  pub fn set_collapse_whitespaces(&mut self, collapse_whitespaces: bool) -> bool {
    if self.collapse_whitespaces == collapse_whitespaces {
      return false;
    }

    self.collapse_whitespaces = collapse_whitespaces;
    true
  }

  /// Enables or disables leading space preservation.
  /// Returns `true` if the layout needs to be recomputed.
  pub fn set_preserve_leading_spaces(&mut self, preserve_leading_spaces: bool) -> bool {
    if self.preserve_leading_spaces == preserve_leading_spaces {
      return false;
    }

    self.preserve_leading_spaces = preserve_leading_spaces;
    true
  }

  /// Enables or disables trailing space preservation.
  /// Returns `true` if the layout needs to be recomputed.
  pub fn set_preserve_trailing_spaces(&mut self, preserve_trailing_spaces: bool) -> bool {
    if self.preserve_trailing_spaces == preserve_trailing_spaces {
      return false;
    }

    self.preserve_trailing_spaces = preserve_trailing_spaces;
    true
  }

  /// Enables or disables word breaks during wrapping.
  /// Returns `true` if the layout needs to be recomputed.
  pub fn set_allow_word_breaks(&mut self, allow_word_breaks: bool) -> bool {
    if self.allow_word_breaks == allow_word_breaks {
      return false;
    }

    self.allow_word_breaks = allow_word_breaks;
    true
  }

  /// Enables or disables newline demotion (treating newlines as spaces).
  /// Returns `true` if the layout needs to be recomputed.
  pub fn set_demote_newlines(&mut self, demote_newlines: bool) -> bool {
    if self.demote_newlines == demote_newlines {
      return false;
    }

    self.demote_newlines = demote_newlines;
    true
  }

  /// Enables or disables text justification.
  /// Returns `true` if the layout needs to be recomputed.
  pub fn set_justify_text(&mut self, justify_text: bool) -> bool {
    if self.justify_text == justify_text {
      return false;
    }

    self.justify_text = justify_text;
    true
  }

  // =========================================================================
  // State info getters
  // =========================================================================

  /// Returns the number of rows (lines) in the layout.
  pub fn row_count(&self) -> usize {
    self.lines.len()
  }

  /// Returns the maximum column count across all lines.
  pub fn column_count(&self) -> usize {
    self.line_size_container.max_size()
  }

  /// Returns the number of soft-wrapped lines.
  pub fn soft_wrap_count(&self) -> usize {
    self.soft_wrap_count
  }

  /// Returns the maximum character index (source length).
  pub fn max_character_index(&self) -> usize {
    self.source.len()
  }

  /// Returns the first position in the layout.
  pub fn first_position(&self) -> Position {
    Position::new(0, 0)
  }

  /// Returns the last position in the layout.
  pub fn last_position(&self) -> Position {
    let last_line = self.lines.last().unwrap();
    Position::new(last_line.output_length, self.lines.len() - 1)
  }

  /// Returns whether the given row soft-wraps.
  pub fn does_soft_wrap(&self, row: usize) -> bool {
    debug_assert!(row < self.lines.len());
    self.lines[row].does_soft_wrap
  }

  /// Returns the original source text.
  pub fn source(&self) -> String {
    self.source.to_string()
  }

  /// Returns the rendered text (all lines joined with newlines).
  pub fn text(&self) -> String {
    let mut result = self.lines[0].string.to_string();
    for line in self.lines.iter().skip(1) {
      result.push('\n');
      result.push_str(&line.string.to_string());
    }
    result
  }

  /// Returns the rendered text for a specific row.
  pub fn line(&self, row: usize) -> String {
    debug_assert!(row < self.lines.len());
    self.lines[row].string.to_string()
  }

  /// Returns the length of a specific line in output columns.
  pub fn line_length(&self, row: usize) -> usize {
    debug_assert!(row < self.lines.len());
    self.lines[row].string.len()
  }

  /// Returns a slice of a line's rendered text.
  pub fn line_slice(&self, row: usize, start: usize, end: usize) -> String {
    debug_assert!(row < self.lines.len());
    self.lines[row].string.slice(start, end).to_string()
  }

  // =========================================================================
  // Cursor management
  // =========================================================================

  /// Fixes a position to be within valid cell bounds.
  pub fn fixed_cell_position(&self, mut position: Position) -> Position {
    debug_assert!(!self.lines.is_empty());

    position.y = position.y.min(self.lines.len() - 1);
    position.x = position.x.min(self.lines[position.y].output_length);

    position
  }

  /// Fixes a position to be on a valid character boundary.
  pub fn fixed_position(&self, mut position: Position) -> Position {
    position = self.fixed_cell_position(position);

    let line = &self.lines[position.y];

    // If we're on the left or right edges of the line, everything's fine
    if position.x == 0 || position.x == line.output_length {
      return position;
    }

    let token = &self.find_token_locator_for_position(position).token;

    if token.can_be_subdivided {
      // If we're closer to the left side, jump to it
      if position.x <= token.output_offset + token.output_length / 2 {
        position.x = token.output_offset;
      } else {
        position.x = token.output_offset + token.output_length;
      }
    }

    position
  }

  /// Returns the position to the left, and whether it's a "perfect fit".
  pub fn position_left(&self, mut position: Position) -> (Position, bool) {
    debug_assert!(!self.lines.is_empty());
    debug_assert!(position.y < self.lines.len());

    let locator = self.find_token_locator_for_position(position);
    let line = locator.line;
    let token = locator.token;

    // If we're inside the token or on its right edge
    if position.x > token.output_offset {
      if token.can_be_subdivided {
        position.x -= 1;
      } else {
        position.x = token.output_offset;
      }
    } else {
      // On the left edge of the token
      if locator.token_index == 0 {
        // On the left edge of the first token - move to end of line above
        if position.y > 0 {
          position.y -= 1;
          position.x = self.lines[position.y].output_length;
        }
      } else {
        let neighbor = &line.tokens[locator.token_index - 1];
        if neighbor.can_be_subdivided {
          position.x -= 1;
        } else {
          position.x = neighbor.output_offset;
        }
      }
    }

    (position, true)
  }

  /// Returns the position to the right, and whether it's a "perfect fit".
  pub fn position_right(&self, mut position: Position) -> (Position, bool) {
    debug_assert!(!self.lines.is_empty());
    debug_assert!(position.y < self.lines.len());

    let locator = self.find_token_locator_for_position(position);
    let line = locator.line;
    let token = locator.token;

    // If we're inside the token or on its left edge
    if position.x < token.output_offset + token.output_length {
      if token.can_be_subdivided {
        position.x += 1;
      } else {
        position.x = token.output_offset + token.output_length;
      }
    } else {
      // On the right edge of the token
      if locator.token_index == line.tokens.len() - 1 {
        // On the right edge of the last token - move to beginning of line below
        if position.y < self.lines.len() - 1 {
          position.y += 1;
          position.x = 0;
        }
      } else {
        let neighbor = &line.tokens[locator.token_index + 1];
        if neighbor.can_be_subdivided {
          position.x += 1;
        } else {
          position.x = neighbor.output_offset + neighbor.output_length;
        }
      }
    }

    (position, true)
  }

  /// Returns the position above by the given amplitude.
  pub fn position_above(&self, position: Position, amplitude: usize) -> (Position, bool) {
    self.position_vertical(position, amplitude, true)
  }

  /// Returns the position below by the given amplitude.
  pub fn position_below(&self, position: Position, amplitude: usize) -> (Position, bool) {
    self.position_vertical(position, amplitude, false)
  }

  fn position_vertical(&self, mut position: Position, amplitude: usize, up: bool) -> (Position, bool) {
    debug_assert!(!self.lines.is_empty());
    debug_assert!(position.y < self.lines.len());

    let mut perfect_fit = true;

    if amplitude == 0 {
      return (position, perfect_fit);
    }

    if up {
      // Moving up
      if amplitude > position.y {
        position.y = 0;
        position.x = 0;
      } else {
        position.y -= amplitude;

        if position.x == 0 {
          return (position, perfect_fit);
        } else if position.x >= self.lines[position.y].output_length {
          perfect_fit = position.x == self.lines[position.y].output_length;
          position.x = self.lines[position.y].output_length;
          return (position, perfect_fit);
        } else {
          let locator = self.find_token_locator_for_position(position);
          let token = locator.token;

          if !token.can_be_subdivided {
            if position.x <= token.output_offset + token.output_length / 2 {
              position.x = token.output_offset;
            } else {
              position.x = token.output_offset + token.output_length;
            }
          }
        }
      }
    } else {
      // Moving down
      if amplitude > self.lines.len() - position.y - 1 {
        position.y = self.lines.len() - 1;
        position.x = self.lines[position.y].output_length;
      } else {
        position.y += amplitude;

        if position.x == 0 {
          return (position, perfect_fit);
        } else if position.x >= self.lines[position.y].output_length {
          perfect_fit = position.x == self.lines[position.y].output_length;
          position.x = self.lines[position.y].output_length;
          return (position, perfect_fit);
        } else {
          let locator = self.find_token_locator_for_position(position);
          let token = locator.token;

          if !token.can_be_subdivided {
            if position.x <= token.output_offset + token.output_length / 2 {
              position.x = token.output_offset;
            } else {
              position.x = token.output_offset + token.output_length;
            }
          }
        }
      }
    }

    (position, perfect_fit)
  }

  // =========================================================================
  // Pointer conversions
  // =========================================================================

  /// Returns the row containing the given character index.
  pub fn row_for_character_index(&self, character_index: usize) -> usize {
    debug_assert!(!self.lines.is_empty());
    let last_line = self.lines.last().unwrap();
    debug_assert!(character_index <= last_line.input_offset + last_line.input_length);

    let idx = self.lines
      .binary_search_by(|line| {
        if line.input_offset + line.input_length <= character_index {
          std::cmp::Ordering::Less
        } else {
          std::cmp::Ordering::Greater
        }
      });

    match idx {
      Ok(i) => i,
      Err(i) => i.min(self.lines.len() - 1),
    }
  }

  /// Returns the character index for the start of a row.
  pub fn character_index_for_row(&self, row: usize) -> usize {
    debug_assert!(row < self.lines.len());
    self.lines[row].input_offset
  }

  /// Returns the position for a character index.
  pub fn position_for_character_index(&self, character_index: usize) -> Position {
    debug_assert!(!self.lines.is_empty());
    let last_line = self.lines.last().unwrap();
    debug_assert!(character_index <= last_line.input_offset + last_line.input_length);

    let line_idx = self.row_for_character_index(character_index);

    if line_idx >= self.lines.len() {
      let y = self.lines.len() - 1;
      return Position::new(self.lines[y].output_length, y);
    }

    let line = &self.lines[line_idx];
    let local_char_idx = character_index.saturating_sub(line.input_offset);

    // Find the token containing this character
    let token_idx = line.tokens
      .binary_search_by(|token| {
        if token.input_offset + token.input_length <= local_char_idx {
          std::cmp::Ordering::Less
        } else {
          std::cmp::Ordering::Greater
        }
      });

    let token_idx = match token_idx {
      Ok(i) => i,
      Err(i) => i.min(line.tokens.len() - 1),
    };

    let token = &line.tokens[token_idx];

    let x = if token.can_be_subdivided {
      token.output_offset + (local_char_idx.saturating_sub(token.input_offset))
    } else if token.input_offset + token.input_length == local_char_idx {
      token.output_offset + token.output_length
    } else {
      token.output_offset
    };

    Position::new(x, line_idx)
  }

  /// Returns the character index for a position.
  pub fn character_index_for_position(&self, position: Position) -> usize {
    debug_assert!(!self.lines.is_empty());
    debug_assert!(position.y < self.lines.len());

    let locator = self.find_token_locator_for_position(position);
    let line = locator.line;
    let token = locator.token;

    if position.x == token.output_offset {
      line.input_offset + token.input_offset
    } else if position.x == token.output_offset + token.output_length {
      line.input_offset + token.input_offset + token.input_length
    } else {
      debug_assert!(token.can_be_subdivided);
      line.input_offset + token.input_offset + position.x - token.output_offset
    }
  }

  // =========================================================================
  // State mutators
  // =========================================================================

  /// Applies the current configuration, re-laying out the text.
  pub fn apply_configuration(&mut self) -> TextOperation {
    debug_assert!(!self.lines.is_empty());
    self.update(0, self.source.len(), self.source.len())
  }

  /// Clears the source text.
  pub fn clear_source(&mut self) -> TextOperation {
    self.set_source("")
  }

  /// Sets the source text, replacing any existing content.
  pub fn set_source(&mut self, source: &str) -> TextOperation {
    debug_assert!(!self.lines.is_empty());

    let before_size = self.source.len();
    self.source = StringContainer::from_str(source);
    let after_size = self.source.len();

    self.update(0, before_size, after_size)
  }

  /// Splices the source text at the given position.
  pub fn splice_source(&mut self, start: usize, removed: usize, added: &str) -> TextOperation {
    let before_size = self.source.len();
    self.source.splice(start, removed, added);
    let after_size = self.source.len();

    let added_size = removed + after_size - before_size;
    self.update(start, removed, added_size)
  }

  // =========================================================================
  // Private implementation
  // =========================================================================

  fn find_token_locator_for_position(&self, position: Position) -> TokenLocator<'_> {
    debug_assert!(position.y < self.lines.len());

    let line = &self.lines[position.y];
    debug_assert!(position.x <= line.output_length);

    // Find the first token where output_offset + output_length > position.x
    // This is equivalent to std::lower_bound in C++
    let token_idx = line.tokens
      .binary_search_by(|token| {
        if token.output_offset + token.output_length <= position.x {
          std::cmp::Ordering::Less
        } else {
          std::cmp::Ordering::Greater
        }
      });

    // Err(i) gives us the insertion point, which is the index of the first token
    // where output_offset + output_length > position.x
    // Only subtract 1 if we went past the end
    let token_idx = match token_idx {
      Ok(i) => i,
      Err(i) => i.min(line.tokens.len() - 1),
    };

    TokenLocator::new(position.y, token_idx, line, &line.tokens[token_idx])
  }

  fn update(&mut self, start: usize, removed: usize, added: usize) -> TextOperation {
    let error_grapheme = Grapheme::new("?");
    let space_grapheme = Grapheme::new(" ");

    let offset_max = self.source.len();

    // Helper closures
    let get_char = |offset: usize| -> &Grapheme {
      self.source.get(offset).unwrap_or(&error_grapheme)
    };

    let is_newline_char = |g: &Grapheme| -> bool {
      matches!(g.first_char(), Some('\r') | Some('\n'))
    };

    let is_whitespace_char = |g: &Grapheme| -> bool {
      matches!(g.first_char(), Some(' ') | Some('\t') | Some('\r') | Some('\n'))
    };

    // Create the text operation
    let mut text_operation = TextOperation::new();

    // We only care about the number of columns if soft wrap is enabled
    let effective_columns = if self.soft_wrap { self.columns } else { usize::MAX };

    // We only allow soft wrapping if the soft wrap feature is also enabled
    let effective_justify_text = self.soft_wrap && self.justify_text;

    // Compute the rows that surround the removed line segment
    let row_start = self.row_for_character_index(start);
    let row_end = self.row_for_character_index(start + removed) + 1;

    // Use the starting row to round the starting offset to the beginning of the line
    let offset_start = self.character_index_for_row(row_start);
    let mut offset = offset_start;

    // Compute a tentative position where to stop the formatting process
    let offset_end = offset_max + 1;

    // Set up the text operation
    text_operation.starting_row = row_start;
    text_operation.deleted_line_count = row_end - row_start;
    text_operation.added_line_count = 0;

    // Check for zero-size column mode
    if effective_columns == 0 {
      text_operation.added_line_count += 1;
      let mut line = Line::with_tokens(vec![Token::dynamic()]);
      line.input_length = self.source.len();
      text_operation.added_lines.push(line);
    } else {
      while offset < offset_end {
        // Create a new line
        let mut current_line = Line::new();

        // Find its predecessor
        let previous_line: Option<&Line> = if text_operation.added_line_count > 0 {
          text_operation.added_lines.last()
        } else if row_start > 0 {
          Some(&self.lines[row_start - 1])
        } else {
          None
        };

        // Compute the location of the line
        current_line.input_offset = offset;
        current_line.output_offset = previous_line
          .map(|l| l.output_offset + l.output_length)
          .unwrap_or(0);

        // Check if first characters are whitespaces that need removal
        let is_whitespace = offset < offset_max && is_whitespace_char(get_char(offset))
          && (!self.demote_newlines || !is_newline_char(get_char(offset)));
        let is_soft_wrapped_continuation = previous_line.map(|l| !l.does_soft_wrap).unwrap_or(true);

        if is_whitespace && (!self.preserve_leading_spaces || (self.collapse_whitespaces && previous_line.is_some() && is_soft_wrapped_continuation)) {
          let mut token = Token::dynamic();
          token.input_offset = current_line.input_length;
          token.output_offset = current_line.output_length;

          // Skip whitespaces
          while offset < offset_max {
            let c = get_char(offset);
            let is_ws = is_whitespace_char(c) && (self.demote_newlines || !is_newline_char(c));
            if !is_ws {
              break;
            }
            offset += 1;
          }

          token.input_length = offset - token.input_offset - current_line.input_offset;
          token.output_length = 0;

          current_line.input_length += token.input_length;
          current_line.tokens.push(token);
        }

        // Check conditions for line ending
        let is_end_of_line = |off: usize| -> bool {
          off >= offset_max || (!self.demote_newlines && is_newline_char(get_char(off)))
        };

        let is_whitespace_at = |off: usize| -> bool {
          if off >= offset_max {
            return false;
          }
          let c = get_char(off);
          is_whitespace_char(c) && (self.demote_newlines || !is_newline_char(c))
        };

        let is_word_at = |off: usize| -> bool {
          off < offset_max && !is_whitespace_char(get_char(off)) && (self.demote_newlines || !is_newline_char(get_char(off)))
        };

        // Iterate to find tokens to fill the line
        while !is_end_of_line(offset) {
          // Handle whitespaces
          if current_line.output_length < effective_columns && is_whitespace_at(offset) {
            if self.collapse_whitespaces {
              let mut token = Token::whitespaces();
              token.input_offset = current_line.input_length;
              token.output_offset = current_line.output_length;

              // Skip all whitespaces
              while is_whitespace_at(offset) {
                offset += 1;
              }

              token.input_length = offset - token.input_offset - current_line.input_offset;
              token.output_length = 1;
              token.string = StringContainer::from_str(" ");

              current_line.input_length += token.input_length;
              current_line.output_length += token.output_length;
              current_line.tokens.push(token);
            } else {
              let mut token = Token::whitespaces();
              token.can_be_subdivided = true;
              token.input_offset = current_line.input_length;
              token.output_offset = current_line.output_length;

              let max_ws = effective_columns - current_line.output_length;
              let mut ws_count = 0;

              while ws_count < max_ws && is_whitespace_at(offset) {
                let c = get_char(offset);
                match c.first_char() {
                  Some('\r') | Some('\n') | Some(' ') => {
                    token.string += space_grapheme.clone();
                    token.input_length += 1;
                    token.output_length += 1;
                    ws_count += 1;
                    offset += 1;
                  }
                  Some('\t') => {
                    // Push current token if it has content
                    if token.input_length > 0 || token.output_length > 0 {
                      current_line.input_length += token.input_length;
                      current_line.output_length += token.output_length;
                      current_line.tokens.push(token);

                      token = Token::whitespaces();
                      token.can_be_subdivided = false;
                      token.input_offset = current_line.input_length;
                      token.output_offset = current_line.output_length;
                    } else {
                      token.can_be_subdivided = false;
                    }

                    let tab_str: String = std::iter::repeat(' ').take(self.tab_width).collect();
                    token.string.push_str(&tab_str);
                    token.input_length += 1;
                    token.output_length += self.tab_width;
                    ws_count += self.tab_width;
                    offset += 1;

                    current_line.input_length += token.input_length;
                    current_line.output_length += token.output_length;
                    current_line.tokens.push(token);

                    token = Token::whitespaces();
                    token.can_be_subdivided = true;
                    token.input_offset = current_line.input_length;
                    token.output_offset = current_line.output_length;
                  }
                  _ => break,
                }
              }

              if token.input_length > 0 || token.output_length > 0 {
                current_line.input_length += token.input_length;
                current_line.output_length += token.output_length;
                current_line.tokens.push(token);
              }
            }

            debug_assert!(current_line.output_length <= effective_columns);
          }

          // Handle words
          if current_line.output_length < effective_columns && is_word_at(offset) {
            if self.allow_word_breaks {
              let mut token = Token::word();
              token.can_be_subdivided = true;
              token.input_offset = current_line.input_length;
              token.output_offset = current_line.output_length;

              let max_chars = effective_columns - current_line.output_length;
              let mut char_count = 0;

              while char_count < max_chars && is_word_at(offset) {
                let c = get_char(offset);
                token.string += c.clone();
                offset += 1;
                char_count += 1;
              }

              token.input_length = offset - token.input_offset - current_line.input_offset;
              token.output_length = token.string.len();

              current_line.input_length += token.input_length;
              current_line.output_length += token.output_length;
              current_line.tokens.push(token);
            } else {
              let mut token = Token::word();
              token.can_be_subdivided = true;
              token.input_offset = current_line.input_length;
              token.output_offset = current_line.output_length;

              let max_chars = effective_columns - current_line.output_length;
              let word_start_offset = offset;
              let mut char_count = 0;

              while char_count < max_chars && is_word_at(offset) {
                let c = get_char(offset);
                token.string += c.clone();
                offset += 1;
                char_count += 1;
              }

              // Check if we can fit the word or need to break
              if !is_word_at(offset) || current_line.output_length == 0 {
                token.input_length = offset - token.input_offset - current_line.input_offset;
                token.output_length = token.string.len();

                current_line.input_length += token.input_length;
                current_line.output_length += token.output_length;
                current_line.tokens.push(token);
              } else {
                // Reset offset - word doesn't fit
                offset = word_start_offset;
                break;
              }
            }

            debug_assert!(current_line.output_length <= effective_columns);
          }

          if current_line.output_length == effective_columns {
            break;
          }
        }

        debug_assert!(offset >= current_line.input_offset + current_line.input_length);

        current_line.does_soft_wrap = !is_end_of_line(offset);

        let has_newline = offset < offset_max && !self.demote_newlines && is_newline_char(get_char(offset));

        if has_newline {
          offset += 1;
        }

        // Remove trailing whitespaces if needed
        if !self.preserve_trailing_spaces || ((self.collapse_whitespaces || effective_justify_text) && current_line.does_soft_wrap && offset < offset_max) {
          let mut trailing_ws_start = current_line.tokens.len();

          while trailing_ws_start > 0 {
            let token = &current_line.tokens[trailing_ws_start - 1];
            if token.token_type != TokenType::Whitespaces {
              break;
            }
            trailing_ws_start -= 1;
          }

          // Only remove if there are trailing whitespaces and not all tokens are whitespaces
          if trailing_ws_start > 0 && trailing_ws_start < current_line.tokens.len() {
            let last_kept_token = &current_line.tokens[trailing_ws_start - 1];
            current_line.input_length = last_kept_token.input_offset + last_kept_token.input_length;
            current_line.output_length = last_kept_token.output_offset + last_kept_token.output_length;
            current_line.tokens.truncate(trailing_ws_start);
          }
        }

        // Add a dynamic token if there's remaining input
        if offset > current_line.input_offset + current_line.input_length || current_line.tokens.is_empty() {
          let mut token = Token::dynamic();
          token.input_offset = current_line.input_length;
          token.output_offset = current_line.output_length;
          token.string = StringContainer::new();
          token.input_length = offset - token.input_offset - current_line.input_offset;
          token.output_length = 0;

          current_line.input_length += token.input_length;
          current_line.tokens.push(token);
        }

        // Justify the line if needed
        if effective_justify_text && !is_end_of_line(offset) && current_line.output_length < effective_columns {
          let missing_space_count = effective_columns - current_line.output_length;
          let available_slot_count = current_line.tokens
            .iter()
            .filter(|t| t.token_type == TokenType::Whitespaces && t.output_offset > 0)
            .count();

          if available_slot_count > 0 {
            let spaces_per_slot = 1 + (missing_space_count - 1) / available_slot_count;
            let mut extra_space_count = 0usize;
            let mut remaining_spaces = missing_space_count;

            for token in &mut current_line.tokens {
              token.output_offset += extra_space_count;

              if remaining_spaces > 0 && token.token_type == TokenType::Whitespaces && token.output_offset > 0 {
                let local_space_count = spaces_per_slot.min(remaining_spaces);

                token.can_be_subdivided = false;
                token.output_length += local_space_count;

                let extra_spaces: String = std::iter::repeat(' ').take(local_space_count).collect();
                token.string.push_str(&extra_spaces);

                extra_space_count += local_space_count;
                remaining_spaces -= local_space_count;

                current_line.output_length += local_space_count;
              }
            }
          }
        }

        debug_assert!(!current_line.tokens.is_empty());

        // Build the line string from tokens
        current_line.string = StringContainer::new();
        for token in &current_line.tokens {
          current_line.string.extend(&token.string);
        }

        text_operation.added_line_count += 1;
        text_operation.added_lines.push(current_line);

        // Check if we can stop early
        while row_start + text_operation.deleted_line_count < self.lines.len()
          && self.lines[row_start + text_operation.deleted_line_count].input_offset + added < offset + removed
        {
          text_operation.deleted_line_count += 1;
        }

        if row_start + text_operation.deleted_line_count < self.lines.len()
          && self.lines[row_start + text_operation.deleted_line_count].input_offset + added == offset + removed
        {
          break;
        }

        if !has_newline && offset >= offset_max {
          break;
        }
      }
    }

    self.apply(&text_operation);

    text_operation
  }

  fn apply(&mut self, text_operation: &TextOperation) {
    // Remove old lines from size tracking
    for t in 0..text_operation.deleted_line_count {
      let line = &self.lines[text_operation.starting_row + t];
      self.line_size_container.decrease(line.output_length);

      if line.does_soft_wrap {
        self.soft_wrap_count -= 1;
      }
    }

    // Remove old lines and insert new ones
    self.lines.splice(
      text_operation.starting_row..text_operation.starting_row + text_operation.deleted_line_count,
      text_operation.added_lines.clone(),
    );

    debug_assert!(!self.lines.is_empty());

    // Add new lines to size tracking
    for t in 0..text_operation.added_line_count {
      let line = &self.lines[text_operation.starting_row + t];
      self.line_size_container.increase(line.output_length);

      if line.does_soft_wrap {
        self.soft_wrap_count += 1;
      }
    }

    // Update offsets for subsequent lines
    let update_start = (text_operation.starting_row + text_operation.added_line_count).max(1);
    for t in update_start..self.lines.len() {
      let prev_input_offset = self.lines[t - 1].input_offset;
      let prev_input_length = self.lines[t - 1].input_length;
      let prev_output_offset = self.lines[t - 1].output_offset;
      let prev_output_length = self.lines[t - 1].output_length;

      self.lines[t].input_offset = prev_input_offset + prev_input_length;
      self.lines[t].output_offset = prev_output_offset + prev_output_length;
    }
  }
}

