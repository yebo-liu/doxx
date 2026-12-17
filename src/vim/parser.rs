//! Key sequence parser: a small state machine from key events to [`Command`]s.
//!
//! The state is a count being typed, an optional `y` waiting for its target
//! (with the count typed before it), and an optional one-key prefix such as
//! `g` or `f`. Each key extends that state ([`Feed::Pending`]), completes a
//! command ([`Feed::Command`]), or breaks the sequence ([`Feed::Ignored`]),
//! which clears the state without rereading the key as a fresh command.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::{
    Command, Feed, FindKind, Fold, LeaderCmd, Motion, PendingKind, PickKind, ReviewKind,
    ReviewMode, Scroll, TextObject, UiToggle, VisualKind, WindowCmd, YankTarget,
};

/// A key that waits for one more key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Prefix {
    /// `g`: `gg`, `ge`, `gE`, `gj`, `gk`.
    G,
    /// `z`: `zz`, `zt`, `zb`, folds (`zc`, `zo`, ...), `zj`, `zk`.
    Z,
    /// `Z`: `ZZ`, `ZQ`.
    BigZ,
    /// `[` (forward = false) or `]` (forward = true); the same key again completes it.
    Bracket { forward: bool },
    /// `m`: the next key names the mark to set.
    Mark,
    /// `'` (exact = false) or `` ` `` (exact = true): the next key names the mark.
    Quote { exact: bool },
    /// `f`, `F`, `t`, `T`: the next key is the character to find.
    Find(FindKind),
    /// `i` or `a` after `y` or in visual mode: the next key names the object.
    Object { around: bool },
    /// `Ctrl-w`: `w`, `h`, `l`, `p`.
    Window,
    /// `Space`, then a command or a group key (`s`, `z`, `r`, ...), then a command.
    Leader(Option<char>),
}

impl Prefix {
    /// True when the prefix completes to a motion or text object, so it may follow `y`.
    fn ends_in_target(self) -> bool {
        matches!(
            self,
            Prefix::G | Prefix::Bracket { .. } | Prefix::Find(_) | Prefix::Object { .. }
        )
    }

    fn kind(self) -> PendingKind {
        match self {
            Prefix::G => PendingKind::G,
            Prefix::Z => PendingKind::Z,
            Prefix::BigZ => PendingKind::BigZ,
            Prefix::Bracket { forward } => PendingKind::Bracket { forward },
            Prefix::Mark => PendingKind::Mark,
            Prefix::Quote { exact } => PendingKind::Quote { exact },
            Prefix::Find(_) => PendingKind::Find,
            Prefix::Object { around } => PendingKind::Object { around },
            Prefix::Window => PendingKind::Window,
            Prefix::Leader(group) => PendingKind::Leader { group },
        }
    }
}

/// A key event reduced to what the key table matches on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Key {
    /// A character with no modifier; Shift is already in the character (`G`).
    Char(char),
    /// Ctrl plus a character.
    Ctrl(char),
    /// A non-character key with no modifiers.
    Special(KeyCode),
}

impl Key {
    /// `None` for combinations the parser never binds (Alt, Shift-arrow, Ctrl-Home, ...).
    fn from_event(event: KeyEvent) -> Option<Key> {
        match event.code {
            KeyCode::Char(c) => {
                // Terminals report `G` as Shift + 'G': the character already says it.
                let mods = event.modifiers - KeyModifiers::SHIFT;
                if mods.is_empty() {
                    Some(Key::Char(c))
                } else if mods == KeyModifiers::CONTROL {
                    Some(Key::Ctrl(c))
                } else {
                    None
                }
            }
            code if event.modifiers.is_empty() => Some(Key::Special(code)),
            _ => None,
        }
    }
}

/// What a key (or a completed prefix) means, before counts and a pending `y` apply.
#[derive(Debug, Clone, Copy)]
enum Action {
    /// Moves the cursor, or is what a pending `y` yanks over.
    Motion(Motion),
    /// Scrolls the view.
    Scroll(Scroll),
    /// Any other complete command; none of these may follow `y`.
    Command(Command),
    /// Wait for one more key.
    Prefix(Prefix),
    /// `y` in normal mode: start a yank, or `yy` when one is pending.
    Yank,
    /// `i`/`a` + `w W s p`.
    Object(TextObject),
}

/// A `y` waiting for its target.
#[derive(Debug, Clone, Copy)]
struct PendingYank {
    /// Count typed before the `y` (the `2` in `2y3w`).
    count: Option<usize>,
}

/// Turns key events into reader [`Command`]s, one key at a time.
///
/// Counts may come before a command (`3w`) and on both sides of `y`
/// (`2y3w` yanks over 6 words). A key that does not continue the pending
/// sequence clears it and is reported as [`Feed::Ignored`].
#[derive(Debug, Default)]
pub struct VimParser {
    /// Count being typed: before the command, or after `y` when one is pending.
    count: Option<usize>,
    yank: Option<PendingYank>,
    prefix: Option<Prefix>,
    /// Keys of the pending sequence, for the status row.
    keys: String,
}

impl VimParser {
    /// Feed one key. `in_visual` changes the meaning of `o`, `y`, `i` and `a`.
    pub fn feed(&mut self, event: KeyEvent, in_visual: bool) -> Feed {
        let Some(key) = Key::from_event(event) else {
            return self.ignore();
        };
        if matches!(key, Key::Special(KeyCode::Esc) | Key::Ctrl('c')) {
            return self.finish(Command::Escape);
        }
        match key {
            // As Spacemacs and Doom show the leader: `SPC s`.
            Key::Char(' ') => self.keys.push_str("SPC "),
            Key::Char(c) => self.keys.push(c),
            _ => {}
        }
        let action = match self.prefix.take() {
            Some(prefix) => complete(prefix, key),
            None => {
                if let Some(digit) = self.count_digit(key) {
                    let count = self.count.unwrap_or(0);
                    self.count = Some(count.saturating_mul(10).saturating_add(digit));
                    return self.pending();
                }
                lookup(key, self.total_count(), in_visual, self.yank.is_some())
            }
        };
        match action {
            Some(action) => self.apply(action),
            None => self.ignore(),
        }
    }

    /// True when no count or prefix is pending.
    pub fn is_idle(&self) -> bool {
        self.count.is_none() && self.yank.is_none() && self.prefix.is_none()
    }

    /// What the next key would complete, for the which-key panel: the pending
    /// prefix, else [`PendingKind::Yank`] while a `y` waits (a count typed
    /// after it included). `None` when idle or when only a count is pending.
    pub fn pending_kind(&self) -> Option<PendingKind> {
        match self.prefix {
            Some(prefix) => Some(prefix.kind()),
            None => self.yank.map(|_| PendingKind::Yank),
        }
    }

    /// Drop any pending count or prefix.
    pub fn reset(&mut self) {
        self.count = None;
        self.yank = None;
        self.prefix = None;
        self.keys.clear();
    }

    /// The digit `key` adds to the count: `1`-`9` always, `0` only once a count has started.
    fn count_digit(&self, key: Key) -> Option<usize> {
        let Key::Char(c) = key else { return None };
        let digit = c.to_digit(10)? as usize;
        (digit != 0 || self.count.is_some()).then_some(digit)
    }

    /// The count a command gets: the counts before and after `y`, multiplied.
    fn total_count(&self) -> Option<usize> {
        let before = self.yank.and_then(|yank| yank.count);
        match (before, self.count) {
            (Some(a), Some(b)) => Some(a.saturating_mul(b)),
            (a, b) => a.or(b),
        }
    }

    /// Apply counts and a pending `y` to what the key meant.
    fn apply(&mut self, action: Action) -> Feed {
        let count = self.total_count();
        let yanking = self.yank.is_some();
        match action {
            Action::Motion(motion) if yanking => self.finish(Command::Yank {
                target: YankTarget::Motion(motion),
                count,
            }),
            Action::Motion(motion) => self.finish(Command::Move { motion, count }),
            Action::Object(object) if yanking => self.finish(Command::Yank {
                target: YankTarget::Object(object),
                count,
            }),
            Action::Object(object) => self.finish(Command::SelectObject(object)),
            Action::Yank if yanking => self.finish(Command::Yank {
                target: YankTarget::Line,
                count,
            }),
            Action::Yank => {
                self.yank = Some(PendingYank {
                    count: self.count.take(),
                });
                self.pending()
            }
            Action::Prefix(prefix) if !yanking || prefix.ends_in_target() => {
                self.prefix = Some(prefix);
                self.pending()
            }
            Action::Scroll(scroll) if !yanking => self.finish(Command::Scroll { scroll, count }),
            Action::Command(command) if !yanking => self.finish(command),
            Action::Prefix(_) | Action::Scroll(_) | Action::Command(_) => self.ignore(),
        }
    }

    fn pending(&self) -> Feed {
        Feed::Pending(self.keys.clone())
    }

    fn finish(&mut self, command: Command) -> Feed {
        self.reset();
        Feed::Command(command)
    }

    fn ignore(&mut self) -> Feed {
        self.reset();
        Feed::Ignored
    }
}

/// The key table: what `key` means when no prefix is pending. `count` is the
/// count the command would get; `yanking` is true while `y` waits for a target.
fn lookup(key: Key, count: Option<usize>, visual: bool, yanking: bool) -> Option<Action> {
    use Action::{Command as Cmd, Motion as Mv, Prefix as Pre, Scroll as Sc};

    let action = match key {
        Key::Char(c) => match c {
            'h' => Mv(Motion::Left),
            'l' => Mv(Motion::Right),
            'j' => Mv(Motion::Down),
            'k' => Mv(Motion::Up),
            '0' => Mv(Motion::LineStart),
            '^' => Mv(Motion::FirstNonBlank),
            '$' => Mv(Motion::LineEnd),
            'w' => Mv(Motion::WordFwd { big: false }),
            'W' => Mv(Motion::WordFwd { big: true }),
            'b' => Mv(Motion::WordBack { big: false }),
            'B' => Mv(Motion::WordBack { big: true }),
            'e' => Mv(Motion::WordEnd { big: false }),
            'E' => Mv(Motion::WordEnd { big: true }),
            ';' => Mv(Motion::RepeatFind { reverse: false }),
            ',' => Mv(Motion::RepeatFind { reverse: true }),
            '(' => Mv(Motion::SentenceBack),
            ')' => Mv(Motion::SentenceFwd),
            '{' => Mv(Motion::ParaBack),
            '}' => Mv(Motion::ParaFwd),
            'G' => Mv(Motion::FileEnd),
            '%' if count.is_some() => Mv(Motion::Percent),
            'H' => Mv(Motion::WindowTop),
            'M' => Mv(Motion::WindowMiddle),
            'L' => Mv(Motion::WindowBottom),

            'f' => Pre(Prefix::Find(FindKind::F)),
            'F' => Pre(Prefix::Find(FindKind::BackF)),
            't' => Pre(Prefix::Find(FindKind::T)),
            'T' => Pre(Prefix::Find(FindKind::BackT)),
            'g' => Pre(Prefix::G),
            'z' => Pre(Prefix::Z),
            'Z' => Pre(Prefix::BigZ),
            '[' => Pre(Prefix::Bracket { forward: false }),
            ']' => Pre(Prefix::Bracket { forward: true }),
            'm' => Pre(Prefix::Mark),
            '\'' => Pre(Prefix::Quote { exact: false }),
            '`' => Pre(Prefix::Quote { exact: true }),
            'i' | 'a' if visual || yanking => Pre(Prefix::Object { around: c == 'a' }),
            's' => Cmd(Command::Label { structural: false }),
            'S' => Cmd(Command::Label { structural: true }),
            ':' => Cmd(Command::CommandLine),
            'R' => Cmd(Command::ToggleSidebar),
            'K' => Cmd(Command::Popup),

            'y' if visual => Cmd(Command::Yank {
                target: YankTarget::Selection,
                count: None,
            }),
            'y' => Action::Yank,
            'o' if visual => Cmd(Command::SwapVisualEnds),
            'o' => Cmd(Command::ToggleOutline),
            'v' => Cmd(Command::Visual(VisualKind::Char)),
            'V' => Cmd(Command::Visual(VisualKind::Line)),

            'd' => Sc(Scroll::HalfDown),
            'u' => Sc(Scroll::HalfUp),
            // The leader key, as in LazyVim: a menu of commands.
            ' ' => Pre(Prefix::Leader(None)),

            '/' => Cmd(Command::StartSearch { forward: true }),
            // `?` is help here, not vim's backward search: `/` then `N`
            // searches backward.
            '?' => Cmd(Command::ToggleHelp),
            'n' => Cmd(Command::SearchNext {
                reverse: false,
                count,
            }),
            'N' => Cmd(Command::SearchNext {
                reverse: true,
                count,
            }),
            '*' => Cmd(Command::SearchWord {
                forward: true,
                count,
            }),
            '#' => Cmd(Command::SearchWord {
                forward: false,
                count,
            }),

            'q' => Cmd(Command::Quit),
            _ => return None,
        },
        Key::Ctrl(c) => match c {
            'e' => Sc(Scroll::LineDown),
            'y' => Sc(Scroll::LineUp),
            'd' => Sc(Scroll::HalfDown),
            'u' => Sc(Scroll::HalfUp),
            'f' => Sc(Scroll::PageDown),
            'b' => Sc(Scroll::PageUp),
            'o' => Cmd(Command::JumpOlder { count }),
            // Most terminals send Ctrl-i as Tab; some report it as is.
            'i' => Cmd(Command::JumpNewer { count }),
            'w' => Pre(Prefix::Window),
            // As LazyVim's window keys; Backspace is a separate key.
            'h' => Cmd(Command::Window(WindowCmd::Left)),
            'l' => Cmd(Command::Window(WindowCmd::Right)),
            _ => return None,
        },
        Key::Special(code) => match code {
            KeyCode::Left | KeyCode::Backspace => Mv(Motion::Left),
            KeyCode::Right => Mv(Motion::Right),
            KeyCode::Down | KeyCode::Enter => Mv(Motion::Down),
            KeyCode::Up => Mv(Motion::Up),
            KeyCode::Home => Mv(Motion::LineStart),
            KeyCode::End => Mv(Motion::LineEnd),
            KeyCode::PageDown => Sc(Scroll::PageDown),
            KeyCode::PageUp => Sc(Scroll::PageUp),
            KeyCode::Tab => Cmd(Command::JumpNewer { count }),
            KeyCode::F(1) => Cmd(Command::ToggleHelp),
            _ => return None,
        },
    };
    Some(action)
}

/// What the key after `prefix` means; `None` when it does not complete it.
fn complete(prefix: Prefix, key: Key) -> Option<Action> {
    use Action::{Command as Cmd, Motion as Mv, Object as Obj, Scroll as Sc};

    let c = match (prefix, key) {
        (Prefix::Window, Key::Ctrl('w')) => 'w',
        (_, Key::Char(c)) => c,
        _ => return None,
    };
    let action = match (prefix, c) {
        (Prefix::G, 'g') => Mv(Motion::FileStart),
        (Prefix::G, 'e') => Mv(Motion::WordEndBack { big: false }),
        (Prefix::G, 'E') => Mv(Motion::WordEndBack { big: true }),
        (Prefix::G, 'j') => Mv(Motion::Down),
        (Prefix::G, 'k') => Mv(Motion::Up),
        // LSP's "references": where the work under the cursor is cited.
        (Prefix::G, 'r') => Cmd(Command::References),
        (Prefix::G, 'x') => Cmd(Command::OpenLink),
        (Prefix::G, 'd') => Cmd(Command::GotoTarget),
        (Prefix::G, 'z') => Cmd(Command::OpenInZotero),
        (Prefix::Z, 'z') => Sc(Scroll::CursorCenter),
        (Prefix::Z, 't') => Sc(Scroll::CursorTop),
        (Prefix::Z, 'b') => Sc(Scroll::CursorBottom),
        (Prefix::Z, 'j') => Mv(Motion::SectionFwd),
        (Prefix::Z, 'k') => Mv(Motion::SectionBack),
        (Prefix::Z, c) => Cmd(Command::Fold(fold(c)?)),
        (Prefix::BigZ, 'Z' | 'Q') => Cmd(Command::Quit),
        (Prefix::Bracket { forward: false }, '[') => Mv(Motion::SectionBack),
        (Prefix::Bracket { forward: true }, ']') => Mv(Motion::SectionFwd),
        (Prefix::Bracket { forward }, 'c' | 'h' | 'a' | 'r' | 'n' | 'f' | 't' | 'e' | 'u') => {
            Mv(Motion::Review {
                kind: match c {
                    // `h` for hunk, as gitsigns in LazyVim.
                    'c' | 'h' => ReviewKind::Change,
                    'a' => ReviewKind::Comment,
                    'r' => ReviewKind::Citation,
                    'n' => ReviewKind::Note,
                    'f' => ReviewKind::Figure,
                    't' => ReviewKind::Table,
                    'e' => ReviewKind::Equation,
                    _ => ReviewKind::Link,
                },
                forward,
            })
        }
        (Prefix::Leader(group), c) => return leader(group, c),
        (Prefix::Window, 'w') => Cmd(Command::Window(WindowCmd::Next)),
        (Prefix::Window, 'h') => Cmd(Command::Window(WindowCmd::Left)),
        (Prefix::Window, 'l') => Cmd(Command::Window(WindowCmd::Right)),
        (Prefix::Window, 'p') => Cmd(Command::Window(WindowCmd::Previous)),
        (Prefix::Window, 'c' | 'q' | 'o') => Cmd(Command::Window(WindowCmd::Close)),
        (Prefix::Find(kind), c) => Mv(Motion::Find { kind, c }),
        (Prefix::Mark, 'a'..='z') => Cmd(Command::SetMark(c)),
        (Prefix::Quote { exact }, 'a'..='z') => Cmd(Command::JumpMark { mark: c, exact }),
        // `''` and ``` `` ``` both mean the position before the last jump, stored as '`'.
        (Prefix::Quote { exact }, '\'' | '`') => Cmd(Command::JumpMark { mark: '`', exact }),
        (Prefix::Object { around }, 'w') => Obj(TextObject::Word { around, big: false }),
        (Prefix::Object { around }, 'W') => Obj(TextObject::Word { around, big: true }),
        (Prefix::Object { around }, 's') => Obj(TextObject::Sentence { around }),
        (Prefix::Object { around }, 'p') => Obj(TextObject::Paragraph { around }),
        _ => return None,
    };
    Some(action)
}

/// `Space` (then `group`) and `c`: a group, or a command.
fn leader(group: Option<char>, c: char) -> Option<Action> {
    use Action::{Command as Cmd, Prefix as Pre};
    use LeaderCmd as L;

    let pick = |k| Cmd(Command::Leader(L::Pick(k)));
    let run = |cmd| Cmd(Command::Leader(cmd));
    let action = match (group, c) {
        // The top level and the groups follow LazyVim where doxx has the
        // same thing: `e` explorer, `x` Trouble's list, `c s` the outline,
        // `u` toggles, `w` windows, `f o` open in the system app.
        (None, ' ') => pick(PickKind::Headings),
        (None, '/') => pick(PickKind::Text),
        (None, ':') => Cmd(Command::CommandLine),
        (None, '?') => Cmd(Command::ToggleHelp),
        (None, 'e' | 'o') => Cmd(Command::ToggleOutline),
        (None, 's' | 'z' | 'r' | 'u' | 'y' | 'w' | 'x' | 'c' | 'f' | 'q') => {
            Pre(Prefix::Leader(Some(c)))
        }

        (Some('s'), 's') => pick(PickKind::Headings),
        (Some('s'), 'f') => pick(PickKind::Figures),
        (Some('s'), 't') => pick(PickKind::Tables),
        (Some('s'), 'e') => pick(PickKind::Equations),
        (Some('s'), 'c') => pick(PickKind::Citations),
        (Some('s'), 'a') => pick(PickKind::Comments),
        (Some('s'), 'n') => pick(PickKind::Notes),
        (Some('s'), 'l') => pick(PickKind::Links),
        (Some('s'), 'm') => pick(PickKind::Marks),
        (Some('s'), 'j') => pick(PickKind::Jumps),
        (Some('s'), 'g' | 'b') => pick(PickKind::Text),
        (Some('s'), 'w') => run(L::GrepWord),
        (Some('s'), 'R') => run(L::Resume),
        (Some('s'), 'k' | 'h') => Cmd(Command::ToggleHelp),

        (Some('z'), 'z') => Cmd(Command::OpenInZotero),
        (Some('z'), 'o') => Cmd(Command::OpenLink),
        (Some('z'), 'd') => Cmd(Command::GotoTarget),
        (Some('z'), 'r') => Cmd(Command::References),
        (Some('z'), 'k') => Cmd(Command::Popup),
        (Some('z'), 'y') => run(L::CopyReference),
        (Some('z'), 'm') => pick(PickKind::Missing),
        (Some('z'), 'c') => pick(PickKind::Citations),

        (Some('r'), 'r') => Cmd(Command::CycleReview),
        (Some('r'), 'm') => run(L::SetReview(ReviewMode::Markup)),
        (Some('r'), 'f') => run(L::SetReview(ReviewMode::Final)),
        (Some('r'), 'o') => run(L::SetReview(ReviewMode::Original)),
        (Some('r'), 's') => Cmd(Command::ToggleSidebar),
        (Some('r'), 'c') => run(L::SidebarTab(ReviewKind::Change)),
        (Some('r'), 'a') => run(L::SidebarTab(ReviewKind::Comment)),
        (Some('r'), 'n') => run(L::SidebarTab(ReviewKind::Note)),

        (Some('x'), 'x') => Cmd(Command::ToggleSidebar),

        (Some('c'), 's') => Cmd(Command::ToggleOutline),

        (Some('f'), 'o') => run(L::OpenFile),
        (Some('f'), 's') => run(L::SaveAs),

        (Some('u'), 'i') => run(L::Toggle(UiToggle::Images)),
        (Some('u'), 'c') => run(L::Toggle(UiToggle::Color)),
        (Some('u'), 'w' | 'z') => run(L::Toggle(UiToggle::TextWidth)),
        (Some('u'), 'S') => run(L::Toggle(UiToggle::SmoothScroll)),
        (Some('u'), 'k') => run(L::Toggle(UiToggle::WhichKey)),
        (Some('u'), 'h') => run(L::Toggle(UiToggle::Highlight)),
        (Some('u'), 'b') => run(L::Toggle(UiToggle::Background)),
        (Some('u'), 'l') => run(L::Toggle(UiToggle::Number)),
        (Some('u'), 'L') => run(L::Toggle(UiToggle::RelativeNumber)),
        (Some('u'), 'r') => Cmd(Command::Escape),

        (Some('y'), 'y') => Cmd(Command::Yank {
            target: YankTarget::Line,
            count: None,
        }),
        (Some('y'), 'p') => Cmd(Command::Yank {
            target: YankTarget::Object(TextObject::Paragraph { around: false }),
            count: None,
        }),
        (Some('y'), 'd') => Cmd(Command::CopyDocument),
        (Some('y'), 'r') => run(L::CopyReference),

        (Some('w'), 'w') => Cmd(Command::Window(WindowCmd::Next)),
        (Some('w'), 'h') => Cmd(Command::Window(WindowCmd::Left)),
        (Some('w'), 'l') => Cmd(Command::Window(WindowCmd::Right)),
        (Some('w'), 'p') => Cmd(Command::Window(WindowCmd::Previous)),
        (Some('w'), 'd') => Cmd(Command::Window(WindowCmd::Close)),

        (Some('q'), 'q') => Cmd(Command::Quit),
        _ => return None,
    };
    Some(action)
}

/// The fold command `z` + `c` names.
fn fold(c: char) -> Option<Fold> {
    Some(match c {
        'c' => Fold::Close,
        'o' => Fold::Open,
        'a' => Fold::Toggle,
        'C' => Fold::CloseRecursive,
        'O' => Fold::OpenRecursive,
        'A' => Fold::ToggleRecursive,
        'M' => Fold::CloseAll,
        'R' => Fold::OpenAll,
        'm' => Fold::More,
        'r' => Fold::Less,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vim::Motion::*;
    use crate::vim::{Fold, PendingKind};

    /// A character key as a terminal reports it: upper-case letters carry Shift.
    fn key(c: char) -> KeyEvent {
        let mods = if c.is_ascii_uppercase() {
            KeyModifiers::SHIFT
        } else {
            KeyModifiers::NONE
        };
        KeyEvent::new(KeyCode::Char(c), mods)
    }

    fn ctrl(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL)
    }

    fn special(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn esc() -> KeyEvent {
        special(KeyCode::Esc)
    }

    fn feed_str(p: &mut VimParser, s: &str, visual: bool) -> Vec<Feed> {
        s.chars().map(|c| p.feed(key(c), visual)).collect()
    }

    /// Last feed of `s` typed into a fresh parser in normal mode.
    fn last(s: &str) -> Feed {
        let mut p = VimParser::default();
        feed_str(&mut p, s, false).pop().expect("non-empty input")
    }

    /// Last feed of `s` typed into a fresh parser in visual mode.
    fn last_v(s: &str) -> Feed {
        let mut p = VimParser::default();
        feed_str(&mut p, s, true).pop().expect("non-empty input")
    }

    /// Feed of `prefix` then `k` in normal mode.
    fn after(prefix: &str, k: KeyEvent) -> Feed {
        let mut p = VimParser::default();
        feed_str(&mut p, prefix, false);
        p.feed(k, false)
    }

    fn last_key(k: KeyEvent) -> Feed {
        after("", k)
    }

    fn cmd(c: Command) -> Feed {
        Feed::Command(c)
    }

    fn mv(motion: Motion, count: Option<usize>) -> Feed {
        cmd(Command::Move { motion, count })
    }

    fn sc(scroll: Scroll, count: Option<usize>) -> Feed {
        cmd(Command::Scroll { scroll, count })
    }

    fn yank(target: YankTarget, count: Option<usize>) -> Feed {
        cmd(Command::Yank { target, count })
    }

    fn pending(s: &str) -> Feed {
        Feed::Pending(s.into())
    }

    #[test]
    fn count_and_motion() {
        assert_eq!(last("3w"), mv(WordFwd { big: false }, Some(3)));
        assert_eq!(last("w"), mv(WordFwd { big: false }, None));
    }

    #[test]
    fn zero_is_line_start_unless_counting() {
        assert_eq!(last("0"), mv(LineStart, None));
        assert_eq!(last("10j"), mv(Down, Some(10)));
        assert_eq!(last("100j"), mv(Down, Some(100)));
    }

    #[test]
    fn gg_and_counted_g() {
        assert_eq!(last("gg"), mv(FileStart, None));
        assert_eq!(last("5gg"), mv(FileStart, Some(5)));
        assert_eq!(last("G"), mv(FileEnd, None));
        assert_eq!(last("42G"), mv(FileEnd, Some(42)));
    }

    #[test]
    fn pending_shows_keys() {
        let mut p = VimParser::default();
        assert_eq!(p.feed(key('2'), false), pending("2"));
        assert_eq!(p.feed(key('g'), false), pending("2g"));
        for s in [
            "10", "y", "y2", "2y3", "yi", "ya", "yg", "yf", "y]", "m", "'", "`", "f", "T", "]",
            "[", "z", "Z", "3f",
        ] {
            assert_eq!(last(s), pending(s), "{s}");
        }
        assert_eq!(last_v("i"), pending("i"));
        assert_eq!(last_v("a"), pending("a"));
    }

    #[test]
    fn each_key_of_a_sequence_reports() {
        let mut p = VimParser::default();
        assert_eq!(
            feed_str(&mut p, "2y3w", false),
            vec![
                pending("2"),
                pending("2y"),
                pending("2y3"),
                yank(YankTarget::Motion(WordFwd { big: false }), Some(6)),
            ]
        );
        assert!(p.is_idle());
    }

    #[test]
    fn character_and_line_motions() {
        assert_eq!(last("h"), mv(Left, None));
        assert_eq!(last("l"), mv(Right, None));
        assert_eq!(last("j"), mv(Down, None));
        assert_eq!(last("k"), mv(Up, None));
        assert_eq!(last("^"), mv(FirstNonBlank, None));
        assert_eq!(last("$"), mv(LineEnd, None));
        assert_eq!(last("gj"), mv(Down, None));
        assert_eq!(last("2gk"), mv(Up, Some(2)));
    }

    #[test]
    fn special_keys() {
        assert_eq!(last_key(special(KeyCode::Left)), mv(Left, None));
        assert_eq!(last_key(special(KeyCode::Backspace)), mv(Left, None));
        assert_eq!(last_key(special(KeyCode::Right)), mv(Right, None));
        assert_eq!(last_key(special(KeyCode::Down)), mv(Down, None));
        assert_eq!(last_key(special(KeyCode::Enter)), mv(Down, None));
        assert_eq!(last_key(special(KeyCode::Up)), mv(Up, None));
        assert_eq!(last_key(special(KeyCode::Home)), mv(LineStart, None));
        assert_eq!(last_key(special(KeyCode::End)), mv(LineEnd, None));
        assert_eq!(last_key(special(KeyCode::F(1))), cmd(Command::ToggleHelp));
        assert_eq!(after("4", special(KeyCode::Down)), mv(Down, Some(4)));
    }

    #[test]
    fn word_motions() {
        assert_eq!(last("b"), mv(WordBack { big: false }, None));
        assert_eq!(last("e"), mv(WordEnd { big: false }, None));
        assert_eq!(last("W"), mv(WordFwd { big: true }, None));
        assert_eq!(last("B"), mv(WordBack { big: true }, None));
        assert_eq!(last("E"), mv(WordEnd { big: true }, None));
        assert_eq!(last("ge"), mv(WordEndBack { big: false }, None));
        assert_eq!(last("3gE"), mv(WordEndBack { big: true }, Some(3)));
    }

    #[test]
    fn find_char() {
        assert_eq!(
            last("f,"),
            mv(
                Find {
                    kind: FindKind::F,
                    c: ','
                },
                None
            )
        );
        assert_eq!(
            last("F("),
            mv(
                Find {
                    kind: FindKind::BackF,
                    c: '('
                },
                None
            )
        );
        assert_eq!(
            last("2t."),
            mv(
                Find {
                    kind: FindKind::T,
                    c: '.'
                },
                Some(2)
            )
        );
        assert_eq!(
            last("TA"),
            mv(
                Find {
                    kind: FindKind::BackT,
                    c: 'A'
                },
                None
            )
        );
        // A digit after `f` is the character, not a count.
        assert_eq!(
            last("f2"),
            mv(
                Find {
                    kind: FindKind::F,
                    c: '2'
                },
                None
            )
        );
        assert_eq!(last(";"), mv(RepeatFind { reverse: false }, None));
        assert_eq!(last("3,"), mv(RepeatFind { reverse: true }, Some(3)));
        assert_eq!(after("f", special(KeyCode::Enter)), Feed::Ignored);
    }

    #[test]
    fn sentences_paragraphs_window() {
        assert_eq!(last("("), mv(SentenceBack, None));
        assert_eq!(last(")"), mv(SentenceFwd, None));
        assert_eq!(last("{"), mv(ParaBack, None));
        assert_eq!(last("3}"), mv(ParaFwd, Some(3)));
        assert_eq!(last("H"), mv(WindowTop, None));
        assert_eq!(last("M"), mv(WindowMiddle, None));
        assert_eq!(last("L"), mv(WindowBottom, None));
    }

    #[test]
    fn brackets() {
        assert_eq!(last("]]"), mv(SectionFwd, None));
        assert_eq!(last("[["), mv(SectionBack, None));
        assert_eq!(last("2]]"), mv(SectionFwd, Some(2)));
        assert_eq!(last("[]"), Feed::Ignored);
        assert_eq!(last("]["), Feed::Ignored);
    }

    #[test]
    fn percent_needs_a_count() {
        assert_eq!(last("%"), Feed::Ignored);
        assert_eq!(last("50%"), mv(Percent, Some(50)));
        assert_eq!(last("y%"), Feed::Ignored);
        assert_eq!(last("y50%"), yank(YankTarget::Motion(Percent), Some(50)));
    }

    #[test]
    fn yank_forms() {
        assert_eq!(last("yy"), yank(YankTarget::Line, None));
        assert_eq!(last("3yy"), yank(YankTarget::Line, Some(3)));
        assert_eq!(
            last("y2w"),
            yank(YankTarget::Motion(WordFwd { big: false }), Some(2))
        );
        assert_eq!(
            last("2yw"),
            yank(YankTarget::Motion(WordFwd { big: false }), Some(2))
        );
        assert_eq!(
            last("2y3w"),
            yank(YankTarget::Motion(WordFwd { big: false }), Some(6))
        );
        assert_eq!(last("y0"), yank(YankTarget::Motion(LineStart), None));
        assert_eq!(last("yj"), yank(YankTarget::Motion(Down), None));
        assert_eq!(
            after("y", special(KeyCode::End)),
            yank(YankTarget::Motion(LineEnd), None)
        );
    }

    #[test]
    fn yank_text_objects() {
        assert_eq!(
            last("yip"),
            yank(
                YankTarget::Object(TextObject::Paragraph { around: false }),
                None
            )
        );
        assert_eq!(
            last("yap"),
            yank(
                YankTarget::Object(TextObject::Paragraph { around: true }),
                None
            )
        );
        assert_eq!(
            last("yiw"),
            yank(
                YankTarget::Object(TextObject::Word {
                    around: false,
                    big: false
                }),
                None
            )
        );
        assert_eq!(
            last("yaW"),
            yank(
                YankTarget::Object(TextObject::Word {
                    around: true,
                    big: true
                }),
                None
            )
        );
        assert_eq!(
            last("2yis"),
            yank(
                YankTarget::Object(TextObject::Sentence { around: false }),
                Some(2)
            )
        );
        assert_eq!(last("yix"), Feed::Ignored);
    }

    #[test]
    fn yank_over_multi_key_motions() {
        assert_eq!(
            last("yf,"),
            yank(
                YankTarget::Motion(Find {
                    kind: FindKind::F,
                    c: ','
                }),
                None
            )
        );
        assert_eq!(
            last("yt."),
            yank(
                YankTarget::Motion(Find {
                    kind: FindKind::T,
                    c: '.'
                }),
                None
            )
        );
        assert_eq!(last("ygg"), yank(YankTarget::Motion(FileStart), None));
        assert_eq!(last("yG"), yank(YankTarget::Motion(FileEnd), None));
        assert_eq!(last("y]]"), yank(YankTarget::Motion(SectionFwd), None));
        assert_eq!(
            last("y2ge"),
            yank(YankTarget::Motion(WordEndBack { big: false }), Some(2))
        );
    }

    #[test]
    fn yank_rejects_what_is_not_a_target() {
        for s in [
            "yd", "yu", "y ", "yz", "yZ", "ym", "y'", "y`", "y/", "yn", "y*", "yq", "yv", "yo",
            "yx",
        ] {
            assert_eq!(last(s), Feed::Ignored, "{s}");
        }
        assert_eq!(after("y", ctrl('d')), Feed::Ignored);
        assert_eq!(after("y", special(KeyCode::PageDown)), Feed::Ignored);
        assert_eq!(after("y", special(KeyCode::Tab)), Feed::Ignored);
    }

    #[test]
    fn visual_keys() {
        assert_eq!(last_v("y"), yank(YankTarget::Selection, None));
        assert_eq!(last_v("3y"), yank(YankTarget::Selection, None));
        assert_eq!(last_v("o"), cmd(Command::SwapVisualEnds));
        assert_eq!(
            last_v("ip"),
            cmd(Command::SelectObject(TextObject::Paragraph {
                around: false
            }))
        );
        assert_eq!(
            last_v("aw"),
            cmd(Command::SelectObject(TextObject::Word {
                around: true,
                big: false
            }))
        );
        assert_eq!(
            last_v("iW"),
            cmd(Command::SelectObject(TextObject::Word {
                around: false,
                big: true
            }))
        );
        assert_eq!(
            last_v("as"),
            cmd(Command::SelectObject(TextObject::Sentence { around: true }))
        );
        assert_eq!(last_v("ix"), Feed::Ignored);
        assert_eq!(last_v("v"), cmd(Command::Visual(VisualKind::Char)));
        assert_eq!(last_v("V"), cmd(Command::Visual(VisualKind::Line)));
        assert_eq!(last_v("3j"), mv(Down, Some(3)));
        assert_eq!(last_v("gg"), mv(FileStart, None));
        assert_eq!(last_v("d"), sc(Scroll::HalfDown, None));
        assert_eq!(VimParser::default().feed(esc(), true), cmd(Command::Escape));
        assert_eq!(last("o"), cmd(Command::ToggleOutline));
        assert_eq!(last("v"), cmd(Command::Visual(VisualKind::Char)));
        assert_eq!(last("V"), cmd(Command::Visual(VisualKind::Line)));
        // `i` and `a` mean nothing in normal mode without `y`.
        assert_eq!(last("i"), Feed::Ignored);
        assert_eq!(last("a"), Feed::Ignored);
    }

    #[test]
    fn marks_and_jumps() {
        assert_eq!(last("ma"), cmd(Command::SetMark('a')));
        assert_eq!(last("mA"), Feed::Ignored);
        assert_eq!(last("m1"), Feed::Ignored);
        assert_eq!(
            last("'a"),
            cmd(Command::JumpMark {
                mark: 'a',
                exact: false
            })
        );
        assert_eq!(
            last("`z"),
            cmd(Command::JumpMark {
                mark: 'z',
                exact: true
            })
        );
        assert_eq!(last("'1"), Feed::Ignored);
        assert_eq!(last_key(ctrl('o')), cmd(Command::JumpOlder { count: None }));
        assert_eq!(
            after("3", ctrl('o')),
            cmd(Command::JumpOlder { count: Some(3) })
        );
    }

    #[test]
    fn previous_position_mark_is_normalised() {
        let prev = |exact| cmd(Command::JumpMark { mark: '`', exact });
        assert_eq!(last("``"), prev(true));
        assert_eq!(last("''"), prev(false));
        assert_eq!(last("`'"), prev(true));
        assert_eq!(last("'`"), prev(false));
    }

    #[test]
    fn jump_newer_from_tab_and_ctrl_i() {
        assert_eq!(
            last_key(special(KeyCode::Tab)),
            cmd(Command::JumpNewer { count: None })
        );
        assert_eq!(last_key(ctrl('i')), cmd(Command::JumpNewer { count: None }));
        assert_eq!(
            after("2", special(KeyCode::Tab)),
            cmd(Command::JumpNewer { count: Some(2) })
        );
    }

    #[test]
    fn space_is_the_leader() {
        use crate::vim::{LeaderCmd, PickKind};
        assert_eq!(last(" "), Feed::Pending("SPC ".into()));
        assert_eq!(
            last("  "),
            cmd(Command::Leader(LeaderCmd::Pick(PickKind::Headings)))
        );
        assert_eq!(last(" s"), Feed::Pending("SPC s".into()));
        assert_eq!(
            last(" sf"),
            cmd(Command::Leader(LeaderCmd::Pick(PickKind::Figures)))
        );
        assert_eq!(last(" zz"), cmd(Command::OpenInZotero));
        assert_eq!(last(" zd"), cmd(Command::GotoTarget));
        assert_eq!(last(" qq"), cmd(Command::Quit));
        assert_eq!(last(" !"), Feed::Ignored);
        // Keys that mean the same in LazyVim.
        let lead = |c| cmd(Command::Leader(c));
        assert_eq!(last(" e"), cmd(Command::ToggleOutline));
        assert_eq!(last(" cs"), cmd(Command::ToggleOutline));
        assert_eq!(last(" xx"), cmd(Command::ToggleSidebar));
        assert_eq!(last(" fo"), lead(LeaderCmd::OpenFile));
        assert_eq!(last(" sR"), lead(LeaderCmd::Resume));
        assert_eq!(last(" sw"), lead(LeaderCmd::GrepWord));
        assert_eq!(last(" sb"), lead(LeaderCmd::Pick(PickKind::Text)));
        assert_eq!(last(" sj"), lead(LeaderCmd::Pick(PickKind::Jumps)));
        assert_eq!(last(" sh"), cmd(Command::ToggleHelp));
        assert_eq!(last(" wd"), cmd(Command::Window(WindowCmd::Close)));
        assert_eq!(last(" ur"), cmd(Command::Escape));
        let width = lead(LeaderCmd::Toggle(crate::vim::UiToggle::TextWidth));
        assert_eq!(last(" uz"), width);
        assert_eq!(last(" uw"), width);
        assert_eq!(
            last(" uS"),
            lead(LeaderCmd::Toggle(crate::vim::UiToggle::SmoothScroll))
        );
        // Spelling in LazyVim, so nothing here.
        assert_eq!(last(" us"), Feed::Ignored);
        assert_eq!(last(" s!"), Feed::Ignored);
        // Counts and a pending yank do not carry into the menu.
        assert_eq!(last("y "), Feed::Ignored);
    }

    #[test]
    fn brackets_jump_to_figures_tables_equations_and_links() {
        for (c, kind) in [
            ('f', ReviewKind::Figure),
            ('t', ReviewKind::Table),
            ('e', ReviewKind::Equation),
            ('u', ReviewKind::Link),
        ] {
            let motion = Motion::Review {
                kind,
                forward: true,
            };
            assert_eq!(last(&format!("]{c}")), mv(motion, None));
            assert_eq!(last(&format!("2]{c}")), mv(motion, Some(2)));
            let back = Motion::Review {
                kind,
                forward: false,
            };
            assert_eq!(last(&format!("[{c}")), mv(back, None));
        }
    }

    #[test]
    fn scrolls() {
        assert_eq!(last("d"), sc(Scroll::HalfDown, None));
        assert_eq!(last("3d"), sc(Scroll::HalfDown, Some(3)));
        assert_eq!(last("u"), sc(Scroll::HalfUp, None));
        assert_eq!(last("zz"), sc(Scroll::CursorCenter, None));
        assert_eq!(last("zt"), sc(Scroll::CursorTop, None));
        assert_eq!(last("zb"), sc(Scroll::CursorBottom, None));
        assert_eq!(last_key(ctrl('e')), sc(Scroll::LineDown, None));
        assert_eq!(after("5", ctrl('e')), sc(Scroll::LineDown, Some(5)));
        assert_eq!(last_key(ctrl('y')), sc(Scroll::LineUp, None));
        assert_eq!(last_key(ctrl('d')), sc(Scroll::HalfDown, None));
        assert_eq!(last_key(ctrl('u')), sc(Scroll::HalfUp, None));
        assert_eq!(last_key(ctrl('f')), sc(Scroll::PageDown, None));
        assert_eq!(last_key(ctrl('b')), sc(Scroll::PageUp, None));
        assert_eq!(
            last_key(special(KeyCode::PageDown)),
            sc(Scroll::PageDown, None)
        );
        assert_eq!(last_key(special(KeyCode::PageUp)), sc(Scroll::PageUp, None));
    }

    #[test]
    fn search_keys() {
        assert_eq!(last("/"), cmd(Command::StartSearch { forward: true }));
        assert_eq!(last("?"), cmd(Command::ToggleHelp));
        assert_eq!(
            last("n"),
            cmd(Command::SearchNext {
                reverse: false,
                count: None
            })
        );
        assert_eq!(
            last("2N"),
            cmd(Command::SearchNext {
                reverse: true,
                count: Some(2)
            })
        );
        assert_eq!(
            last("*"),
            cmd(Command::SearchWord {
                forward: true,
                count: None
            })
        );
        assert_eq!(
            last("3#"),
            cmd(Command::SearchWord {
                forward: false,
                count: Some(3)
            })
        );
    }

    #[test]
    fn quit_keys() {
        assert_eq!(last("q"), cmd(Command::Quit));
        assert_eq!(last("ZZ"), cmd(Command::Quit));
        assert_eq!(last("ZQ"), cmd(Command::Quit));
        assert_eq!(last("Zq"), Feed::Ignored);
    }

    #[test]
    fn unknown_sequence_is_ignored_and_resets() {
        let mut p = VimParser::default();
        assert_eq!(feed_str(&mut p, "5gq", false).pop(), Some(Feed::Ignored));
        assert!(p.is_idle());
        assert_eq!(p.feed(key('j'), false), mv(Down, None));
        // The key that breaks a sequence is not reread as a command of its own.
        assert_eq!(last("zx"), Feed::Ignored);
        assert_eq!(last("zl"), Feed::Ignored);
        assert_eq!(last("mG"), Feed::Ignored);
        assert_eq!(last("g2"), Feed::Ignored);
    }

    #[test]
    fn review_keys() {
        use crate::vim::{ReviewKind, WindowCmd};
        let review = |kind, forward| mv(Motion::Review { kind, forward }, None);
        assert_eq!(last("]c"), review(ReviewKind::Change, true));
        assert_eq!(last("[c"), review(ReviewKind::Change, false));
        assert_eq!(last("]a"), review(ReviewKind::Comment, true));
        assert_eq!(last("[r"), review(ReviewKind::Citation, false));
        assert_eq!(last("]n"), review(ReviewKind::Note, true));
        assert_eq!(
            last("3]c"),
            mv(
                Motion::Review {
                    kind: ReviewKind::Change,
                    forward: true
                },
                Some(3)
            )
        );
        assert_eq!(last("gr"), cmd(Command::References));
        assert_eq!(
            last("]h"),
            mv(
                Motion::Review {
                    kind: ReviewKind::Change,
                    forward: true
                },
                None
            )
        );
        assert_eq!(last("gx"), cmd(Command::OpenLink));
        assert_eq!(last("gd"), cmd(Command::GotoTarget));
        assert_eq!(last("gz"), cmd(Command::OpenInZotero));
        assert_eq!(last("R"), cmd(Command::ToggleSidebar));
        assert_eq!(last("K"), cmd(Command::Popup));
        let mut p = VimParser::default();
        let ctrl = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL);
        assert!(matches!(p.feed(ctrl('w'), false), Feed::Pending(_)));
        assert_eq!(
            p.feed(ctrl('w'), false),
            cmd(Command::Window(WindowCmd::Next))
        );
        p.feed(ctrl('w'), false);
        assert_eq!(
            p.feed(key('l'), false),
            cmd(Command::Window(WindowCmd::Right))
        );
        p.feed(ctrl('w'), false);
        assert_eq!(p.feed(key('x'), false), Feed::Ignored);
        for c in ['c', 'q', 'o'] {
            p.feed(ctrl('w'), false);
            assert_eq!(
                p.feed(key(c), false),
                cmd(Command::Window(WindowCmd::Close))
            );
        }
        assert_eq!(
            p.feed(ctrl('h'), false),
            cmd(Command::Window(WindowCmd::Left))
        );
        assert_eq!(
            p.feed(ctrl('l'), false),
            cmd(Command::Window(WindowCmd::Right))
        );
    }

    #[test]
    fn unbound_keys_are_ignored() {
        assert_eq!(last("x"), Feed::Ignored);
        assert_eq!(last("3x"), Feed::Ignored);
        assert_eq!(last_key(ctrl('x')), Feed::Ignored);
        assert_eq!(last_key(special(KeyCode::Insert)), Feed::Ignored);
        assert_eq!(last_key(special(KeyCode::F(2))), Feed::Ignored);
    }

    #[test]
    fn escape_cancels_pending() {
        let mut p = VimParser::default();
        p.feed(key('3'), false);
        assert_eq!(p.feed(esc(), false), cmd(Command::Escape));
        assert!(p.is_idle());
        assert_eq!(p.feed(key('j'), false), mv(Down, None));
        assert_eq!(last_key(esc()), cmd(Command::Escape));
        assert_eq!(last_key(ctrl('c')), cmd(Command::Escape));
        assert_eq!(after("yi", esc()), cmd(Command::Escape));
        assert_eq!(after("f", esc()), cmd(Command::Escape));
        assert_eq!(after("2y", ctrl('c')), cmd(Command::Escape));
    }

    #[test]
    fn shift_is_dropped_from_characters() {
        let shifted_g = KeyEvent::new(KeyCode::Char('G'), KeyModifiers::SHIFT);
        assert_eq!(last_key(shifted_g), mv(FileEnd, None));
        let plain_g = KeyEvent::new(KeyCode::Char('G'), KeyModifiers::NONE);
        assert_eq!(last_key(plain_g), mv(FileEnd, None));
        let shifted_dollar = KeyEvent::new(KeyCode::Char('$'), KeyModifiers::SHIFT);
        assert_eq!(last_key(shifted_dollar), mv(LineEnd, None));
        let ctrl_shift_d = KeyEvent::new(
            KeyCode::Char('d'),
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
        );
        assert_eq!(last_key(ctrl_shift_d), sc(Scroll::HalfDown, None));
        // Shift is kept on non-character keys, which are only bound bare.
        let shift_down = KeyEvent::new(KeyCode::Down, KeyModifiers::SHIFT);
        assert_eq!(last_key(shift_down), Feed::Ignored);
    }

    #[test]
    fn other_modifiers_are_ignored_and_reset() {
        let alt_j = KeyEvent::new(KeyCode::Char('j'), KeyModifiers::ALT);
        assert_eq!(last_key(alt_j), Feed::Ignored);
        let mut p = VimParser::default();
        p.feed(key('2'), false);
        assert_eq!(p.feed(alt_j, false), Feed::Ignored);
        assert!(p.is_idle());
        assert_eq!(p.feed(key('j'), false), mv(Down, None));
        let ctrl_down = KeyEvent::new(KeyCode::Down, KeyModifiers::CONTROL);
        assert_eq!(last_key(ctrl_down), Feed::Ignored);
    }

    #[test]
    fn is_idle_and_reset() {
        let mut p = VimParser::default();
        assert!(p.is_idle());
        for s in ["2", "y", "2y", "g", "f", "m", "'"] {
            feed_str(&mut p, s, false);
            assert!(!p.is_idle(), "{s}");
            p.reset();
            assert!(p.is_idle(), "{s}");
        }
        feed_str(&mut p, "5y", false);
        p.reset();
        assert_eq!(p.feed(key('j'), false), mv(Down, None));
    }

    #[test]
    fn fold_keys() {
        let fold = |f| cmd(Command::Fold(f));
        for (s, f) in [
            ("zc", Fold::Close),
            ("zo", Fold::Open),
            ("za", Fold::Toggle),
            ("zC", Fold::CloseRecursive),
            ("zO", Fold::OpenRecursive),
            ("zA", Fold::ToggleRecursive),
            ("zM", Fold::CloseAll),
            ("zR", Fold::OpenAll),
            ("zm", Fold::More),
            ("zr", Fold::Less),
        ] {
            assert_eq!(last(s), fold(f), "{s}");
            assert_eq!(last_v(s), fold(f), "{s} in visual mode");
        }
        // Fold commands take no count.
        assert_eq!(last("3zc"), fold(Fold::Close));
        // `z` is not a prefix that `y` takes, so `yzc` never yanks.
        let mut p = VimParser::default();
        assert_eq!(
            feed_str(&mut p, "yzc", false),
            vec![pending("y"), Feed::Ignored, Feed::Ignored]
        );
    }

    #[test]
    fn fold_motions() {
        assert_eq!(last("zj"), mv(SectionFwd, None));
        assert_eq!(last("zk"), mv(SectionBack, None));
        assert_eq!(last("3zj"), mv(SectionFwd, Some(3)));
        assert_eq!(last("2zk"), mv(SectionBack, Some(2)));
        assert_eq!(last_v("zj"), mv(SectionFwd, None));
        // `yzj` is not a yank: the `z` breaks the sequence.
        assert_eq!(last("y2z"), Feed::Ignored);
    }

    #[test]
    fn label_keys() {
        let label = |structural| cmd(Command::Label { structural });
        assert_eq!(last("s"), label(false));
        assert_eq!(last("S"), label(true));
        assert_eq!(last_v("s"), label(false));
        assert_eq!(last_v("S"), label(true));
        assert_eq!(last("3s"), label(false));
        // After `i`/`a`, `s` still names the sentence object.
        assert_eq!(
            last_v("is"),
            cmd(Command::SelectObject(TextObject::Sentence {
                around: false
            }))
        );
        assert_eq!(
            last("yas"),
            yank(
                YankTarget::Object(TextObject::Sentence { around: true }),
                None
            )
        );
    }

    #[test]
    fn command_line_key() {
        assert_eq!(last(":"), cmd(Command::CommandLine));
        assert_eq!(last("12:"), cmd(Command::CommandLine));
        assert_eq!(last_v(":"), cmd(Command::CommandLine));
    }

    #[test]
    fn new_commands_are_not_yank_targets() {
        for s in ["ys", "yS", "y:", "2y:", "y3s"] {
            assert_eq!(last(s), Feed::Ignored, "{s}");
        }
    }

    #[test]
    fn pending_kind_names_the_prefix() {
        let kind = |s: &str, visual: bool| {
            let mut p = VimParser::default();
            feed_str(&mut p, s, visual);
            p.pending_kind()
        };
        for (s, k) in [
            ("g", PendingKind::G),
            ("3g", PendingKind::G),
            ("z", PendingKind::Z),
            ("Z", PendingKind::BigZ),
            ("[", PendingKind::Bracket { forward: false }),
            ("]", PendingKind::Bracket { forward: true }),
            ("m", PendingKind::Mark),
            ("'", PendingKind::Quote { exact: false }),
            ("`", PendingKind::Quote { exact: true }),
            ("f", PendingKind::Find),
            ("F", PendingKind::Find),
            ("t", PendingKind::Find),
            ("2T", PendingKind::Find),
            ("yi", PendingKind::Object { around: false }),
            ("ya", PendingKind::Object { around: true }),
            ("y", PendingKind::Yank),
            ("2y", PendingKind::Yank),
            ("y3", PendingKind::Yank),
            ("yg", PendingKind::G),
            ("y]", PendingKind::Bracket { forward: true }),
            ("yt", PendingKind::Find),
        ] {
            assert_eq!(kind(s, false), Some(k), "{s}");
        }
        assert_eq!(kind("i", true), Some(PendingKind::Object { around: false }));
        assert_eq!(kind("a", true), Some(PendingKind::Object { around: true }));
        assert_eq!(kind("g", true), Some(PendingKind::G));
        // Nothing pending, or only a count: no panel.
        for s in ["", "3", "10", "gg", "gx", "yy", "zc", "s"] {
            assert_eq!(kind(s, false), None, "{s}");
        }
        let mut p = VimParser::default();
        feed_str(&mut p, "2y", false);
        p.feed(esc(), false);
        assert_eq!(p.pending_kind(), None);
    }

    #[test]
    fn huge_counts_saturate() {
        assert_eq!(last("99999999999999999999999j"), mv(Down, Some(usize::MAX)));
        assert_eq!(
            last("9999999999y9999999999j"),
            yank(YankTarget::Motion(Down), Some(usize::MAX))
        );
    }
}
