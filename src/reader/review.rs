//! Review marks under and around the cursor: `]c` `[c` and friends, and what
//! `K` and `gx` look at.

use crate::document::parsing::text_citations::is_reference_heading;
use crate::document::{CitedItem, Document, NoteKind};
use crate::layout::{Anchor, AnchorKind, DocLayout, TextPos};
use crate::vim::ReviewKind;

/// The anchor kinds a `]x` motion stops at.
pub fn kinds(kind: ReviewKind) -> &'static [AnchorKind] {
    match kind {
        ReviewKind::Change => &[AnchorKind::Insert, AnchorKind::Delete],
        ReviewKind::Comment => &[AnchorKind::Comment],
        ReviewKind::Citation => &[AnchorKind::Citation],
        ReviewKind::Note => &[AnchorKind::Note],
        ReviewKind::Link => &[AnchorKind::Link],
        // Blocks, not anchors: see `super::targets`.
        ReviewKind::Figure | ReviewKind::Table | ReviewKind::Equation => &[],
    }
}

/// "changes", "comments", ... for messages.
pub fn plural(kind: ReviewKind) -> &'static str {
    match kind {
        ReviewKind::Change => "changes",
        ReviewKind::Comment => "comments",
        ReviewKind::Citation => "citations",
        ReviewKind::Note => "notes",
        ReviewKind::Figure => "figures",
        ReviewKind::Table => "tables",
        ReviewKind::Equation => "equations",
        ReviewKind::Link => "links",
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
    let blocks = match kind {
        ReviewKind::Figure => Some(super::targets::figures(l)),
        ReviewKind::Table => Some(super::targets::tables(l)),
        ReviewKind::Equation => Some(super::targets::equations(l)),
        _ => None,
    };
    let ks = kinds(kind);
    let starts: Vec<TextPos> = match blocks {
        Some(targets) => targets.into_iter().map(|t| t.pos).collect(),
        None => l
            .anchors
            .iter()
            .filter(|a| ks.contains(&a.kind))
            .map(|a| a.start)
            .collect(),
    };
    let starts = starts.into_iter();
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

/// Blocks that hold the reference list: those inside a bibliography field,
/// or else those under a heading named like one ("References",
/// "Bibliography", "Literature cited", "Works cited").
fn bibliography_blocks(doc: &Document, l: &DocLayout) -> Vec<usize> {
    let mut blocks = Vec::new();
    for a in &l.anchors {
        let is_bib = a.kind == AnchorKind::Citation
            && doc.citations.get(a.id).is_some_and(|c| c.bibliography);
        if is_bib {
            blocks.extend(a.start.block..=a.end.block);
        }
    }
    if !blocks.is_empty() {
        blocks.dedup();
        return blocks;
    }
    for s in &l.sections {
        if is_reference_heading(&l.blocks[s.block].text) {
            blocks
                .extend((s.block + 1..l.blocks.len()).take_while(|&b| l.blocks[b].element < s.end));
        }
    }
    blocks
}

/// The words of a title worth matching on.
fn title_words(title: &str) -> Vec<String> {
    title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() > 3)
        .map(str::to_lowercase)
        .collect()
}

/// Where `item` is listed in the reference list: the start of the entry
/// that names its first author's family name (and year) and shares most
/// title words.
pub fn bibliography_entry(doc: &Document, l: &DocLayout, item: &CitedItem) -> Option<TextPos> {
    let family = item
        .authors
        .first()
        .map(|a| a.split(',').next().unwrap_or(a).trim().to_lowercase())
        .filter(|f| !f.is_empty());
    let words = item.title.as_deref().map(title_words).unwrap_or_default();
    let year = item
        .year
        .as_deref()
        .map(str::trim)
        .filter(|y| !y.is_empty());
    let mut best: Option<(usize, usize)> = None;
    for b in bibliography_blocks(doc, l) {
        let text = l.blocks[b].text.to_lowercase();
        let mut score = 0;
        if let Some(f) = &family {
            if !text.contains(f.as_str()) {
                continue;
            }
            score += 10;
        }
        if year.is_some_and(|y| text.contains(y)) {
            score += 5;
        }
        let shared = words.iter().filter(|w| text.contains(w.as_str())).count();
        if family.is_none() && shared * 2 < words.len().max(1) {
            continue;
        }
        score += shared;
        if best.is_none_or(|(s, _)| score > s) {
            best = Some((score, b));
        }
    }
    best.map(|(_, block)| TextPos { block, ch: 0 })
}

/// The note's own paragraph in the "Footnotes" or "Endnotes" section.
pub fn note_entry(doc: &Document, l: &DocLayout, note: usize) -> Option<TextPos> {
    let n = doc.notes.get(note)?;
    let title = match n.kind {
        NoteKind::Footnote => "Footnotes",
        NoteKind::Endnote => "Endnotes",
    };
    let heading = l.headings.iter().rev().find(|h| h.title == title)?;
    let mark = format!("{} ", crate::document::parsing::runs::superscript(n.number));
    (heading.block + 1..l.blocks.len())
        .find(|&b| l.blocks[b].text.starts_with(&mark))
        .map(|block| TextPos { block, ch: 0 })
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

    mod entries {
        use super::super::*;
        use crate::document::{
            Citation, CitationSource, DocumentElement, FormattedRun, Note, RunMeta,
        };
        use crate::layout::test_util::{doc, heading, para};
        use crate::layout::LayoutOptions;

        fn bib_run(text: &str) -> FormattedRun {
            FormattedRun {
                text: text.into(),
                meta: RunMeta {
                    citation: Some(0),
                    ..RunMeta::default()
                },
                ..FormattedRun::default()
            }
        }

        fn item(author: &str, year: &str, title: &str) -> CitedItem {
            CitedItem {
                authors: vec![author.into()],
                year: Some(year.into()),
                title: Some(title.into()),
                ..CitedItem::default()
            }
        }

        #[test]
        fn finds_the_entry_in_a_bibliography_field() {
            let mut d = doc(vec![
                para("Body text (Bono et al., 2019)."),
                heading(1, "References", None),
                DocumentElement::Paragraph {
                    runs: vec![bib_run(
                        "Biggin, A. J. (2015). Palaeomagnetic field intensity.",
                    )],
                },
                DocumentElement::Paragraph {
                    runs: vec![bib_run("Bono, R. K. (2019). Young inner core inferred.")],
                },
                DocumentElement::Paragraph {
                    runs: vec![bib_run("Bono, R. K. (2022). The PINT database.")],
                },
            ]);
            d.citations.push(Citation {
                source: CitationSource::EndNote,
                bibliography: true,
                text: String::new(),
                items: vec![],
            });
            let l = DocLayout::build(&d, 80, &LayoutOptions::default());
            let e = bibliography_entry(&d, &l, &item("Bono, R. K.", "2022", "The PINT database"));
            assert_eq!(e.map(|t| l.blocks[t.block].element), Some(4));
            let e = bibliography_entry(&d, &l, &item("Bono, R. K.", "2019", "Young inner core"));
            assert_eq!(e.map(|t| l.blocks[t.block].element), Some(3));
            let e = bibliography_entry(&d, &l, &item("Nobody", "2019", "Young inner core"));
            assert_eq!(e, None);
        }

        #[test]
        fn falls_back_to_a_references_heading() {
            let d = doc(vec![
                para("Body text that mentions Smith but is not a reference."),
                heading(1, "References", None),
                para("Jones, A. (2001). Something else."),
                para("Smith, B. (2010). The paper we want."),
            ]);
            let l = DocLayout::build(&d, 80, &LayoutOptions::default());
            let e = bibliography_entry(&d, &l, &item("Smith, B.", "2010", "The paper we want"));
            assert_eq!(e.map(|t| l.blocks[t.block].element), Some(3));
        }

        #[test]
        fn note_entries_in_their_section() {
            let mut d = doc(vec![
                para("Text¹ and more²."),
                heading(1, "Endnotes", None),
                para("¹ First note."),
                para("² Second note."),
            ]);
            for number in [1, 2] {
                d.notes.push(Note {
                    kind: NoteKind::Endnote,
                    id: number as i64,
                    number,
                    text: String::new(),
                });
            }
            let l = DocLayout::build(&d, 80, &LayoutOptions::default());
            let e = note_entry(&d, &l, 1);
            assert_eq!(e.map(|t| l.blocks[t.block].element), Some(3));
        }
    }
}
