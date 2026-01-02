//! Event types for terminal input handling.

use crossterm::event::{KeyCode, KeyModifiers, MouseButton, MouseEventKind};

/// A position in terminal coordinates (column, row).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerminalPosition {
    pub column: u16,
    pub row: u16,
}

impl TerminalPosition {
    pub fn new(column: u16, row: u16) -> Self {
        Self { column, row }
    }
}

/// Mouse event with position and button information.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MouseEvent {
    pub kind: MouseEventKind,
    pub position: TerminalPosition,
    pub modifiers: KeyModifiers,
}

/// Keyboard event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    pub code: KeyCode,
    pub modifiers: KeyModifiers,
}

/// Terminal resize event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResizeEvent {
    pub columns: u16,
    pub rows: u16,
}

/// All possible input events from the terminal.
#[derive(Clone, Debug)]
pub enum InputEvent {
    /// Keyboard input
    Key(KeyEvent),
    /// Mouse input (click, scroll, move)
    Mouse(MouseEvent),
    /// Terminal was resized
    Resize(ResizeEvent),
    /// Focus gained
    FocusGained,
    /// Focus lost
    FocusLost,
    /// Request to quit the application
    Quit,
}

impl From<crossterm::event::Event> for InputEvent {
    fn from(event: crossterm::event::Event) -> Self {
        match event {
            crossterm::event::Event::Key(key) => InputEvent::Key(KeyEvent {
                code: key.code,
                modifiers: key.modifiers,
            }),
            crossterm::event::Event::Mouse(mouse) => InputEvent::Mouse(MouseEvent {
                kind: mouse.kind,
                position: TerminalPosition::new(mouse.column, mouse.row),
                modifiers: mouse.modifiers,
            }),
            crossterm::event::Event::Resize(cols, rows) => {
                InputEvent::Resize(ResizeEvent { columns: cols, rows })
            }
            crossterm::event::Event::FocusGained => InputEvent::FocusGained,
            crossterm::event::Event::FocusLost => InputEvent::FocusLost,
            crossterm::event::Event::Paste(_) => {
                // TODO: Handle paste events
                InputEvent::Key(KeyEvent {
                    code: KeyCode::Null,
                    modifiers: KeyModifiers::NONE,
                })
            }
        }
    }
}

impl InputEvent {
    /// Returns true if this is a click event at the given position.
    pub fn is_click_at(&self, x: u16, y: u16, width: u16, height: u16) -> bool {
        if let InputEvent::Mouse(mouse) = self {
            if let MouseEventKind::Down(MouseButton::Left) = mouse.kind {
                let pos = mouse.position;
                return pos.column >= x
                    && pos.column < x + width
                    && pos.row >= y
                    && pos.row < y + height;
            }
        }
        false
    }
}

