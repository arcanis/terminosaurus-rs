//! Message panel component with virtualized rendering.

use std::sync::Arc;

use simili_react::{
    use_effect, use_sync_state, AlignSelf, BorderStyle, Color, DivProps, Edges, FlexDirection,
    Length, Overflow, Position, RenderChar, RenderFn, Style, VChild, VNode, div, text,
};
use simili_redux::use_selector;

use crate::store::{Action, AppState, Message};

/// Message panel showing chat messages with virtualized rendering.
pub fn message_panel(_props: &()) -> VNode {
    let messages = use_selector::<AppState, Action, _, _>(|state| state.messages.clone());
    let selected_channel = use_selector::<AppState, Action, _, _>(|state| {
        state.channels.get(state.selected_channel)
            .map(|c| c.name.clone())
            .unwrap_or_default()
    });

    // Track scroll position and message count for auto-scroll
    let scroll_y = use_sync_state(|| 0.0f32);
    let prev_message_count = use_sync_state(|| messages.len());
    let message_count = messages.len();

    // Auto-scroll to bottom when new messages arrive if we were already at bottom
    use_effect(
        {
            let scroll_y = scroll_y.clone();
            let prev_message_count = prev_message_count.clone();
            let current_count = message_count;
            
            move |_cancellation| async move {
                let prev_count = prev_message_count.get();
                let current_scroll = scroll_y.get();
                
                if current_count > prev_count {
                    // Check if we were at bottom (within 10 rows of the previous max)
                    // We estimate max scroll as prev_count - 1 (assuming visible height ~1)
                    let estimated_max_scroll = (prev_count as f32 - 1.0).max(0.0);
                    let was_at_bottom = current_scroll >= (estimated_max_scroll - 10.0).max(0.0);
                    
                    if was_at_bottom {
                        // Scroll to bottom: use a large value that will be clamped to actual max
                        // The renderer will clamp this to content_height - visible_height
                        scroll_y.set(current_count as f32 * 100.0);
                    }
                }
                
                prev_message_count.set(current_count);
            }
        },
        (message_count,),
    );

    // Create render function for virtualized message display
    let render_fn = create_message_render_fn(messages);

    div(
        DivProps {
            style: Style {
                flex_direction: FlexDirection::Column,
                flex_grow: 1.0,
                align_self: AlignSelf::Stretch,
                background_color: Some(Color::hex(0x1a1a2e)),
                border: Some(BorderStyle::Single),
                border_color: Some(Color::hex(0x0f3460)),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![
            // Channel name header
            VChild::new(div(
                DivProps {
                    style: Style {
                        margin: Edges::down(Length::Px(1.0)),
                        padding: simili_react::Edges::horizontal(Length::Px(1.0)),
                        background_color: Some(Color::hex(0x16213e)),
                        color: Some(Color::hex(0xe94560)),
                        height: Length::Px(1.0),
                        width: Length::Percent(100.0),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                vec![VChild::new(text(selected_channel))],
            )),
            VChild::new(div(
                DivProps {
                    style: Style {
                        position: Position::Relative,
                        flex_grow: 1.0,
                        ..Default::default()
                    },
                    ..Default::default()
                },
                vec![
                    VChild::new(div(
                        DivProps {
                            style: Style {
                                position: Position::Absolute,
                                inset: Edges::all(Length::Px(0.0)),
                                overflow: Overflow::Scroll,
                                ..Default::default()
                            },
                            scroll_y: Some(scroll_y.get()),
                            ..Default::default()
                        },
                        vec![
                            // Inner content with explicit height based on message count
                            VChild::new(div(
                                DivProps {
                                    style: Style {
                                        // Each message takes 1 row, minimum 1 row for empty state
                                        height: Length::Px((message_count.max(1)) as f32),
                                        width: Length::Percent(100.0),
                                        ..Default::default()
                                    },
                                    render_fn: Some(render_fn),
                                    ..Default::default()
                                },
                                vec![],
                            )),
                        ],
                    )),
                ],
            )),
        ],
    )
}

/// Create a render function that virtualizes message display.
fn create_message_render_fn(messages: Arc<Vec<Message>>) -> RenderFn {
    RenderFn::new(move |row, _column, count, _content_width, _content_height| {
        // Row directly corresponds to message index (scrolling is handled by scroll offset)
        let message_index = row;
        
        if message_index >= messages.len() {
            // Empty row - fill with spaces
            return (0..count)
                .map(|_| RenderChar::new(' '))
                .collect();
        }

        let message = &messages[message_index];
        
        // Format the message line: [HH:MM] <sender> content
        let formatted = format!(
            "[{}] <{}> {}",
            message.timestamp,
            message.sender,
            message.content
        );

        // Create render chars with appropriate colors
        let mut chars: Vec<RenderChar> = Vec::with_capacity(count);
        let mut char_iter = formatted.chars();
        let mut in_timestamp = false;
        let mut in_sender = false;
        let mut pos = 0;

        for _ in 0..count {
            if let Some(c) = char_iter.next() {
                let color = determine_char_color(c, pos, &formatted, &mut in_timestamp, &mut in_sender, &message.sender);
                chars.push(RenderChar::new(c).with_fg(color));
                pos += 1;
            } else {
                // Pad with spaces
                chars.push(RenderChar::new(' '));
            }
        }

        chars
    })
}

/// Determine the color for a character based on its position in the message.
fn determine_char_color(
    c: char,
    pos: usize,
    _formatted: &str,
    in_timestamp: &mut bool,
    in_sender: &mut bool,
    sender: &str,
) -> Color {
    // Track sections
    if c == '[' && pos == 0 {
        *in_timestamp = true;
    }
    if c == ']' && *in_timestamp {
        *in_timestamp = false;
        return Color::hex(0x666666); // Timestamp color
    }
    if c == '<' && !*in_timestamp {
        *in_sender = true;
    }
    if c == '>' && *in_sender {
        *in_sender = false;
        return sender_color(sender);
    }

    if *in_timestamp || (pos > 0 && pos < 7) {
        Color::hex(0x666666) // Gray for timestamp
    } else if *in_sender {
        sender_color(sender)
    } else {
        Color::hex(0xcccccc) // Default message color
    }
}

/// Get a consistent color for a sender based on their name.
fn sender_color(sender: &str) -> Color {
    // Simple hash-based color selection
    let hash: u32 = sender.bytes().fold(0u32, |acc, b| acc.wrapping_add(b as u32).wrapping_mul(31));
    
    let colors = [
        Color::hex(0xe94560), // Red
        Color::hex(0x00ff88), // Green
        Color::hex(0x00b4d8), // Cyan
        Color::hex(0xffd60a), // Yellow
        Color::hex(0xf72585), // Pink
        Color::hex(0x7209b7), // Purple
        Color::hex(0x4cc9f0), // Light blue
        Color::hex(0xff9f1c), // Orange
    ];
    
    colors[(hash as usize) % colors.len()]
}

