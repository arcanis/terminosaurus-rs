//! Example: Button that changes text on click.
//!
//! Run with: cargo run -p terminosaurus --example button_click

use simili_jsx::{div, t};
use simili_react::{AlignItems, BorderStyle, Callback, Display, JustifyContent, MouseEvent, VNode, component, use_state};
use terminosaurus::{EventLoop, EventLoopConfig, TerminalRenderer};

const MESSAGES: &[&str] = &[
    "Click me!",
    "Clicked once!",
    "Clicked twice!",
    "Keep going...",
    "You're persistent!",
    "Almost there...",
    "One more time!",
    "Okay, you win!",
];

fn app(_props: &()) -> VNode {
    let click_count
        = use_state(|| 0usize);

    let on_click = {
        let click_count = click_count.clone();
        Callback::<MouseEvent>::new(move |_| click_count.update(|n| n + 1))
    };

    let message_index
        = click_count.get().min(MESSAGES.len() - 1);
    let message
        = MESSAGES[message_index];

    div!{display={Display::Flex} width={100%} align_items={AlignItems::Center} justify_content={JustifyContent::Center} {
        div!{on_click={Some(on_click)} border={BorderStyle::Rounded} border_color={#0x2980B9} padding_left={1} padding_right={1} justify_content={JustifyContent::Center} {
            t!{message.to_string()}
        }}
    }}
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let mut reactive_app
        = simili_react::App::new(0);
    let mut renderer
        = TerminalRenderer::new();
    let mut event_loop
        = EventLoop::new(EventLoopConfig::default());

    let root
        = component((), app);

    event_loop.run(&mut reactive_app, &mut renderer, root).await
}
