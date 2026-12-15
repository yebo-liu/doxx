//! Search over the text of every block.

use super::DocLayout;

/// A search query. `Query::new` applies smartcase: case-insensitive unless the
/// text contains an upper-case letter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    pub text: String,
    pub case_sensitive: bool,
    pub whole_word: bool,
}

impl Query {
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_string(),
            case_sensitive: text.chars().any(char::is_uppercase),
            whole_word: false,
        }
    }

    /// Whole-word query for `*` and `#`.
    pub fn word(text: &str) -> Self {
        Self {
            whole_word: true,
            ..Self::new(text)
        }
    }
}

/// A match: chars `start..end` of block `block`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Match {
    pub block: usize,
    pub start: usize,
    pub end: usize,
}

/// True for chars that make up words (vim's `iskeyword`, roughly).
pub fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn fold(c: char, case_sensitive: bool) -> char {
    if case_sensitive {
        c
    } else {
        // Single-char lowercase keeps indices aligned with the source text.
        c.to_lowercase().next().unwrap_or(c)
    }
}

/// Every non-overlapping occurrence of `q`, in document order.
pub fn search(layout: &DocLayout, q: &Query) -> Vec<Match> {
    let needle: Vec<char> = q.text.chars().map(|c| fold(c, q.case_sensitive)).collect();
    if needle.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (block, b) in layout.blocks.iter().enumerate() {
        let hay: Vec<char> = b.chars.iter().map(|&c| fold(c, q.case_sensitive)).collect();
        if hay.len() < needle.len() {
            continue;
        }
        let mut i = 0;
        while i + needle.len() <= hay.len() {
            if hay[i..i + needle.len()] == needle[..] {
                let end = i + needle.len();
                let bounded = !q.whole_word
                    || ((i == 0 || !is_word_char(hay[i - 1]))
                        && (end == hay.len() || !is_word_char(hay[end])));
                if bounded {
                    out.push(Match {
                        block,
                        start: i,
                        end,
                    });
                    i = end;
                    continue;
                }
            }
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::test_util::*;

    fn layout(paras: &[&str]) -> DocLayout {
        DocLayout::build(&doc(paras.iter().map(|p| para(p)).collect()), 40, &opts())
    }

    #[test]
    fn finds_every_match_char_indexed() {
        let l = layout(&["Ab ab AB", "café ab"]);
        let m = search(&l, &Query::new("ab"));
        assert_eq!(
            m.iter()
                .map(|m| (m.block, m.start, m.end))
                .collect::<Vec<_>>(),
            vec![(0, 0, 2), (0, 3, 5), (0, 6, 8), (1, 5, 7)]
        );
    }

    #[test]
    fn smartcase_upper_query_is_case_sensitive() {
        let l = layout(&["Ab ab AB"]);
        assert_eq!(search(&l, &Query::new("AB")).len(), 1);
    }

    #[test]
    fn whole_word_query() {
        let l = layout(&["pole poles pole."]);
        assert_eq!(search(&l, &Query::word("pole")).len(), 2);
    }

    #[test]
    fn empty_query_finds_nothing() {
        let l = layout(&["abc"]);
        assert!(search(&l, &Query::new("")).is_empty());
    }

    #[test]
    fn non_ascii_text_is_searched_by_char() {
        let l = layout(&["古地磁学 and 古地磁"]);
        let m = search(&l, &Query::new("古地磁"));
        assert_eq!(m.iter().map(|m| m.start).collect::<Vec<_>>(), vec![0, 9]);
    }
}
