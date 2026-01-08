//! Headless text input component.
//!
//! A minimal text input that handles keyboard events and cursor management.
//! Styling should be applied by wrapping this component.

use simili_react::{
    Callback, Color, DivProps, Edges, KeyCode, KeyEvent, KeyModifiers, Length, Position, Style,
    VChild, VNode, WhiteSpace, component, div, text, use_layout_effect, use_node_ref, use_state,
};

/// Props for the headless TextInput component.
#[derive(Clone)]
pub struct TextInputProps {
    /// The current value of the input.
    pub value: String,
    /// Callback when the value changes. Receives the new TextInputState.
    pub on_change: Callback<TextInputState>,
    /// Tab index for focus ordering. Defaults to 0.
    pub tab_index: Option<i32>,
    /// Callback when the input gains focus.
    pub on_focus: Option<Callback>,
    /// Callback when the input loses focus.
    pub on_blur: Option<Callback>,
    /// Additional style to apply to the input container.
    pub style: Style,
    /// Cursor color when focused. Defaults to white.
    pub cursor_color: Option<Color>,
    /// Placeholder text shown when value is empty.
    pub placeholder: Option<String>,
    /// Placeholder text color.
    pub placeholder_color: Option<Color>,
}

impl Default for TextInputProps {
    fn default() -> Self {
        Self {
            value: String::new(),
            on_change: Callback::new(|_: &TextInputState| {}),
            tab_index: Some(0),
            on_focus: None,
            on_blur: None,
            style: Style::default(),
            cursor_color: None,
            placeholder: None,
            placeholder_color: None,
        }
    }
}

/// State passed to the on_change callback.
#[derive(Clone, Debug)]
pub struct TextInputState {
    pub value: String,
    pub cursor_position: usize,
}

/// Headless text input component.
///
/// This component handles:
/// - Character input
/// - Backspace/Delete key handling
/// - Arrow key cursor movement (including Up/Down for multiline)
/// - Home/End key handling (line-aware in multiline mode)
/// - Ctrl+Home/End for document start/end
///
/// The component has minimal styling - only `min_height: 1` to ensure it's visible.
/// All other styling should be provided via the `style` prop or by wrapping the component.
pub fn text_input(props: &TextInputProps) -> VNode {
    let cursor_pos = use_state(|| props.value.len());
    let is_focused = use_state(|| false);
    let node_ref = use_node_ref();
    // Store cursor (x, y) position, computed via layout effect
    let cursor_xy = use_state(|| (0usize, 0usize));

    // Clamp cursor position to valid range
    let value_len = props.value.chars().count();
    let current_cursor = cursor_pos.get().min(value_len);

    // Use layout effect to compute cursor position after layout
    use_layout_effect(
        node_ref.clone(),
        {
            let cursor_xy = cursor_xy.clone();
            let current_cursor = current_cursor;
            move |layout| {
                if let Some(ref text_layout) = layout.text_layout {
                    let pos = text_layout.offset_to_position(current_cursor);
                    cursor_xy.set(pos);
                }
            }
        },
        current_cursor, // Re-run when cursor position changes
    );

    let on_change = props.on_change.clone();
    let value = props.value.clone();

    // Handle keydown events
    let on_keydown = {
        let cursor_pos = cursor_pos.clone();
        let value = value.clone();
        let on_change = on_change.clone();
        let node_ref = node_ref.clone();

        Callback::<KeyEvent>::new(move |event: &KeyEvent| {
            let chars: Vec<char> = value.chars().collect();
            let mut new_chars = chars.clone();
            let mut new_cursor = cursor_pos.get().min(new_chars.len());

            match event.code {
                KeyCode::Char(c) => {
                    // Insert character at cursor position
                    if new_cursor >= new_chars.len() {
                        new_chars.push(c);
                    } else {
                        new_chars.insert(new_cursor, c);
                    }
                    new_cursor += 1;
                },

                KeyCode::Backspace => {
                    // Delete character before cursor
                    if new_cursor > 0 {
                        new_chars.remove(new_cursor - 1);
                        new_cursor -= 1;
                    }
                },

                KeyCode::Delete => {
                    // Delete character at cursor
                    if new_cursor < new_chars.len() {
                        new_chars.remove(new_cursor);
                    }
                },

                KeyCode::Left => {
                    // Move cursor left
                    if new_cursor > 0 {
                        if event.modifiers.contains(KeyModifiers::CONTROL) {
                            // Move to previous word boundary
                            new_cursor = find_prev_word_boundary(&new_chars, new_cursor);
                        } else {
                            new_cursor -= 1;
                        }
                    }
                },

                KeyCode::Right => {
                    // Move cursor right
                    if new_cursor < new_chars.len() {
                        if event.modifiers.contains(KeyModifiers::CONTROL) {
                            // Move to next word boundary
                            new_cursor = find_next_word_boundary(&new_chars, new_cursor);
                        } else {
                            new_cursor += 1;
                        }
                    }
                },

                KeyCode::Up => {
                    // Move cursor up one line using text layout
                    if let Some(text_layout) = node_ref.text_layout() {
                        let (x, y) = text_layout.offset_to_position(new_cursor);
                        if y > 0 {
                            new_cursor = text_layout.position_to_offset(x, y - 1);
                        }
                    }
                },

                KeyCode::Down => {
                    // Move cursor down one line using text layout
                    if let Some(text_layout) = node_ref.text_layout() {
                        let (x, y) = text_layout.offset_to_position(new_cursor);
                        if y + 1 < text_layout.row_count {
                            new_cursor = text_layout.position_to_offset(x, y + 1);
                        }
                    }
                },

                KeyCode::Home => {
                    if event.modifiers.contains(KeyModifiers::CONTROL) {
                        // Ctrl+Home: go to document start
                        new_cursor = 0;
                    } else if let Some(text_layout) = node_ref.text_layout() {
                        // Home: go to start of current line
                        let (_, y) = text_layout.offset_to_position(new_cursor);
                        new_cursor = text_layout.position_to_offset(0, y);
                    } else {
                        new_cursor = 0;
                    }
                },

                KeyCode::End => {
                    if event.modifiers.contains(KeyModifiers::CONTROL) {
                        // Ctrl+End: go to document end
                        new_cursor = new_chars.len();
                    } else if let Some(text_layout) = node_ref.text_layout() {
                        // End: go to end of current line
                        let (_, y) = text_layout.offset_to_position(new_cursor);
                        if y < text_layout.lines.len() {
                            let line_len = text_layout.lines[y].text.chars().count();
                            new_cursor = text_layout.position_to_offset(line_len, y);
                        }
                    } else {
                        new_cursor = new_chars.len();
                    }
                },

                KeyCode::Enter => {
                    // Insert newline character
                    if new_cursor >= new_chars.len() {
                        new_chars.push('\n');
                    } else {
                        new_chars.insert(new_cursor, '\n');
                    }
                    new_cursor += 1;
                },

                _ => return,
            }

            // Update cursor position
            cursor_pos.set(new_cursor);

            // Call on_change with the new state
            let new_value: String = new_chars.into_iter().collect();
            on_change.call(&TextInputState {
                value: new_value,
                cursor_position: new_cursor,
            });
        })
    };

    // Handle focus
    let on_focus = {
        let is_focused = is_focused.clone();
        let user_on_focus = props.on_focus.clone();
        Callback::new(move |_: &()| {
            is_focused.set(true);
            if let Some(ref cb) = user_on_focus {
                cb.call(&());
            }
        })
    };

    // Handle blur
    let on_blur = {
        let is_focused = is_focused.clone();
        let user_on_blur = props.on_blur.clone();
        Callback::new(move |_: &()| {
            is_focused.set(false);
            if let Some(ref cb) = user_on_blur {
                cb.call(&());
            }
        })
    };

    // Build the style with minimal required properties
    let mut style = props.style.clone();
    style.min_height = Length::Px(1.0);

    // Container needs relative positioning for absolute cursor
    style.position = Position::Relative;

    let focused = is_focused.get();
    let cursor_color = props.cursor_color.unwrap_or(Color::hex(0xFFFFFF));

    // Determine display text
    let display_text = if value.is_empty() {
        props.placeholder.clone().unwrap_or_default()
    } else {
        value.clone()
    };

    let text_color = if value.is_empty() {
        props.placeholder_color
    } else {
        None
    };

    // Get cursor position from layout effect state
    let (cursor_x, cursor_y) = cursor_xy.get();

    // Build children: text content + cursor (if focused)
    let mut children = vec![VChild::new(div(
        DivProps {
            style: Style {
                color: text_color,
                white_space: WhiteSpace::PreWrap,
                width: Length::Percent(100.0),
                flex_grow: 1.0,
                ..Default::default()
            },
            ..Default::default()
        },
        vec![VChild::new(text(display_text))],
    ))];

    // Add cursor when focused
    if focused {
        children.push(VChild::new(div(
            DivProps {
                style: Style {
                    position: Position::Absolute,
                    inset: Edges {
                        top: Length::Px(cursor_y as f32),
                        left: Length::Px(cursor_x as f32),
                        ..Default::default()
                    },
                    width: Length::Px(1.0),
                    height: Length::Px(1.0),
                    background_color: Some(cursor_color),
                    ..Default::default()
                },
                ..Default::default()
            },
            vec![],
        )));
    }

    div(
        DivProps {
            tab_index: props.tab_index,
            on_keydown: Some(on_keydown),
            on_focus: Some(on_focus),
            on_blur: Some(on_blur),
            node_ref: Some(node_ref),
            cursor_offset: Some(current_cursor),
            style,
            ..Default::default()
        },
        children,
    )
}

/// Creates a TextInput component VNode.
pub fn text_input_component(props: TextInputProps) -> VNode {
    component(props, text_input)
}

/// Find the previous word boundary from the given position.
fn find_prev_word_boundary(chars: &[char], pos: usize) -> usize {
    if pos == 0 {
        return 0;
    }

    let mut i = pos - 1;

    // Skip any whitespace
    while i > 0 && chars[i].is_whitespace() {
        i -= 1;
    }

    // Find the start of the word
    while i > 0 && !chars[i - 1].is_whitespace() {
        i -= 1;
    }

    i
}

/// Find the next word boundary from the given position.
fn find_next_word_boundary(chars: &[char], pos: usize) -> usize {
    let len = chars.len();

    if pos >= len {
        return len;
    }

    let mut i = pos;

    // Skip current word
    while i < len && !chars[i].is_whitespace() {
        i += 1;
    }

    // Skip whitespace
    while i < len && chars[i].is_whitespace() {
        i += 1;
    }

    i
}
