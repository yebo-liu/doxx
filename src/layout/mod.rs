//! Screen-line layout of a document.
//!
//! [`DocLayout::build`] turns a [`Document`] into the lines drawn for a given
//! text width. Every line remembers which text block it shows and, per
//! grapheme, which source character, so the cursor, search, selection and
//! saved positions can move between screen coordinates ([`Pos`]) and source
//! coordinates ([`TextPos`]). Source positions survive a relayout.

mod build;
mod line;
pub mod search;
#[cfg(test)]
pub mod test_util;
mod wrap;

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use ratatui::text::Span;
use serde::{Deserialize, Serialize};

use crate::document::Document;

pub use search::{search, Match, Query};

/// A position in source text: char index `ch` in the text of block `block`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub struct TextPos {
    pub block: usize,
    pub ch: usize,
}

/// A screen position in layout coordinates: line index and display column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Pos {
    pub line: usize,
    pub col: u16,
}

/// One drawn grapheme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    /// Display column where it starts.
    pub col: u16,
    /// Display width (2 for CJK).
    pub width: u8,
    /// Source char index in the line's block; None for decoration.
    pub ch: Option<usize>,
    /// First char of the grapheme.
    pub c: char,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Text,
    Blank,
    Rule,
    /// Row `row` of figure `figure` (an index into [`DocLayout::figures`]).
    Figure {
        figure: usize,
        row: u16,
    },
}

#[derive(Debug, Clone)]
pub struct VLine {
    pub spans: Vec<Span<'static>>,
    pub kind: LineKind,
    pub block: Option<usize>,
    pub cells: Vec<Cell>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    Heading(u8),
    Paragraph,
    ListItem,
    TableRow,
    Caption,
    Code,
    TextBox,
    Equation,
    Figure,
}

/// A unit of text: a paragraph, heading, list item, table row, ...
// `kind` and `text` are read by tests and by the review sidebar (later parts).
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct Block {
    pub element: usize,
    pub kind: BlockKind,
    /// Plain, unwrapped text (what yank and search see).
    pub text: String,
    /// `text` as chars, for char-indexed access.
    pub chars: Vec<char>,
    /// Length of `text` in chars.
    pub len: usize,
    /// Lines that show this block.
    pub lines: Range<usize>,
    /// False for table rows after the first row of their table, so `{` `}`
    /// treat a table as one paragraph.
    pub para_start: bool,
    /// Inside a closed fold: `lines` is empty, at the closed heading's first line.
    pub hidden: bool,
}

// `level`, `element` and `block` are for folds and the sidebar (later parts).
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct HeadingRef {
    pub line: usize,
    pub level: u8,
    pub title: String,
    pub element: usize,
    pub block: usize,
}

#[derive(Debug, Clone)]
pub struct FigureRef {
    pub first_line: usize,
    pub rows: u16,
    pub element: usize,
}

#[derive(Debug, Clone, Default)]
pub struct LayoutOptions {
    /// Use document and theme colours.
    pub color: bool,
    /// Rows for each figure that can be drawn, by element index. Figures not
    /// listed are shown as a caption line only.
    pub figure_rows: HashMap<usize, u16>,
    /// Element indices of headings whose section is folded (closed).
    pub folds: HashSet<usize>,
}

/// A heading's section: the heading and every element up to the next heading
/// of the same or a higher level. Listed whatever the folds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Section {
    /// Element index of the heading.
    pub element: usize,
    pub level: u8,
    /// First element after the section (exclusive end).
    pub end: usize,
    /// The heading's block.
    pub block: usize,
}

#[derive(Debug, Clone, Default)]
pub struct DocLayout {
    pub width: u16,
    pub lines: Vec<VLine>,
    pub blocks: Vec<Block>,
    /// Element index to its first line.
    pub element_first_line: Vec<usize>,
    pub headings: Vec<HeadingRef>,
    pub figures: Vec<FigureRef>,
    /// Every heading's section, in document order.
    pub sections: Vec<Section>,
}

impl DocLayout {
    /// Lay out `doc` for a text column `width` columns wide.
    pub fn build(doc: &Document, width: u16, opts: &LayoutOptions) -> DocLayout {
        build::build(doc, width, opts)
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    pub fn last_line(&self) -> usize {
        self.lines.len().saturating_sub(1)
    }

    /// Index of the cell at or left of `p.col` on `p.line`.
    pub fn cell_index(&self, p: Pos) -> Option<usize> {
        let cells = &self.lines.get(p.line)?.cells;
        if cells.is_empty() {
            return None;
        }
        let i = cells.partition_point(|c| c.col <= p.col);
        Some(i.saturating_sub(1))
    }

    /// The cell start on `line` nearest at or left of `want_col` (column 0 for
    /// a line without cells).
    pub fn snap(&self, line: usize, want_col: u16) -> Pos {
        let line = line.min(self.last_line());
        let col = self
            .cell_index(Pos {
                line,
                col: want_col,
            })
            .map(|i| self.lines[line].cells[i].col)
            .unwrap_or(0);
        Pos { line, col }
    }

    /// Screen position of a source position. Out-of-range values are clamped;
    /// a char without a cell (a space dropped at a wrap) maps to the cell
    /// before it.
    pub fn screen_pos(&self, t: TextPos) -> Pos {
        let Some(block) = self
            .blocks
            .get(t.block.min(self.blocks.len().saturating_sub(1)))
        else {
            return Pos::default();
        };
        let mut best: Option<(usize, Pos)> = None;
        let mut first: Option<(usize, Pos)> = None;
        for line in block.lines.clone() {
            for cell in &self.lines[line].cells {
                if let Some(ch) = cell.ch {
                    let p = Pos {
                        line,
                        col: cell.col,
                    };
                    if first.is_none_or(|(f, _)| ch < f) {
                        first = Some((ch, p));
                    }
                    if ch <= t.ch && best.is_none_or(|(b, _)| ch >= b) {
                        best = Some((ch, p));
                    }
                }
            }
        }
        best.or(first).map(|(_, p)| p).unwrap_or(Pos {
            line: block.lines.start,
            col: 0,
        })
    }

    /// Source position nearest to a screen position. Lines without a block
    /// (blank lines, rules) map to the end of the block above, or the start of
    /// the block below when there is none above.
    pub fn text_pos(&self, p: Pos) -> TextPos {
        if self.lines.is_empty() {
            return TextPos::default();
        }
        let line = p.line.min(self.last_line());
        let v = &self.lines[line];
        if let Some(block) = v.block {
            let at = self
                .cell_index(Pos { line, col: p.col })
                .and_then(|i| v.cells[..=i].iter().rev().find_map(|c| c.ch));
            let ch = at
                .or_else(|| v.cells.iter().find_map(|c| c.ch))
                .unwrap_or(0);
            return TextPos { block, ch };
        }
        if let Some(block) = self.lines[..line].iter().rev().find_map(|v| v.block) {
            return TextPos {
                block,
                ch: self.blocks[block].len.saturating_sub(1),
            };
        }
        let block = self.lines[line..].iter().find_map(|v| v.block).unwrap_or(0);
        TextPos { block, ch: 0 }
    }

    /// The last heading at or above `line`.
    pub fn heading_at(&self, line: usize) -> Option<&HeadingRef> {
        let i = self.headings.partition_point(|h| h.line <= line);
        i.checked_sub(1).map(|i| &self.headings[i])
    }

    /// The figure drawn on `line`, with its index.
    pub fn figure_at(&self, line: usize) -> Option<(usize, &FigureRef)> {
        match self.lines.get(line)?.kind {
            LineKind::Figure { figure, .. } => Some((figure, &self.figures[figure])),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::test_util::*;

    #[test]
    fn paragraph_wraps_and_maps_chars() {
        let d = doc(vec![para("alpha beta gamma delta")]);
        let l = DocLayout::build(&d, 11, &opts());
        let texts: Vec<String> = l.lines.iter().map(line_text).collect();
        assert_eq!(texts, vec!["alpha beta ", "gamma delta"]);
        assert_eq!(l.blocks.len(), 1);
        assert_eq!(l.blocks[0].text, "alpha beta gamma delta");
        assert_eq!(
            l.screen_pos(TextPos { block: 0, ch: 11 }),
            Pos { line: 1, col: 0 }
        );
        assert_eq!(
            l.text_pos(Pos { line: 1, col: 6 }),
            TextPos { block: 0, ch: 17 }
        );
    }

    #[test]
    fn heading_has_marker_cells_without_source() {
        let d = doc(vec![heading(1, "Intro", Some("1"))]);
        let l = DocLayout::build(&d, 40, &opts());
        assert_eq!(line_text(&l.lines[0]), "■ 1 Intro");
        assert_eq!(l.blocks[0].text, "1 Intro");
        assert_eq!(l.lines[0].cells[0].ch, None);
        assert_eq!(l.lines[0].cells[2].ch, Some(0));
        assert_eq!(l.headings[0].line, 0);
        assert_eq!(l.heading_at(5).map(|h| h.title.as_str()), Some("1 Intro"));
    }

    #[test]
    fn cjk_cells_are_two_columns_wide() {
        let d = doc(vec![para("古地磁学")]);
        let l = DocLayout::build(&d, 40, &opts());
        let cols: Vec<u16> = l.lines[0].cells.iter().map(|c| c.col).collect();
        assert_eq!(cols, vec![0, 2, 4, 6]);
        assert_eq!(l.snap(0, 3), Pos { line: 0, col: 2 });
    }

    #[test]
    fn element_first_line_indexes_elements() {
        let d = doc(vec![para("one"), para("two")]);
        let l = DocLayout::build(&d, 40, &opts());
        assert_eq!(l.element_first_line, vec![0, 2]);
    }

    #[test]
    fn blank_line_maps_to_end_of_block_above() {
        let d = doc(vec![para("one"), para("two")]);
        let l = DocLayout::build(&d, 40, &opts());
        assert_eq!(
            l.text_pos(Pos { line: 1, col: 0 }),
            TextPos { block: 0, ch: 2 }
        );
    }

    #[test]
    fn positions_survive_relayout() {
        let d = doc(vec![para("alpha beta gamma delta epsilon zeta eta theta")]);
        let narrow = DocLayout::build(&d, 12, &opts());
        let wide = DocLayout::build(&d, 30, &opts());
        let t = narrow.text_pos(Pos { line: 2, col: 0 });
        let back = wide.text_pos(wide.screen_pos(t));
        assert_eq!(back, t);
    }

    #[test]
    fn list_items_are_blocks_with_bullets() {
        let d = doc(vec![list(&["first item", "second"], false)]);
        let l = DocLayout::build(&d, 40, &opts());
        assert_eq!(line_text(&l.lines[0]), "• first item");
        assert_eq!(l.blocks.len(), 2);
        assert_eq!(l.blocks[1].kind, BlockKind::ListItem);
        assert_eq!(l.lines[0].cells[0].ch, None);
    }

    #[test]
    fn table_truncates_non_ascii_by_width_without_panic() {
        let d = doc(vec![table(&[
            &["名称", "值"],
            &["古地磁学研究进展与展望", "x"],
        ])]);
        let l = DocLayout::build(&d, 12, &opts());
        let row = l
            .lines
            .iter()
            .find(|v| line_text(v).contains('…'))
            .expect("truncated row");
        assert!(unicode_width::UnicodeWidthStr::width(line_text(row).as_str()) <= 12);
        assert_eq!(
            l.blocks
                .iter()
                .filter(|b| b.kind == BlockKind::TableRow)
                .count(),
            2
        );
        assert!(!l.blocks[1].para_start);
        assert_eq!(l.blocks[1].text, "古地磁学研究进展与展望\tx");
    }

    #[test]
    fn figure_occupies_its_rows_then_caption() {
        let d = doc(vec![figure("Fig. 1 Map")]);
        let mut o = opts();
        o.figure_rows.insert(0, 4);
        let l = DocLayout::build(&d, 30, &o);
        assert!(matches!(
            l.lines[0].kind,
            LineKind::Figure { figure: 0, row: 0 }
        ));
        assert!(matches!(
            l.lines[3].kind,
            LineKind::Figure { figure: 0, row: 3 }
        ));
        assert!(line_text(&l.lines[4]).contains("Fig. 1 Map"));
        assert_eq!(l.figures[0].rows, 4);
        assert_eq!(l.blocks[0].kind, BlockKind::Figure);
        assert_eq!(l.screen_pos(TextPos { block: 0, ch: 0 }).line, 4);
        assert_eq!(
            l.text_pos(Pos { line: 1, col: 0 }),
            TextPos { block: 0, ch: 0 }
        );
    }

    #[test]
    fn figure_without_image_is_one_caption_line() {
        let d = doc(vec![figure("Fig. 2")]);
        let l = DocLayout::build(&d, 40, &opts());
        assert!(line_text(&l.lines[0]).contains("Fig. 2"));
        assert!(l.figures.is_empty());
    }

    #[test]
    fn long_word_never_leaves_the_column() {
        let d = doc(vec![para("https://doi.org/10.1029/2019GC008765")]);
        let l = DocLayout::build(&d, 10, &opts());
        assert!(l
            .lines
            .iter()
            .all(|v| v.cells.iter().all(|c| c.col + c.width as u16 <= 10)));
    }

    #[test]
    fn code_and_text_box_are_clipped_to_width() {
        let d = doc(vec![
            code("fn main() { println!(\"a very long line\"); }\nsecond"),
            text_box(&["a text box line that is long"]),
        ]);
        let l = DocLayout::build(&d, 16, &opts());
        for v in &l.lines {
            assert!(unicode_width::UnicodeWidthStr::width(line_text(v).as_str()) <= 16);
        }
        assert_eq!(l.blocks[0].text.lines().count(), 2);
        let second = l.blocks[0].text.chars().position(|c| c == 's').unwrap();
        assert_eq!(
            l.screen_pos(TextPos {
                block: 0,
                ch: second
            }),
            Pos { line: 1, col: 0 }
        );
    }
}
