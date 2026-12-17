//! Which-key tables: what may follow each pending prefix, in plain words.

use super::PendingKind;

/// One possible continuation: the keys to type after the prefix and what they do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hint {
    pub keys: &'static str,
    pub desc: &'static str,
}

const fn h(keys: &'static str, desc: &'static str) -> Hint {
    Hint { keys, desc }
}

const G: &[Hint] = &[
    h("g", "First line, or line N"),
    h("e", "End of previous word"),
    h("E", "End of previous WORD"),
    h("j", "Down a line"),
    h("k", "Up a line"),
    h("r", "Where this work is cited"),
    h("x", "Open link or cited work"),
    h("d", "Bibliography entry or note"),
    h("z", "Cited work in Zotero"),
];

const Z: &[Hint] = &[
    h("z", "Cursor line to middle"),
    h("t", "Cursor line to top"),
    h("b", "Cursor line to bottom"),
    h("c", "Close fold"),
    h("o", "Open fold"),
    h("a", "Toggle fold"),
    h("C", "Close fold and folds inside"),
    h("O", "Open fold and folds inside"),
    h("A", "Toggle fold and folds inside"),
    h("M", "Close all folds"),
    h("R", "Open all folds"),
    h("m", "Fold one level more"),
    h("r", "Fold one level less"),
    h("j", "Next fold"),
    h("k", "Previous fold"),
];

const BIG_Z: &[Hint] = &[h("Z", "Quit"), h("Q", "Quit")];

const BRACKET_BACK: &[Hint] = &[
    h("[", "Previous section"),
    h("f", "Previous figure"),
    h("t", "Previous table"),
    h("e", "Previous equation"),
    h("r", "Previous citation"),
    h("n", "Previous note"),
    h("c", "Previous change"),
    h("h", "Previous change (hunk)"),
    h("a", "Previous comment"),
    h("u", "Previous link"),
];

const BRACKET_FWD: &[Hint] = &[
    h("]", "Next section"),
    h("f", "Next figure"),
    h("t", "Next table"),
    h("e", "Next equation"),
    h("r", "Next citation"),
    h("n", "Next note"),
    h("c", "Next change"),
    h("h", "Next change (hunk)"),
    h("a", "Next comment"),
    h("u", "Next link"),
];

/// The leader menu, `Space`. Groups start with `+`. `SPC` is the space bar.
/// Keys LazyVim has mean the same here (`e`, `x x`, `c s`, `u w`, `f o`...).
const LEADER: &[Hint] = &[
    h("SPC", "Find heading"),
    h("/", "Grep the text"),
    h(":", "Command line"),
    h("?", "All keys"),
    h("e", "Outline (explorer)"),
    h("o", "Outline"),
    h("s", "+search lists"),
    h("x", "+review list (Trouble)"),
    h("r", "+review"),
    h("z", "+zotero & citations"),
    h("c", "+contents"),
    h("f", "+file"),
    h("u", "+ui toggles"),
    h("y", "+yank"),
    h("w", "+windows"),
    h("q", "+quit"),
];

const LEADER_SEARCH: &[Hint] = &[
    h("s", "Headings (symbols)"),
    h("f", "Figures"),
    h("t", "Tables"),
    h("e", "Equations"),
    h("c", "Citations"),
    h("a", "Comments"),
    h("n", "Notes"),
    h("l", "Links"),
    h("g", "Grep the text"),
    h("b", "Grep the text"),
    h("w", "Grep word under cursor"),
    h("m", "Marks"),
    h("j", "Jumps"),
    h("R", "Resume last list"),
    h("k", "Keys"),
    h("h", "Help"),
];

const LEADER_ZOTERO: &[Hint] = &[
    h("z", "Show cited work in Zotero"),
    h("o", "Open DOI or link"),
    h("d", "Reference-list entry"),
    h("r", "Where this work is cited"),
    h("k", "Full references"),
    h("y", "Copy references"),
    h("c", "All citations"),
    h("m", "Missing from reference list"),
];

const LEADER_REVIEW: &[Hint] = &[
    h("r", "Cycle markup, final, original"),
    h("m", "Markup"),
    h("f", "Final"),
    h("o", "Original"),
    h("s", "Sidebar"),
    h("c", "Sidebar: changes"),
    h("a", "Sidebar: comments"),
    h("n", "Sidebar: notes"),
];

const LEADER_LIST: &[Hint] = &[h("x", "Review sidebar")];

const LEADER_CONTENTS: &[Hint] = &[h("s", "Outline (symbols)")];

const LEADER_FILE: &[Hint] = &[
    h("o", "Open in Word (system app)"),
    h("s", "Save as Markdown, text... (:w)"),
];

const LEADER_UI: &[Hint] = &[
    h("w", "Text width: full or capped"),
    h("z", "Text width: full or capped"),
    h("c", "Colour"),
    h("b", "Light or dark background"),
    h("l", "Line numbers"),
    h("L", "Relative line numbers"),
    h("i", "Pictures"),
    h("h", "Search highlights"),
    h("r", "Clear search highlights"),
    h("S", "Smooth scrolling"),
    h("k", "Which-key popup"),
];

const LEADER_YANK: &[Hint] = &[
    h("y", "Line"),
    h("p", "Paragraph"),
    h("r", "Citation's references"),
    h("d", "Whole document"),
];

const LEADER_WINDOW: &[Hint] = &[
    h("w", "Other window"),
    h("h", "Text"),
    h("l", "Sidebar"),
    h("p", "Previous window"),
    h("d", "Close sidebar"),
];

const LEADER_QUIT: &[Hint] = &[h("q", "Quit")];

const WINDOW: &[Hint] = &[
    h("w", "Other window"),
    h("h", "Text"),
    h("l", "Sidebar"),
    h("p", "Previous window"),
    h("c", "Close sidebar"),
    h("q", "Close sidebar"),
    h("o", "Only the text"),
];

const MARK: &[Hint] = &[h("a-z", "Set a mark")];

const QUOTE_LINE: &[Hint] = &[
    h("a-z", "Line of the mark"),
    h("'", "Line before the last jump"),
];

const QUOTE_EXACT: &[Hint] = &[h("a-z", "Jump to mark"), h("`", "Before the last jump")];

const INNER: &[Hint] = &[
    h("w", "Word"),
    h("W", "WORD"),
    h("s", "Sentence"),
    h("p", "Paragraph"),
];

const AROUND: &[Hint] = &[
    h("w", "Word and its space"),
    h("W", "WORD and its space"),
    h("s", "Sentence and its space"),
    h("p", "Paragraph"),
];

const YANK: &[Hint] = &[
    h("y", "Line"),
    h("w", "To next word"),
    h("b", "Back to word start"),
    h("e", "To end of word"),
    h("}", "To end of paragraph"),
    h("{", "Back to paragraph start"),
    h(")", "To next sentence"),
    h("(", "Back to sentence start"),
    h("$", "To end of line"),
    h("0", "To start of line"),
    h("G", "To end of document"),
    h("gg", "To start of document"),
    h("iw", "Word"),
    h("aw", "Word and its space"),
    h("is", "Sentence"),
    h("as", "Sentence and its space"),
    h("ip", "Paragraph"),
    h("ap", "Paragraph"),
];

/// The continuations of `kind`. For [`PendingKind::Mark`] and
/// [`PendingKind::Quote`] only the static part (an `a-z` entry, and the last
/// jump for quotes); the app adds the marks that are set. Empty for
/// [`PendingKind::Find`], where any character follows.
pub fn hints(kind: PendingKind) -> &'static [Hint] {
    match kind {
        PendingKind::G => G,
        PendingKind::Z => Z,
        PendingKind::BigZ => BIG_Z,
        PendingKind::Bracket { forward: false } => BRACKET_BACK,
        PendingKind::Bracket { forward: true } => BRACKET_FWD,
        PendingKind::Mark => MARK,
        PendingKind::Quote { exact: false } => QUOTE_LINE,
        PendingKind::Quote { exact: true } => QUOTE_EXACT,
        PendingKind::Find => &[],
        PendingKind::Object { around: false } => INNER,
        PendingKind::Object { around: true } => AROUND,
        PendingKind::Yank => YANK,
        PendingKind::Window => WINDOW,
        PendingKind::Leader { group } => match group {
            None => LEADER,
            Some('s') => LEADER_SEARCH,
            Some('z') => LEADER_ZOTERO,
            Some('r') => LEADER_REVIEW,
            Some('u') => LEADER_UI,
            Some('y') => LEADER_YANK,
            Some('w') => LEADER_WINDOW,
            Some('x') => LEADER_LIST,
            Some('c') => LEADER_CONTENTS,
            Some('f') => LEADER_FILE,
            Some('q') => LEADER_QUIT,
            Some(_) => &[],
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vim::{Feed, VimParser};
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    const KINDS: [PendingKind; 24] = [
        PendingKind::G,
        PendingKind::Z,
        PendingKind::BigZ,
        PendingKind::Bracket { forward: false },
        PendingKind::Bracket { forward: true },
        PendingKind::Mark,
        PendingKind::Quote { exact: false },
        PendingKind::Quote { exact: true },
        PendingKind::Find,
        PendingKind::Object { around: false },
        PendingKind::Object { around: true },
        PendingKind::Yank,
        PendingKind::Window,
        PendingKind::Leader { group: None },
        PendingKind::Leader { group: Some('s') },
        PendingKind::Leader { group: Some('z') },
        PendingKind::Leader { group: Some('r') },
        PendingKind::Leader { group: Some('u') },
        PendingKind::Leader { group: Some('y') },
        PendingKind::Leader { group: Some('w') },
        PendingKind::Leader { group: Some('x') },
        PendingKind::Leader { group: Some('c') },
        PendingKind::Leader { group: Some('f') },
        PendingKind::Leader { group: Some('q') },
    ];

    /// A character key as a terminal reports it: upper-case letters carry Shift.
    fn key(c: char) -> KeyEvent {
        if c.is_ascii_control() {
            let letter = (c as u8 + b'a' - 1) as char;
            return KeyEvent::new(KeyCode::Char(letter), KeyModifiers::CONTROL);
        }
        let mods = if c.is_ascii_uppercase() {
            KeyModifiers::SHIFT
        } else {
            KeyModifiers::NONE
        };
        KeyEvent::new(KeyCode::Char(c), mods)
    }

    /// Keys that leave the parser waiting with `kind` pending (normal mode).
    fn prefix(kind: PendingKind) -> &'static str {
        match kind {
            PendingKind::G => "g",
            PendingKind::Z => "z",
            PendingKind::BigZ => "Z",
            PendingKind::Bracket { forward: false } => "[",
            PendingKind::Bracket { forward: true } => "]",
            PendingKind::Mark => "m",
            PendingKind::Quote { exact: false } => "'",
            PendingKind::Quote { exact: true } => "`",
            PendingKind::Find => "f",
            PendingKind::Object { around: false } => "yi",
            PendingKind::Object { around: true } => "ya",
            PendingKind::Yank => "y",
            PendingKind::Window => "\u{17}",
            PendingKind::Leader { group: None } => " ",
            PendingKind::Leader { group: Some(g) } => match g {
                's' => " s",
                'z' => " z",
                'r' => " r",
                'u' => " u",
                'y' => " y",
                'w' => " w",
                'x' => " x",
                'c' => " c",
                'f' => " f",
                'q' => " q",
                _ => unreachable!(),
            },
        }
    }

    /// The keys a hint stands for (`SPC` is the space bar).
    fn typed(hint: &Hint) -> String {
        hint.keys.replace("SPC", " ")
    }

    /// Every feed of `keys` typed into a fresh parser in normal mode.
    fn feed(keys: &str) -> (VimParser, Vec<Feed>) {
        let mut p = VimParser::default();
        let feeds = keys.chars().map(|c| p.feed(key(c), false)).collect();
        (p, feeds)
    }

    /// A range entry such as `a-z`, which the test cannot type.
    fn is_range(hint: &Hint) -> bool {
        hint.keys == "a-z"
    }

    #[test]
    fn prefixes_report_their_kind() {
        for kind in KINDS {
            let (p, _) = feed(prefix(kind));
            assert_eq!(p.pending_kind(), Some(kind), "{kind:?}");
        }
    }

    #[test]
    fn every_hint_completes_its_prefix() {
        for kind in KINDS {
            for hint in hints(kind).iter().filter(|h| !is_range(h)) {
                let keys = format!("{}{}", prefix(kind), typed(hint));
                let (p, feeds) = feed(&keys);
                let (last, before) = feeds.split_last().expect("non-empty keys");
                if hint.desc.starts_with('+') {
                    // A group: the leader waits for one more key.
                    let group = keys.chars().last();
                    assert_eq!(
                        p.pending_kind(),
                        Some(PendingKind::Leader { group }),
                        "{keys}"
                    );
                    continue;
                }
                assert!(matches!(last, Feed::Command(_)), "{keys}: {last:?}");
                assert!(
                    before.iter().all(|f| matches!(f, Feed::Pending(_))),
                    "{keys}: {before:?}"
                );
            }
        }
    }

    #[test]
    fn every_completion_has_a_hint() {
        for kind in [
            PendingKind::G,
            PendingKind::Z,
            PendingKind::BigZ,
            PendingKind::Bracket { forward: false },
            PendingKind::Bracket { forward: true },
            PendingKind::Object { around: false },
            PendingKind::Object { around: true },
        ]
        .into_iter()
        .chain(
            KINDS
                .into_iter()
                .filter(|k| matches!(k, PendingKind::Leader { .. })),
        ) {
            for c in ' '..='~' {
                let (p, feeds) = feed(&format!("{}{c}", prefix(kind)));
                let group = matches!(
                    p.pending_kind(),
                    Some(PendingKind::Leader { group: Some(_) })
                ) && !prefix(kind).ends_with(c);
                if matches!(feeds.last(), Some(Feed::Command(_))) || group {
                    let listed = hints(kind).iter().any(|h| typed(h) == c.to_string());
                    assert!(listed, "{kind:?} + {c:?} has no hint");
                }
            }
        }
    }

    #[test]
    fn mark_ranges_cover_every_letter() {
        for kind in [
            PendingKind::Mark,
            PendingKind::Quote { exact: false },
            PendingKind::Quote { exact: true },
        ] {
            assert!(hints(kind).iter().any(is_range), "{kind:?}");
            for c in 'a'..='z' {
                let (_, feeds) = feed(&format!("{}{c}", prefix(kind)));
                assert!(matches!(feeds.last(), Some(Feed::Command(_))), "{c}");
            }
        }
    }

    #[test]
    fn quote_lists_the_last_jump() {
        assert!(hints(PendingKind::Quote { exact: false })
            .iter()
            .any(|h| h.keys == "'"));
        assert!(hints(PendingKind::Quote { exact: true })
            .iter()
            .any(|h| h.keys == "`"));
    }

    #[test]
    fn yank_lists_lines_motions_and_objects() {
        let keys: Vec<_> = hints(PendingKind::Yank).iter().map(|h| h.keys).collect();
        for k in ["y", "w", "}", "$", "0", "G", "gg", "iw", "ap"] {
            assert!(keys.contains(&k), "{k}");
        }
    }

    #[test]
    fn find_has_no_panel() {
        assert!(hints(PendingKind::Find).is_empty());
    }

    #[test]
    fn keys_are_unique_and_described() {
        for kind in KINDS {
            let all = hints(kind);
            for (i, h) in all.iter().enumerate() {
                assert!(!h.desc.is_empty(), "{kind:?} {}", h.keys);
                assert!(!h.keys.is_empty(), "{kind:?}");
                assert!(
                    all[..i].iter().all(|o| o.keys != h.keys),
                    "{kind:?} lists {} twice",
                    h.keys
                );
            }
        }
    }
}
