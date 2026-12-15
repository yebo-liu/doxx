//! Builds one screen line from styled pieces, recording a cell per grapheme.

use ratatui::{style::Style, text::Span};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use super::{Cell, LineKind, VLine};

/// Accumulates styled text for one screen line. Graphemes past `limit` columns
/// are dropped, so a line never draws (or puts the cursor) outside the column.
pub struct LineBuilder {
    spans: Vec<Span<'static>>,
    cells: Vec<Cell>,
    col: u16,
    limit: u16,
}

impl LineBuilder {
    pub fn new(limit: u16) -> Self {
        Self {
            spans: Vec::new(),
            cells: Vec::new(),
            col: 0,
            limit,
        }
    }

    /// Append `text`. `ch` is the source char index of its first char (None for
    /// decoration such as bullets or borders); later graphemes advance it by
    /// their char count.
    pub fn push(&mut self, text: &str, style: Style, ch: Option<usize>) {
        let mut ch = ch;
        for g in text.graphemes(true) {
            self.push_grapheme(g, style, ch);
            ch = ch.map(|c| c + g.chars().count());
        }
    }

    /// Append one grapheme cluster.
    pub fn push_grapheme(&mut self, g: &str, style: Style, ch: Option<usize>) {
        let width = g.width().min(u8::MAX as usize) as u16;
        if self.col + width > self.limit {
            return;
        }
        self.cells.push(Cell {
            col: self.col,
            width: width as u8,
            ch,
            c: g.chars().next().unwrap_or(' '),
        });
        self.col += width;
        match self.spans.last_mut() {
            Some(last) if last.style == style => last.content.to_mut().push_str(g),
            _ => self.spans.push(Span::styled(g.to_string(), style)),
        }
    }

    /// Append spaces up to `col` (decoration, no source).
    pub fn pad_to(&mut self, col: u16, style: Style) {
        while self.col < col.min(self.limit) {
            self.push_grapheme(" ", style, None);
        }
    }

    /// Finish the line. Trailing decoration spaces get no cells, so `$` and the
    /// cursor stop at the last visible character.
    pub fn finish(mut self, kind: LineKind, block: Option<usize>) -> VLine {
        while matches!(self.cells.last(), Some(c) if c.ch.is_none() && c.c == ' ') {
            self.cells.pop();
        }
        VLine {
            spans: self.spans,
            kind,
            block,
            cells: self.cells,
        }
    }
}
