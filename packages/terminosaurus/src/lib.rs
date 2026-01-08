//! Terminosaurus - A terminal UI framework with Taffy-powered layout
//!
//! This crate provides a terminal renderer that integrates with the reactive-render
//! virtual DOM system, using Taffy for CSS-like flexbox layout.

pub use crossterm;

pub use simili_react as react;
pub use simili_redux as redux;

pub mod buffer;
pub mod events;
pub mod headless;
pub mod renderer;

pub use buffer::*;
pub use events::*;
pub use renderer::*;
