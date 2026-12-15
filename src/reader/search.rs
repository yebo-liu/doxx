//! Search state: the active query, its matches, history and the prompt.

use crate::layout::{search, DocLayout, Match, Pos, Query, TextPos};

const MAX_HISTORY: usize = 50;

/// The `/` or `?` line being typed.
#[derive(Debug, Clone)]
pub struct Prompt {
    pub text: String,
    pub forward: bool,
    /// Where the search started, restored on Esc.
    pub origin: Pos,
    pub origin_top: usize,
    pub origin_want: u16,
    /// Query and matches before the prompt opened, restored on Esc.
    pub saved: (Option<Query>, Vec<Match>),
    /// Position in `history` while browsing it with Up/Down.
    pub hist: Option<usize>,
}

#[derive(Debug, Clone, Default)]
pub struct SearchState {
    pub query: Option<Query>,
    /// Direction of the last search (`/` forward, `?` backward).
    pub forward: bool,
    pub matches: Vec<Match>,
    pub history: Vec<String>,
    pub prompt: Option<Prompt>,
}

impl SearchState {
    /// Make `q` the active query and find its matches. Blocks do not depend on
    /// the window width, so matches stay valid across relayouts.
    pub fn set_query(&mut self, l: &DocLayout, q: Query) {
        self.matches = search(l, &q);
        self.query = Some(q);
    }

    pub fn push_history(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.history.retain(|h| h != text);
        self.history.push(text.to_string());
        if self.history.len() > MAX_HISTORY {
            self.history.remove(0);
        }
    }

    /// Index of the match containing `t`.
    pub fn current_at(&self, t: TextPos) -> Option<usize> {
        self.matches
            .iter()
            .position(|m| m.block == t.block && m.start <= t.ch && t.ch < m.end)
    }

    /// Next match after `from` (forward) or before it (backward), wrapping
    /// around the document. The flag says whether it wrapped.
    pub fn find(&self, from: TextPos, forward: bool) -> Option<(usize, bool)> {
        if self.matches.is_empty() {
            return None;
        }
        let key = |m: &Match| (m.block, m.start);
        let here = (from.block, from.ch);
        if forward {
            match self.matches.iter().position(|m| key(m) > here) {
                Some(i) => Some((i, false)),
                None => Some((0, true)),
            }
        } else {
            match self.matches.iter().rposition(|m| key(m) < here) {
                Some(i) => Some((i, false)),
                None => Some((self.matches.len() - 1, true)),
            }
        }
    }
}
