//! Demo application: A mock IRC chat interface.
//!
//! Features:
//! - Channel list sidebar (left)
//! - Virtualized message panel (center) using render_fn
//! - Participant list sidebar (right)  
//! - Input area with placeholder and send button (bottom)
//!
//! Uses simili-redux for state management.

mod components;
mod store;

use simili_react::component;
use terminosaurus::{EventLoop, EventLoopConfig, TerminalRenderer};

use components::app;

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
