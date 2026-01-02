//! Example: Restricted element with border and long lorem ipsum text.
//!
//! Demonstrates text layout with wrapping and scrolling using the monospace-layout engine.
//! Use the mouse wheel to scroll through the content.
//!
//! Run with: cargo run -p terminosaurus --example lorem_ipsum

use simili_react::{
    BorderStyle, Color, DivProps, Edges, Length, Overflow, Style, VChild, VNode, WhiteSpace, component, div, text
};
use terminosaurus::{EventLoop, EventLoopConfig, TerminalRenderer};

const LOREM_IPSUM: &str = "Lorem ipsum dolor sit amet, consectetur adipiscing elit. Sed do eiusmod tempor incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat.

Duis aute irure dolor in reprehenderit in voluptate velit esse cillum dolore eu fugiat nulla pariatur. Excepteur sint occaecat cupidatat non proident, sunt in culpa qui officia deserunt mollit anim id est laborum.

Sed ut perspiciatis unde omnis iste natus error sit voluptatem accusantium doloremque laudantium, totam rem aperiam, eaque ipsa quae ab illo inventore veritatis et quasi architecto beatae vitae dicta sunt explicabo.

Nemo enim ipsam voluptatem quia voluptas sit aspernatur aut odit aut fugit, sed quia consequuntur magni dolores eos qui ratione voluptatem sequi nesciunt. Neque porro quisquam est, qui dolorem ipsum quia dolor sit amet.

At vero eos et accusamus et iusto odio dignissimos ducimus qui blanditiis praesentium voluptatum deleniti atque corrupti quos dolores et quas molestias excepturi sint occaecati cupiditate non provident.";

fn app(_props: &()) -> VNode {
    div(
        DivProps {
            style: Style {
                width: Length::Px(40.0),
                height: Length::Px(10.0),
                border: Some(BorderStyle::Double),
                border_color: Some(Color::hex(0x3498DB)),
                padding: Edges::horizontal(Length::Px(1.0)),
                overflow: Overflow::Scroll,
                white_space: WhiteSpace::PreLine,
                ..Default::default()
            },
            ..Default::default()
        },
        vec![VChild::new(text(LOREM_IPSUM))],
    )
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

