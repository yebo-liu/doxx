//! Selections and text objects as source ranges, and the text they cover.

use crate::layout::{DocLayout, Pos, TextPos};
use crate::vim::{TextObject, VisualKind};

use super::text;

/// Source text from `a` to `b`, both inclusive. Blocks are joined by a blank
/// line, or by a single newline between blocks of the same element (list
/// items, table rows), so soft wraps never show up in copied text.
pub fn text(l: &DocLayout, a: TextPos, b: TextPos) -> String {
    let (a, b) = if a <= b { (a, b) } else { (b, a) };
    let mut out = String::new();
    let mut prev_element: Option<usize> = None;
    for bi in a.block..=b.block.min(l.blocks.len().saturating_sub(1)) {
        let block = &l.blocks[bi];
        if block.len == 0 {
            continue;
        }
        let start = if bi == a.block { a.ch } else { 0 };
        let end = if bi == b.block { b.ch } else { block.len - 1 }.min(block.len - 1);
        if start > end {
            continue;
        }
        if let Some(prev) = prev_element {
            out.push_str(if prev == block.element { "\n" } else { "\n\n" });
        }
        out.extend(&block.chars[start..=end]);
        prev_element = Some(block.element);
    }
    out
}

/// The source position just before `t` (end of the previous block at a block start).
pub fn before(l: &DocLayout, t: TextPos) -> TextPos {
    if t.ch > 0 {
        TextPos {
            block: t.block,
            ch: t.ch - 1,
        }
    } else if t.block > 0 {
        let block = t.block - 1;
        TextPos {
            block,
            ch: l.blocks[block].len.saturating_sub(1),
        }
    } else {
        t
    }
}

/// Source position for the start of a range at screen position `p`: like
/// `text_pos`, but a line without text maps forward to the next block.
fn start_pos(l: &DocLayout, p: Pos) -> Option<TextPos> {
    let v = l.lines.get(p.line)?;
    if v.block.is_some() {
        return Some(l.text_pos(p));
    }
    let block = l.lines[p.line..].iter().find_map(|v| v.block)?;
    Some(TextPos { block, ch: 0 })
}

/// The selection between `anchor` and `cursor`.
pub fn visual_range(
    l: &DocLayout,
    anchor: Pos,
    cursor: Pos,
    kind: VisualKind,
) -> Option<(TextPos, TextPos)> {
    let (a, b) = if anchor <= cursor {
        (anchor, cursor)
    } else {
        (cursor, anchor)
    };
    match kind {
        VisualKind::Line => line_range(l, a.line, b.line),
        VisualKind::Char => {
            let start = start_pos(l, a)?;
            let end = l.text_pos(b);
            (start <= end).then_some((start, end))
        }
    }
}

/// Whole screen lines `first..=last`, as a source range.
pub fn line_range(l: &DocLayout, first: usize, last: usize) -> Option<(TextPos, TextPos)> {
    let last = last.min(l.last_line());
    let start_line = (first..=last).find(|&i| l.lines[i].block.is_some())?;
    let end_line = (first..=last).rev().find(|&i| l.lines[i].block.is_some())?;

    let sb = l.lines[start_line].block?;
    let start_ch = if start_line == l.blocks[sb].lines.start {
        0
    } else {
        min_ch(l, start_line).unwrap_or(0)
    };

    let eb = l.lines[end_line].block?;
    let block = &l.blocks[eb];
    let end_ch = if end_line + 1 >= block.lines.end {
        block.len.saturating_sub(1)
    } else {
        // Up to the char before the next line's first char, so a space dropped
        // at the wrap is included.
        min_ch(l, end_line + 1)
            .map(|c| c.saturating_sub(1))
            .or_else(|| max_ch(l, end_line))
            .unwrap_or(0)
    };
    // A closed fold's line stands for its hidden text too.
    let (eb, end_ch) = if end_line + 1 >= block.lines.end {
        let mut b = eb;
        while l.blocks.get(b + 1).is_some_and(|n| n.hidden) {
            b += 1;
        }
        (
            b,
            if b == eb {
                end_ch
            } else {
                l.blocks[b].len.saturating_sub(1)
            },
        )
    } else {
        (eb, end_ch)
    };
    Some((
        TextPos {
            block: sb,
            ch: start_ch,
        },
        TextPos {
            block: eb,
            ch: end_ch,
        },
    ))
}

fn min_ch(l: &DocLayout, line: usize) -> Option<usize> {
    l.lines[line].cells.iter().filter_map(|c| c.ch).min()
}

fn max_ch(l: &DocLayout, line: usize) -> Option<usize> {
    l.lines[line].cells.iter().filter_map(|c| c.ch).max()
}

/// The range of a text object around `at`.
pub fn object_range(l: &DocLayout, at: TextPos, obj: TextObject) -> Option<(TextPos, TextPos)> {
    match obj {
        TextObject::Word { around, big } => text::word_range(l, at, around, big),
        TextObject::Sentence { around } => text::sentence_range(l, at, around),
        TextObject::Paragraph { .. } => {
            let block = l.blocks.get(at.block)?;
            (block.len > 0).then_some((
                TextPos {
                    block: at.block,
                    ch: 0,
                },
                TextPos {
                    block: at.block,
                    ch: block.len - 1,
                },
            ))
        }
    }
}
