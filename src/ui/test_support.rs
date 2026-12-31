//! Test helpers: render a widget into an in-memory buffer and read it back.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

/// Renders `widget` into a fresh `width` x `height` buffer.
pub fn render(widget: impl Widget, width: u16, height: u16) -> Buffer {
    let area = Rect::new(0, 0, width, height);
    let mut buffer = Buffer::empty(area);
    widget.render(area, &mut buffer);
    buffer
}

/// The text of one buffer row, trailing spaces kept.
pub fn row(buffer: &Buffer, y: u16) -> String {
    (0..buffer.area.width)
        .map(|x| buffer[(x, y)].symbol().to_string())
        .collect()
}

/// All rows joined by newlines.
pub fn text(buffer: &Buffer) -> String {
    (0..buffer.area.height)
        .map(|y| row(buffer, y))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Style of the first cell whose symbol is `symbol`, scanning row by row.
pub fn style_of(buffer: &Buffer, symbol: &str) -> Option<Style> {
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            let cell = &buffer[(x, y)];
            if cell.symbol() == symbol {
                return Some(cell.style());
            }
        }
    }
    None
}

/// Column of the first cell in row `y` whose symbol is `symbol`.
pub fn column_of(buffer: &Buffer, y: u16, symbol: &str) -> Option<u16> {
    (0..buffer.area.width).find(|x| buffer[(*x, y)].symbol() == symbol)
}
