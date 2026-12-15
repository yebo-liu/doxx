//! Jump labels: one-key targets on the visible part of the document.
//!
//! `s` labels the matches of the characters typed so far; `S` labels the start
//! of every visible block. Labels are assigned nearest to the cursor first and
//! never use a letter that would continue a match, so typing more of the
//! pattern is never mistaken for a label.

use std::collections::HashSet;

use crate::layout::{search, DocLayout, Match, Pos, Query, TextPos};

/// Label letters in the order they are handed out: home row first.
const LETTERS: &str = "asdfghjklqwertyuiopzxcvbnm";

/// A label jump in progress (`s` or `S`).
#[derive(Debug, Clone)]
pub struct LabelSession {
    pub structural: bool,
    /// Characters typed after `s`.
    pub pattern: String,
    /// Visible matches of `pattern`.
    pub matches: Vec<Match>,
    pub labels: Vec<Label>,
    /// Mode to return to (normal or visual).
    pub(super) prev: super::Mode,
}

/// A jump target with its key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Label {
    /// Where the cursor goes.
    pub pos: Pos,
    /// Where the label is drawn.
    pub at: Pos,
    pub key: char,
}

/// Labels on the matches of `pattern` that start in lines `top..top + rows`,
/// with the matches themselves (for highlighting).
pub fn pattern_labels(
    l: &DocLayout,
    top: usize,
    rows: usize,
    cursor: Pos,
    pattern: &str,
) -> (Vec<Match>, Vec<Label>) {
    let q = Query::new(pattern);
    let bottom = top + rows;
    let mut visible = Vec::new();
    let mut used = HashSet::new();
    for m in search(l, &q) {
        let block = &l.blocks[m.block];
        if block.hidden || block.lines.is_empty() {
            continue;
        }
        if block.lines.end <= top || block.lines.start >= bottom {
            continue;
        }
        let pos = l.screen_pos(TextPos {
            block: m.block,
            ch: m.start,
        });
        if pos.line < top || pos.line >= bottom {
            continue;
        }
        if let Some(&next) = block.chars.get(m.end) {
            used.insert(next);
            if !q.case_sensitive {
                used.extend(next.to_lowercase());
                used.extend(next.to_uppercase());
            }
        }
        visible.push((m, pos));
    }
    let targets: Vec<(Pos, Pos)> = visible
        .iter()
        .filter(|(_, pos)| *pos != cursor)
        .map(|&(m, pos)| (pos, after(l, m, pos)))
        .collect();
    let labels = assign(targets, cursor, &used);
    (visible.into_iter().map(|(m, _)| m).collect(), labels)
}

/// Labels on the first text cell of every block that starts in the window.
pub fn block_labels(l: &DocLayout, top: usize, rows: usize, cursor: Pos) -> Vec<Label> {
    let bottom = (top + rows).min(l.lines.len());
    let mut targets = Vec::new();
    for line in top..bottom {
        let v = &l.lines[line];
        let Some(block) = v.block else { continue };
        if l.blocks[block].lines.start != line {
            continue;
        }
        let cell = v
            .cells
            .iter()
            .find(|c| c.ch.is_some() && !c.c.is_whitespace())
            .or_else(|| v.cells.first());
        let col = cell.map_or(0, |c| c.col);
        let pos = Pos { line, col };
        if pos != cursor {
            targets.push((pos, pos));
        }
    }
    assign(targets, cursor, &HashSet::new())
}

/// The cell just after a match, on the line where the match ends, or the
/// match start when the line is full there.
fn after(l: &DocLayout, m: Match, start: Pos) -> Pos {
    let last = l.screen_pos(TextPos {
        block: m.block,
        ch: m.end.saturating_sub(1).max(m.start),
    });
    let width = l
        .cell_index(last)
        .map_or(1, |i| l.lines[last.line].cells[i].width.max(1));
    let col = last.col + u16::from(width);
    if col < l.width {
        Pos {
            line: last.line,
            col,
        }
    } else {
        start
    }
}

/// Give the targets keys, nearest to the cursor first, skipping `used`.
fn assign(mut targets: Vec<(Pos, Pos)>, cursor: Pos, used: &HashSet<char>) -> Vec<Label> {
    targets.sort_by_key(|(p, _)| (p.line.abs_diff(cursor.line), p.col.abs_diff(cursor.col)));
    let keys = LETTERS
        .chars()
        .chain(LETTERS.chars().map(|c| c.to_ascii_uppercase()))
        .filter(|c| !used.contains(c));
    targets
        .into_iter()
        .zip(keys)
        .map(|((pos, at), key)| Label { pos, at, key })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::test_util::*;

    fn lay(paras: &[&str]) -> DocLayout {
        let d = doc(paras.iter().map(|p| para(p)).collect());
        DocLayout::build(&d, 40, &opts())
    }

    #[test]
    fn nearest_match_gets_the_first_letter() {
        // Lines: 0 "cat one", 2 "cat two", 4 "cat three".
        let l = lay(&["cat one", "cat two", "cat three"]);
        let cursor = Pos { line: 4, col: 0 };
        let (matches, labels) = pattern_labels(&l, 0, 10, cursor, "ca");
        assert_eq!(matches.len(), 3);
        // The match under the cursor gets no label.
        assert_eq!(labels.len(), 2);
        assert_eq!(labels[0].pos, Pos { line: 2, col: 0 });
        assert_eq!(labels[1].pos, Pos { line: 0, col: 0 });
        assert_eq!(labels[0].at, Pos { line: 2, col: 2 });
    }

    #[test]
    fn letters_that_continue_a_match_are_skipped() {
        // After "c": 'a' (cat) and 'o' (cot) continue matches.
        let l = lay(&["cat", "cot", "cut"]);
        let (_, labels) = pattern_labels(&l, 0, 10, Pos { line: 9, col: 0 }, "c");
        let keys: Vec<char> = labels.iter().map(|l| l.key).collect();
        assert!(!keys.contains(&'a') && !keys.contains(&'o') && !keys.contains(&'u'));
        assert_eq!(keys[0], 's');
    }

    #[test]
    fn only_visible_lines_are_labelled() {
        let l = lay(&["ab", "ab", "ab", "ab"]);
        let (matches, labels) = pattern_labels(&l, 2, 3, Pos { line: 2, col: 1 }, "ab");
        // Lines 2 and 4 are visible (rows 2..5); the cursor is not on a match start.
        assert_eq!(matches.len(), 2);
        assert_eq!(labels.len(), 2);
        assert!(labels.iter().all(|l| (2..5).contains(&l.pos.line)));
    }

    #[test]
    fn label_at_the_line_end_falls_back_to_the_start() {
        let d = doc(vec![para("xx ab")]);
        let l = DocLayout::build(&d, 5, &opts());
        let (_, labels) = pattern_labels(&l, 0, 5, Pos { line: 0, col: 0 }, "ab");
        assert_eq!(labels[0].pos, Pos { line: 0, col: 3 });
        assert_eq!(labels[0].at, Pos { line: 0, col: 3 });
    }

    #[test]
    fn smartcase_skips_both_cases() {
        let l = lay(&["aBc", "abd"]);
        let (_, labels) = pattern_labels(&l, 0, 5, Pos { line: 9, col: 0 }, "a");
        let keys: Vec<char> = labels.iter().map(|l| l.key).collect();
        assert!(!keys.contains(&'b') && !keys.contains(&'B'));
    }

    #[test]
    fn block_labels_mark_each_block_start() {
        let d = doc(vec![
            heading(1, "Intro", Some("1")),
            para("text"),
            list(&["one", "two"], false),
        ]);
        let l = DocLayout::build(&d, 40, &opts());
        let labels = block_labels(&l, 0, 20, Pos { line: 0, col: 2 });
        let lines: Vec<usize> = labels.iter().map(|l| l.pos.line).collect();
        assert_eq!(lines, vec![2, 4, 5]);
        // Past the bullet onto the text.
        assert_eq!(labels[1].pos.col, 2);
        assert_eq!(labels[0].key, 'a');
    }
}
