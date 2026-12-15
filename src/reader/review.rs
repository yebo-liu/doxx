//! Review marks under and around the cursor: `]c` `[c` and friends, and what
//! `K` and `gx` look at.

use crate::layout::{Anchor, AnchorKind, DocLayout, TextPos};
use crate::vim::ReviewKind;

/// The anchor kinds a `]x` motion stops at.
pub fn kinds(kind: ReviewKind) -> &'static [AnchorKind] {
    match kind {
        ReviewKind::Change => &[AnchorKind::Insert, AnchorKind::Delete],
        ReviewKind::Comment => &[AnchorKind::Comment],
        ReviewKind::Citation => &[AnchorKind::Citation],
        ReviewKind::Note => &[AnchorKind::Note],
    }
}

/// "changes", "comments", ... for messages.
pub fn plural(kind: ReviewKind) -> &'static str {
    match kind {
        ReviewKind::Change => "changes",
        ReviewKind::Comment => "comments",
        ReviewKind::Citation => "citations",
        ReviewKind::Note => "notes",
    }
}

/// The start of the `n`th anchor of `kind` after (or before) `from`; the
/// farthest one when there are fewer than `n`. `None` when there is none.
pub fn next(
    l: &DocLayout,
    from: TextPos,
    kind: ReviewKind,
    forward: bool,
    n: usize,
) -> Option<TextPos> {
    let ks = kinds(kind);
    let starts = l
        .anchors
        .iter()
        .filter(|a| ks.contains(&a.kind))
        .map(|a| a.start);
    let found: Vec<TextPos> = if forward {
        starts.filter(|&s| s > from).take(n.max(1)).collect()
    } else {
        let before: Vec<TextPos> = starts.filter(|&s| s < from).collect();
        before.into_iter().rev().take(n.max(1)).collect()
    };
    found.last().copied()
}

/// Anchors that contain `t`, innermost (latest start) first.
pub fn at(l: &DocLayout, t: TextPos) -> Vec<Anchor> {
    let mut v: Vec<Anchor> = l
        .anchors
        .iter()
        .filter(|a| a.contains(t))
        .copied()
        .collect();
    v.sort_by(|a, b| b.start.cmp(&a.start).then(a.kind.cmp(&b.kind)));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anchor(kind: AnchorKind, block: usize, ch: usize, end: usize) -> Anchor {
        Anchor {
            kind,
            id: 0,
            start: TextPos { block, ch },
            end: TextPos { block, ch: end },
        }
    }

    fn layout() -> DocLayout {
        DocLayout {
            anchors: vec![
                anchor(AnchorKind::Insert, 0, 2, 4),
                anchor(AnchorKind::Comment, 0, 3, 9),
                anchor(AnchorKind::Delete, 1, 0, 1),
                anchor(AnchorKind::Insert, 2, 5, 6),
            ],
            ..DocLayout::default()
        }
    }

    fn tp(block: usize, ch: usize) -> TextPos {
        TextPos { block, ch }
    }

    #[test]
    fn next_change_forward_and_back() {
        let l = layout();
        let c = ReviewKind::Change;
        assert_eq!(next(&l, tp(0, 0), c, true, 1), Some(tp(0, 2)));
        assert_eq!(next(&l, tp(0, 2), c, true, 1), Some(tp(1, 0)));
        assert_eq!(next(&l, tp(0, 0), c, true, 2), Some(tp(1, 0)));
        assert_eq!(next(&l, tp(0, 0), c, true, 9), Some(tp(2, 5)));
        assert_eq!(next(&l, tp(2, 5), c, true, 1), None);
        assert_eq!(next(&l, tp(2, 5), c, false, 1), Some(tp(1, 0)));
        assert_eq!(next(&l, tp(1, 1), c, false, 1), Some(tp(1, 0)));
        assert_eq!(next(&l, tp(0, 2), c, false, 1), None);
    }

    #[test]
    fn kinds_are_kept_apart() {
        let l = layout();
        assert_eq!(
            next(&l, tp(0, 0), ReviewKind::Comment, true, 1),
            Some(tp(0, 3))
        );
        assert_eq!(next(&l, tp(0, 0), ReviewKind::Note, true, 1), None);
    }

    #[test]
    fn anchors_at_a_position_innermost_first() {
        let l = layout();
        let kinds: Vec<_> = at(&l, tp(0, 4)).iter().map(|a| a.kind).collect();
        assert_eq!(kinds, vec![AnchorKind::Comment, AnchorKind::Insert]);
        assert!(at(&l, tp(1, 5)).is_empty());
    }
}
