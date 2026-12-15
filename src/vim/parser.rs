//! Key sequence parser. Placeholder until implemented (see the plan, Task 4).

use crossterm::event::KeyEvent;

use super::Feed;

#[derive(Debug, Default)]
pub struct VimParser {}

impl VimParser {
    /// Feed one key. `in_visual` changes the meaning of `o`, `y`, `i` and `a`.
    pub fn feed(&mut self, _key: KeyEvent, _in_visual: bool) -> Feed {
        Feed::Ignored
    }

    /// True when no count or prefix is pending.
    pub fn is_idle(&self) -> bool {
        true
    }

    /// Drop any pending count or prefix.
    pub fn reset(&mut self) {}
}
