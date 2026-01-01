//! Tests for the monospace layout engine.

use crate::{Position, TextLayout, TextOperation};

/// Helper struct for tracking text output during tests.
struct TextOutput {
  lines: Vec<String>,
}

impl TextOutput {
  fn new() -> Self {
    Self { lines: vec![String::new()] }
  }

  fn apply(&mut self, operation: &TextOperation) {
    // Remove deleted lines
    let end = (operation.starting_row + operation.deleted_line_count).min(self.lines.len());
    self.lines.drain(operation.starting_row..end);

    // Insert new lines
    for (i, line) in operation.added_lines.iter().enumerate() {
      self.lines.insert(operation.starting_row + i, line.string.to_string());
    }
  }

  fn text(&self) -> String {
    self.lines.join("\n")
  }

  fn line_count(&self) -> usize {
    self.lines.len()
  }
}

macro_rules! setup {
  ($source:expr) => {{
    let mut layout = TextLayout::new();
    let mut output = TextOutput::new();
    let op = layout.set_source($source);
    output.apply(&op);
    (layout, output)
  }};
}

macro_rules! setup_empty {
  () => {{
    TextLayout::new()
  }};
}

// =============================================================================
// General tests
// =============================================================================

#[test]
fn test_single_empty_line_when_parsing_empty_string() {
  let (layout, output) = setup!("");

  assert_eq!(output.line_count(), 1);
  assert_eq!(output.text(), "");
  assert_eq!(layout.row_count(), 1);
}

#[test]
fn test_correctly_parse_single_line() {
  let (layout, output) = setup!("Hello World");

  assert_eq!(output.line_count(), 1);
  assert_eq!(output.text(), "Hello World");
  assert_eq!(layout.row_count(), 1);
}

#[test]
fn test_correctly_parse_multiple_lines() {
  let (layout, output) = setup!("Hello\nWorld");

  assert_eq!(output.line_count(), 2);
  assert_eq!(output.text(), "Hello\nWorld");
  assert_eq!(layout.row_count(), 2);
}

#[test]
fn test_allow_replacing_text_by_another() {
  let (mut layout, mut output) = setup!("Hello World");
  let op = layout.set_source("Something different");
  output.apply(&op);

  assert_eq!(output.line_count(), 1);
  assert_eq!(output.text(), "Something different");
}

#[test]
fn test_support_ending_text_with_newline() {
  let (layout, output) = setup!("Hello World\n");

  assert_eq!(output.line_count(), 2);
  assert_eq!(output.text(), "Hello World\n");
  assert_eq!(layout.row_count(), 2);
}

#[test]
fn test_correctly_normalize_characters() {
  let (layout, output) = setup!("Hello\tWorld\nThis is a\rtest.");

  assert_eq!(output.line_count(), 3);
  assert_eq!(output.text(), "Hello    World\nThis is a\ntest.");
  assert_eq!(layout.row_count(), 3);
}

#[test]
fn test_correctly_wrap_text() {
  let (mut layout, mut output) = setup!("ABCDEFGHIJKLMNOPQRSTUVWXYZ");

  layout.set_columns(4);
  layout.set_soft_wrap(true);
  let op = layout.apply_configuration();
  output.apply(&op);

  assert_eq!(output.line_count(), 7);
  assert_eq!(output.text(), "ABCD\nEFGH\nIJKL\nMNOP\nQRST\nUVWX\nYZ");
}

#[test]
fn test_support_zero_size_column_mode() {
  let (mut layout, mut output) = setup!("Hello world");

  layout.set_columns(0);
  layout.set_soft_wrap(true);
  let op = layout.apply_configuration();
  output.apply(&op);

  assert_eq!(output.text(), "");
}

#[test]
fn test_support_leaving_zero_size_column_mode() {
  let (mut layout, mut output) = setup!("Hello world");

  layout.set_columns(0);
  layout.set_soft_wrap(true);
  let op = layout.apply_configuration();
  output.apply(&op);

  layout.set_soft_wrap(false);
  let op = layout.apply_configuration();
  output.apply(&op);

  assert_eq!(output.text(), "Hello world");
}

#[test]
fn test_avoid_breaking_words_unless_allowed() {
  let (mut layout, mut output) = setup!("Horse Tiger Snake Zebra Mouse Sheep Whale Panda");

  layout.set_columns(8);
  layout.set_soft_wrap(true);
  let op = layout.apply_configuration();
  output.apply(&op);

  assert_eq!(output.line_count(), 8);
  assert_eq!(output.text(), "Horse\nTiger\nSnake\nZebra\nMouse\nSheep\nWhale\nPanda");

  layout.set_allow_word_breaks(true);
  let op = layout.apply_configuration();
  output.apply(&op);

  assert_eq!(output.line_count(), 6);
  assert_eq!(output.text(), "Horse Ti\nger Snak\ne Zebra\nMouse Sh\neep Whal\ne Panda");
}

#[test]
fn test_collapse_whitespaces_if_requested() {
  let (mut layout, mut output) = setup!("Hello     world     \t   test!");

  layout.set_collapse_whitespaces(true);
  let op = layout.apply_configuration();
  output.apply(&op);

  assert_eq!(output.text(), "Hello world test!");
}

#[test]
fn test_justify_text_if_requested() {
  let (mut layout, mut output) = setup!("Horse Tiger Snake Zebra Mouse Sheep Whale Panda");

  layout.set_columns(14);
  layout.set_soft_wrap(true);
  layout.set_collapse_whitespaces(true);
  layout.set_justify_text(true);
  let op = layout.apply_configuration();
  output.apply(&op);

  assert_eq!(output.text(), "Horse    Tiger\nSnake    Zebra\nMouse    Sheep\nWhale Panda");
}

#[test]
fn test_support_updating_single_line() {
  let (mut layout, mut output) = setup!("Hello World\nThis is a test");
  let op = layout.splice_source(6, 5, "Toto");
  output.apply(&op);

  assert_eq!(output.text(), "Hello Toto\nThis is a test");
}

#[test]
fn test_support_updating_multiple_lines() {
  let (mut layout, mut output) = setup!("Horse\nTiger\nSnake\nZebra\nMouse\nSheep\nWhale\nPanda");
  let op = layout.splice_source(7, 9, "atou\nSwin");
  output.apply(&op);

  assert_eq!(output.text(), "Horse\nTatou\nSwine\nZebra\nMouse\nSheep\nWhale\nPanda");
}

#[test]
fn test_support_adding_new_lines_when_updating() {
  let (mut layout, mut output) = setup!("Horse\nTiger\nSnake\nZebra\nMouse\nSheep\nWhale\nPanda");
  let op = layout.splice_source(7, 9, "iger\nTatoo\nSwine\nSnak");
  output.apply(&op);

  assert_eq!(output.text(), "Horse\nTiger\nTatoo\nSwine\nSnake\nZebra\nMouse\nSheep\nWhale\nPanda");
}

#[test]
fn test_support_removing_lines_when_updating() {
  let (mut layout, mut output) = setup!("Horse\nTiger\nSnake\nZebra\nMouse\nSheep\nWhale\nPanda");
  let op = layout.splice_source(13, 18, "");
  output.apply(&op);

  assert_eq!(output.text(), "Horse\nTiger\nSheep\nWhale\nPanda");
}

#[test]
fn test_support_removing_last_newline() {
  let (mut layout, mut output) = setup!("Hello World\n");
  let op = layout.splice_source(11, 1, "");
  output.apply(&op);

  assert_eq!(output.text(), "Hello World");
}

#[test]
fn test_support_removing_newline_among_many() {
  let (mut layout, mut output) = setup!("Hello World\n\n\n");
  let op = layout.splice_source(12, 1, "");
  output.apply(&op);

  assert_eq!(output.text(), "Hello World\n\n");
}

#[test]
fn test_not_delete_last_newline_when_removing_following_character() {
  let (mut layout, mut output) = setup!("Hello World\n!");
  let op = layout.splice_source(12, 1, "");
  output.apply(&op);

  assert_eq!(output.text(), "Hello World\n");
}

// =============================================================================
// Method tests
// =============================================================================

#[test]
fn test_position_for_character_index() {
  let (layout, _output) = setup!("Hello World\nFoo Bar!");

  assert_eq!(layout.position_for_character_index(4), Position::new(4, 0));
  assert_eq!(layout.position_for_character_index(15), Position::new(3, 1));
}

#[test]
fn test_position_for_character_index_with_skipped_first_characters() {
  let (layout, _output) = setup!("    Hello World!");

  assert_eq!(layout.position_for_character_index(5), Position::new(1, 0));
}

#[test]
fn test_position_for_character_index_for_last_character() {
  let (layout, _output) = setup!("Hello World");

  assert_eq!(layout.position_for_character_index(11), Position::new(11, 0));
}

#[test]
fn test_get_position_left_can_move_inside_subdividable_tokens() {
  let (layout, _output) = setup!("Hello");

  assert_eq!(layout.position_left(Position::new(3, 0)), (Position::new(2, 0), true));
}

#[test]
fn test_get_position_left_jumps_over_non_subdividable_tokens() {
  let (layout, _output) = setup!("Hello\tWorld");

  assert_eq!(layout.position_left(Position::new(9, 0)), (Position::new(5, 0), true));
}

#[test]
fn test_get_position_left_jumps_to_previous_line() {
  let (layout, _output) = setup!("Hello World\nThis is a test");

  assert_eq!(layout.position_left(Position::new(0, 1)), (Position::new(11, 0), true));
}

#[test]
fn test_get_position_left_does_nothing_at_topmost() {
  let (layout, _output) = setup!("Hello World");

  assert_eq!(layout.position_left(Position::new(0, 0)), (Position::new(0, 0), true));
}

#[test]
fn test_get_position_right_can_move_inside_subdividable_tokens() {
  let (layout, _output) = setup!("Hello");

  assert_eq!(layout.position_right(Position::new(2, 0)), (Position::new(3, 0), true));
}

#[test]
fn test_get_position_right_jumps_over_non_subdividable_tokens() {
  let (layout, _output) = setup!("Hello\tWorld");

  assert_eq!(layout.position_right(Position::new(5, 0)), (Position::new(9, 0), true));
}

#[test]
fn test_get_position_right_jumps_to_next_line() {
  let (layout, _output) = setup!("Hello World\nThis is a test");

  assert_eq!(layout.position_right(Position::new(11, 0)), (Position::new(0, 1), true));
}

#[test]
fn test_get_position_right_does_nothing_at_lowest() {
  let (layout, _output) = setup!("Hello World");

  assert_eq!(layout.position_right(Position::new(11, 0)), (Position::new(11, 0), true));
}

#[test]
fn test_get_position_above_can_move_cursor() {
  let (layout, _output) = setup!("Hello\nWorld");

  assert_eq!(layout.position_above(Position::new(2, 1), 1), (Position::new(2, 0), true));
}

#[test]
fn test_get_position_above_prevents_jumping_inside_non_subdividable() {
  let (layout, _output) = setup!("Hello\tWorld\nThis is a test");

  assert_eq!(layout.position_above(Position::new(6, 1), 1), (Position::new(5, 0), true));
  assert_eq!(layout.position_above(Position::new(8, 1), 1), (Position::new(9, 0), true));
}

#[test]
fn test_get_position_above_moves_to_beginning_on_first_line() {
  let (layout, _output) = setup!("Hello World");

  assert_eq!(layout.position_above(Position::new(5, 0), 1), (Position::new(0, 0), true));
}

#[test]
fn test_get_position_above_moves_to_end_when_jumping_outside() {
  let (layout, _output) = setup!("Hello\nThis is a test\nWorld");

  assert_eq!(layout.position_above(Position::new(10, 1), 1), (Position::new(5, 0), false));
}

#[test]
fn test_get_position_below_can_move_cursor() {
  let (layout, _output) = setup!("Hello\nWorld");

  assert_eq!(layout.position_below(Position::new(2, 0), 1), (Position::new(2, 1), true));
}

#[test]
fn test_get_position_below_prevents_jumping_inside_non_subdividable() {
  let (layout, _output) = setup!("This is a test\nHello\tWorld");

  assert_eq!(layout.position_below(Position::new(6, 0), 1), (Position::new(5, 1), true));
  assert_eq!(layout.position_below(Position::new(8, 0), 1), (Position::new(9, 1), true));
}

#[test]
fn test_get_position_below_moves_to_end_on_last_line() {
  let (layout, _output) = setup!("Hello World");

  assert_eq!(layout.position_below(Position::new(5, 0), 1), (Position::new(11, 0), true));
}

#[test]
fn test_get_position_below_moves_to_end_when_jumping_outside() {
  let (layout, _output) = setup!("Hello\nThis is a test\nWorld");

  assert_eq!(layout.position_below(Position::new(10, 1), 1), (Position::new(5, 2), false));
}

#[test]
fn test_get_row_count() {
  let (layout, _output) = setup!("Hello World\nThis is a test\nFoo Bar\n");

  assert_eq!(layout.row_count(), 4);
}

#[test]
fn test_get_row_count_with_soft_wrapped_lines() {
  let (mut layout, mut output) = setup!("Horse Tiger Snake Zebra Mouse Sheep Whale Panda");

  layout.set_columns(8);
  layout.set_soft_wrap(true);
  let op = layout.apply_configuration();
  output.apply(&op);

  assert_eq!(layout.row_count(), 8);
}

#[test]
fn test_get_column_count_on_uninitialized_buffer() {
  let layout = setup_empty!();

  assert_eq!(layout.column_count(), 0);
}

#[test]
fn test_get_column_count_returns_maximal_columns() {
  let (layout, _output) = setup!("This is a test\nHello World\nSanctus Dominus Infernus\n");

  assert_eq!(layout.column_count(), 24);
}

#[test]
fn test_get_column_count_with_max_column_lower_than_needed() {
  let (mut layout, mut output) = setup!("Horse Tiger Snake Zebra Mouse Sheep Whale Panda");

  layout.set_columns(8);
  layout.set_soft_wrap(true);
  let op = layout.apply_configuration();
  output.apply(&op);

  assert_eq!(layout.column_count(), 5);
}

#[test]
fn test_get_column_count_updated_when_options_change() {
  let (mut layout, mut output) = setup!("Horse Tiger Snake Zebra Mouse Sheep Whale Panda");

  layout.set_columns(8);
  layout.set_soft_wrap(true);
  let op = layout.apply_configuration();
  output.apply(&op);

  assert_eq!(layout.column_count(), 5);

  layout.set_allow_word_breaks(true);
  let op = layout.apply_configuration();
  output.apply(&op);

  assert_eq!(layout.column_count(), 8);
}

#[test]
fn test_get_column_count_updated_when_lines_removed() {
  let (mut layout, mut output) = setup!("This is a test\nHello World\nSanctus Dominus Infernus\n");
  let op = layout.splice_source(27, 24, "");
  output.apply(&op);

  assert_eq!(layout.column_count(), 14);
}

#[test]
fn test_get_column_count_updated_when_lines_added() {
  let (mut layout, mut output) = setup!("This is a test\nHello World\nSanctus Dominus Infernus\n");
  let op = layout.splice_source(27, 0, "Space 1992: Rise of the Chaos Wizards\n");
  output.apply(&op);

  assert_eq!(layout.column_count(), 37);
}

#[test]
fn test_get_column_count_updated_when_lines_expanded() {
  let (mut layout, mut output) = setup!("This is a test\nHello World\nSanctus Dominus Infernus\n");
  let op = layout.splice_source(15, 0, "As Foobar Sayed: ");
  output.apply(&op);

  assert_eq!(layout.column_count(), 28);
}

#[test]
fn test_get_column_count_updated_when_lines_shrinked() {
  let (mut layout, mut output) = setup!("This is a test\nHello World\nSanctus Dominus Infernus\n");
  let op = layout.splice_source(27, 16, "");
  output.apply(&op);

  assert_eq!(layout.column_count(), 14);
}

#[test]
fn test_get_soft_wrap_count() {
  let (mut layout, mut output) = setup!("Horse Tiger Snake Zebra Mouse Sheep Whale Panda");

  layout.set_columns(8);
  layout.set_soft_wrap(true);
  let op = layout.apply_configuration();
  output.apply(&op);

  assert_eq!(layout.soft_wrap_count(), 7);
}

#[test]
fn test_get_soft_wrap_count_does_not_count_last_line() {
  let (mut layout, mut output) = setup!("Horse Tiger Snake Zebra Mouse Sheep Whale Panda");

  layout.set_columns(5);
  layout.set_soft_wrap(true);
  let op = layout.apply_configuration();
  output.apply(&op);

  assert_eq!(layout.soft_wrap_count(), 7);
}

// =============================================================================
// UTF-8 tests
// =============================================================================

#[test]
fn test_read_graphemes_as_one() {
  let (layout, output) = setup!("🇫🇷");

  assert_eq!(output.line_count(), 1);
  assert_eq!(layout.line_slice(0, 0, 1), "🇫🇷");
}

#[test]
fn test_read_grapheme_clusters_as_one() {
  let (layout, output) = setup!("Z̸̞̯̫̬̠̻̲̹̦̖͌̈́̿͒́̈́͛͘͠");

  assert_eq!(output.line_count(), 1);
  assert_eq!(layout.line_slice(0, 0, 1), "Z̸̞̯̫̬̠̻̲̹̦̖͌̈́̿͒́̈́͛͘͠");
}

