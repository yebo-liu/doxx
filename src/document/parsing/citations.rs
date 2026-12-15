//! Reference-manager fields: what an instruction is, and the works a
//! citation field describes (EndNote XML, CSL JSON from Zotero and others).

use crate::document::models::{CitationSource, CitedItem};

/// What a field instruction is.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldKind {
    Citation {
        source: CitationSource,
        items: Vec<CitedItem>,
        /// The text the reference manager says the field shows
        /// (`DisplayText`, `plainCitation`).
        display: Option<String>,
    },
    /// `EN.REFLIST`, `ZOTERO_BIBL`, `… CSL_BIBLIOGRAPHY`.
    Bibliography(CitationSource),
    /// `HYPERLINK "url"` → the URL; `HYPERLINK \l "name"` → `#name`.
    Hyperlink(String),
    /// `EN.CITE.DATA`: its payload belongs to the enclosing field.
    Data,
    Other,
}

/// Classify a complete instruction. `data` is the field's decoded `fldData`
/// payload (its own, or one handed up by a nested `EN.CITE.DATA` field).
pub fn classify(_instr: &str, _data: Option<&str>) -> FieldKind {
    FieldKind::Other
}

/// The works in an `<EndNote>` document, and the first `DisplayText`.
pub fn parse_endnote(_xml: &str) -> (Vec<CitedItem>, Option<String>) {
    (Vec::new(), None)
}

/// The works in a CSL citation (`{"citationItems": [...]}`), and its
/// `properties.plainCitation`.
pub fn parse_csl(_json: &str) -> (Vec<CitedItem>, Option<String>) {
    (Vec::new(), None)
}
