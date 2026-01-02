//! Cell buffer for optimized terminal rendering.
//!
//! Instead of drawing directly to the terminal, we write to a cell buffer.
//! By comparing the current buffer with the previous frame, we generate
//! an optimized set of write operations that only refresh changed cells.

use simili_react::Color;

/// A single cell in the terminal buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    /// The character to display.
    pub char: char,
    /// Foreground (text) color.
    pub fg: Option<Color>,
    /// Background color.
    pub bg: Option<Color>,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            char: ' ',
            fg: None,
            bg: None,
        }
    }
}

impl Cell {
    pub fn new(char: char) -> Self {
        Self {
            char,
            fg: None,
            bg: None,
        }
    }

    pub fn with_fg(mut self, color: Option<Color>) -> Self {
        self.fg = color;
        self
    }

    pub fn with_bg(mut self, color: Option<Color>) -> Self {
        self.bg = color;
        self
    }
}

/// A 2D buffer of cells representing the terminal screen.
#[derive(Clone, Debug)]
pub struct Buffer {
    /// Width of the buffer in columns.
    width: u16,
    /// Height of the buffer in rows.
    height: u16,
    /// The cells, stored in row-major order.
    cells: Vec<Cell>,
}

impl Buffer {
    /// Creates a new buffer filled with empty cells.
    pub fn new(width: u16, height: u16) -> Self {
        let size = (width as usize) * (height as usize);
        Self {
            width,
            height,
            cells: vec![Cell::default(); size],
        }
    }

    /// Returns the width of the buffer.
    pub fn width(&self) -> u16 {
        self.width
    }

    /// Returns the height of the buffer.
    pub fn height(&self) -> u16 {
        self.height
    }

    /// Resizes the buffer, clearing all cells.
    pub fn resize(&mut self, width: u16, height: u16) {
        self.width = width;
        self.height = height;
        let size = (width as usize) * (height as usize);
        self.cells.clear();
        self.cells.resize(size, Cell::default());
    }

    /// Clears the buffer, resetting all cells to default.
    pub fn clear(&mut self) {
        for cell in &mut self.cells {
            *cell = Cell::default();
        }
    }

    /// Returns the index into the cells vector for the given position.
    #[inline]
    fn index(&self, x: u16, y: u16) -> usize {
        (y as usize) * (self.width as usize) + (x as usize)
    }

    /// Gets the cell at the given position.
    pub fn get(&self, x: u16, y: u16) -> Option<&Cell> {
        if x < self.width && y < self.height {
            Some(&self.cells[self.index(x, y)])
        } else {
            None
        }
    }

    /// Gets a mutable reference to the cell at the given position.
    pub fn get_mut(&mut self, x: u16, y: u16) -> Option<&mut Cell> {
        if x < self.width && y < self.height {
            let idx = self.index(x, y);
            Some(&mut self.cells[idx])
        } else {
            None
        }
    }

    /// Sets a cell at the given position.
    pub fn set(&mut self, x: u16, y: u16, cell: Cell) {
        if x < self.width && y < self.height {
            let idx = self.index(x, y);
            self.cells[idx] = cell;
        }
    }

    /// Sets a character at the given position, preserving colors.
    pub fn set_char(&mut self, x: u16, y: u16, char: char) {
        if let Some(cell) = self.get_mut(x, y) {
            cell.char = char;
        }
    }

    /// Fills a rectangular region with a cell.
    pub fn fill_rect(&mut self, x: u16, y: u16, width: u16, height: u16, cell: Cell) {
        for row in y..(y + height).min(self.height) {
            for col in x..(x + width).min(self.width) {
                self.set(col, row, cell);
            }
        }
    }

    /// Writes a string at the given position with the specified colors.
    /// Returns the number of characters written.
    pub fn write_str(&mut self, x: u16, y: u16, text: &str, fg: Option<Color>, bg: Option<Color>) -> u16 {
        let mut col = x;
        for ch in text.chars() {
            if col >= self.width {
                break;
            }
            self.set(col, y, Cell { char: ch, fg, bg });
            col += 1;
        }
        col - x
    }

    /// Computes the differences between this buffer and another.
    /// Returns a list of changes needed to transform `other` into `self`.
    pub fn diff<'a>(&'a self, other: &'a Buffer) -> BufferDiff<'a> {
        BufferDiff::new(other, self)
    }
}

/// Represents the differences between two buffers.
pub struct BufferDiff<'a> {
    old: &'a Buffer,
    new: &'a Buffer,
}

impl<'a> BufferDiff<'a> {
    fn new(old: &'a Buffer, new: &'a Buffer) -> Self {
        Self { old, new }
    }

    /// Returns an iterator over the changed cells.
    pub fn changes(&self) -> impl Iterator<Item = CellChange> + '_ {
        let width = self.new.width;
        let height = self.new.height;

        (0..height).flat_map(move |y| {
            (0..width).filter_map(move |x| {
                let new_cell = self.new.get(x, y)?;
                let old_cell = self.old.get(x, y);

                // If old buffer is smaller or cell changed, emit a change
                if old_cell != Some(new_cell) {
                    Some(CellChange {
                        x,
                        y,
                        cell: *new_cell,
                    })
                } else {
                    None
                }
            })
        })
    }
}

/// A single cell change.
#[derive(Clone, Copy, Debug)]
pub struct CellChange {
    pub x: u16,
    pub y: u16,
    pub cell: Cell,
}

/// Groups consecutive cell changes on the same row with the same style
/// for more efficient rendering.
#[derive(Clone, Debug)]
pub struct RenderSpan {
    pub x: u16,
    pub y: u16,
    pub fg: Option<Color>,
    pub bg: Option<Color>,
    pub text: String,
}

/// Optimizes a list of cell changes into render spans.
/// Consecutive cells on the same row with the same colors are grouped together.
pub fn optimize_changes(changes: impl Iterator<Item = CellChange>) -> Vec<RenderSpan> {
    let mut spans: Vec<RenderSpan> = Vec::new();
    
    for change in changes {
        // Try to extend the last span if possible
        let can_extend = spans.last().map_or(false, |span| {
            span.y == change.y
                && span.x + span.text.len() as u16 == change.x
                && span.fg == change.cell.fg
                && span.bg == change.cell.bg
        });

        if can_extend {
            spans.last_mut().unwrap().text.push(change.cell.char);
        } else {
            spans.push(RenderSpan {
                x: change.x,
                y: change.y,
                fg: change.cell.fg,
                bg: change.cell.bg,
                text: change.cell.char.to_string(),
            });
        }
    }

    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_buffer_new() {
        let buf = Buffer::new(80, 24);
        assert_eq!(buf.width(), 80);
        assert_eq!(buf.height(), 24);
        assert_eq!(buf.get(0, 0), Some(&Cell::default()));
    }

    #[test]
    fn test_buffer_set_get() {
        let mut buf = Buffer::new(10, 10);
        let cell = Cell::new('X').with_fg(Some(Color::RED));
        buf.set(5, 5, cell);
        assert_eq!(buf.get(5, 5), Some(&cell));
    }

    #[test]
    fn test_buffer_diff() {
        let old = Buffer::new(10, 10);
        let mut new = Buffer::new(10, 10);

        new.set(0, 0, Cell::new('A'));
        new.set(1, 0, Cell::new('B'));
        new.set(5, 5, Cell::new('X'));

        let changes: Vec<_> = new.diff(&old).changes().collect();
        assert_eq!(changes.len(), 3);
    }

    #[test]
    fn test_optimize_changes() {
        let changes = vec![
            CellChange { x: 0, y: 0, cell: Cell::new('H') },
            CellChange { x: 1, y: 0, cell: Cell::new('e') },
            CellChange { x: 2, y: 0, cell: Cell::new('l') },
            CellChange { x: 3, y: 0, cell: Cell::new('l') },
            CellChange { x: 4, y: 0, cell: Cell::new('o') },
        ];

        let spans = optimize_changes(changes.into_iter());
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].text, "Hello");
    }
}

