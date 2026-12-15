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
    h("r", "Review: markup, final, original"),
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
    h("c", "Previous change"),
    h("a", "Previous comment"),
    h("r", "Previous citation"),
    h("n", "Previous note"),
];

const BRACKET_FWD: &[Hint] = &[
    h("]", "Next section"),
    h("c", "Next change"),
    h("a", "Next comment"),
    h("r", "Next citation"),
    h("n", "Next note"),
];

const WINDOW: &[Hint] = &[
    h("w", "Other window"),
    h("h", "Text"),
    h("l", "Sidebar"),
    h("p", "Previous window"),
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vim::{Feed, VimParser};
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    const KINDS: [PendingKind; 13] = [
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
        }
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
                let keys = format!("{}{}", prefix(kind), hint.keys);
                let (_, feeds) = feed(&keys);
                let (last, before) = feeds.split_last().expect("non-empty keys");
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
        ] {
            for c in ' '..='~' {
                let (_, feeds) = feed(&format!("{}{c}", prefix(kind)));
                if matches!(feeds.last(), Some(Feed::Command(_))) {
                    let listed = hints(kind).iter().any(|h| h.keys == c.to_string());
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
