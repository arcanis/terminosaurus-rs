//! Example: Text input field with focus support.
//!
//! Run with: cargo run -p terminosaurus --example text_input
//!
//! This example demonstrates:
//! - Using the headless TextInput component
//! - Handling value changes via callbacks
//! - Visual feedback for focused state using wrapper styling
//! - Multiline text input with Up/Down arrow navigation
//! - Enter key to insert newlines

use simili_react::{
    BorderStyle, Callback, Color, Display, DivProps, Edges, FlexDirection, JustifyContent, Length, Style, VChild, VNode, component, div, text, use_state
};
use terminosaurus::{
    EventLoop, EventLoopConfig, TerminalRenderer,
    headless::{TextInputProps, TextInputState, text_input},
};

fn app(_props: &()) -> VNode {
    let input_value = use_state(|| String::new());
    let is_focused = use_state(|| false);

    // Handle value changes from the TextInput component
    let on_change = {
        let input_value = input_value.clone();
        Callback::<TextInputState>::new(move |state: &TextInputState| {
            input_value.set(state.value.clone());
        })
    };

    // Handle focus events for visual feedback
    let on_focus = {
        let is_focused = is_focused.clone();
        Callback::new(move |_: &()| {
            is_focused.set(true);
        })
    };

    // Handle blur events for visual feedback
    let on_blur = {
        let is_focused = is_focused.clone();
        Callback::new(move |_: &()| {
            is_focused.set(false);
        })
    };

    // Visual feedback: different border color when focused
    let border_color = if is_focused.get() {
        Color::hex(0x27AE60) // Green when focused
    } else {
        Color::hex(0x7F8C8D) // Gray when not focused
    };

    // Count lines for display
    let line_count = input_value.get().lines().count().max(1);
    let char_count = input_value.get().chars().count();

    div(
        DivProps {
            style: Style {
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: simili_react::AlignItems::Center,
                width: Length::Percent(100.0),
                height: Length::Percent(100.0),
                gap: 1.0,
                ..Default::default()
            },
            ..Default::default()
        },
        vec![
            VChild::new(div(
                DivProps {
                    style: Style {
                        border: Some(BorderStyle::Rounded),
                        border_color: Some(border_color),
                        padding: Edges::horizontal(Length::Px(1.0)),
                        width: Length::Px(50.0),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                vec![
                    VChild::new(
                        // Use the headless TextInput component with custom styling
                        component(
                            TextInputProps {
                                value: input_value.get(),
                                on_change,
                                tab_index: Some(0),
                                on_focus: Some(on_focus),
                                on_blur: Some(on_blur),
                                placeholder: Some("Type here...".to_string()),
                                placeholder_color: Some(Color::hex(0x666666)),
                                cursor_color: Some(Color::hex(0x27AE60)),
                                style: Style {
                                    min_height: Length::Px(5.0),
                                    ..Default::default()
                                },
                            },
                            text_input,
                        )
                    ),
                ],
            )),
            VChild::new(text(format!("Lines: {} | Characters: {}", line_count, char_count))),
            VChild::new(text("Press Esc or Ctrl+C to exit".to_string())),
        ],
    )
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let mut reactive_app = simili_react::App::new(0);
    let mut renderer = TerminalRenderer::new();
    let mut event_loop = EventLoop::new(EventLoopConfig::default());

    let root = component((), app);

    event_loop.run(&mut reactive_app, &mut renderer, root).await
}
