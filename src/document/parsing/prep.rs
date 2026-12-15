//! One pass over the package before docx-rs reads it.
//!
//! docx-rs drops some of what Word stores: field payloads (`w:fldData`), note
//! references, deleted field instructions and moved text. This pass rewrites
//! `word/document.xml` so that what it would drop arrives as text it keeps,
//! wrapped in private-use marker characters, at the exact place the original
//! element stood. It also reads the footnote and endnote bodies.
//!
//! | Found | Becomes |
//! | --- | --- |
//! | `<w:fldChar w:fldCharType="begin">` holding `<w:fldData>B64</w:fldData>` | the same `fldChar`, empty, then `<w:instrText>⟨Dn⟩</w:instrText>` |
//! | `<w:footnoteReference w:id="N"/>` | `<w:t>⟨FN⟩</w:t>` |
//! | `<w:endnoteReference w:id="N"/>` | `<w:t>⟨EN⟩</w:t>` |
//! | `w:delInstrText` | `w:instrText` |
//! | `w:moveFrom` / `w:moveTo` | `w:del` / `w:ins` |
//!
//! `⟨` is [`MARK_OPEN`] and `⟩` is [`MARK_CLOSE`].

use std::collections::HashMap;

/// Opens a marker written by [`prepare`]: U+E000, never present in Word text.
pub const MARK_OPEN: char = '\u{E000}';
/// Closes a marker: U+E001.
pub const MARK_CLOSE: char = '\u{E001}';

/// What a marker stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marker {
    /// Index into [`Prepared::field_data`]: the payload of the field whose
    /// begin `fldChar` held it.
    FieldData(usize),
    /// A footnote reference, by Word's note id.
    Footnote(i64),
    /// An endnote reference, by Word's note id.
    Endnote(i64),
}

/// A piece of text as [`split_markers`] cuts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Segment<'a> {
    Text(&'a str),
    Marker(Marker),
}

/// The result of [`prepare`].
#[derive(Debug, Default)]
pub struct Prepared {
    /// The rewritten package, or `None` when the original can be read as is.
    pub package: Option<Vec<u8>>,
    /// Base64-decoded `w:fldData` payloads, in document order.
    pub field_data: Vec<String>,
    /// Footnote id → final text (paragraphs joined with newlines).
    pub footnotes: HashMap<i64, String>,
    /// Endnote id → final text.
    pub endnotes: HashMap<i64, String>,
}

/// Rewrite `word/document.xml` (see the module docs) and read the note bodies.
pub fn prepare(_package: &[u8]) -> anyhow::Result<Prepared> {
    Ok(Prepared::default())
}

/// The document.xml rewrite on its own. Decoded payloads are appended to
/// `field_data`. `None` when nothing needed rewriting.
pub fn rewrite_document_xml(_xml: &str, _field_data: &mut Vec<String>) -> Option<String> {
    None
}

/// Note bodies from `footnotes.xml` (`tag` = "footnote") or `endnotes.xml`
/// (`tag` = "endnote"), skipping separators.
pub fn read_notes(_xml: &str, _tag: &str) -> HashMap<i64, String> {
    HashMap::new()
}

/// Cut text into plain pieces and markers. Text without markers comes back
/// as one `Segment::Text` (none when empty).
pub fn split_markers(text: &str) -> Vec<Segment<'_>> {
    if text.is_empty() {
        Vec::new()
    } else {
        vec![Segment::Text(text)]
    }
}

/// The marker text [`prepare`] writes for `m`, e.g. "\u{E000}E3\u{E001}".
pub fn marker_text(m: Marker) -> String {
    let (c, n) = match m {
        Marker::FieldData(n) => ('D', n as i64),
        Marker::Footnote(n) => ('F', n),
        Marker::Endnote(n) => ('E', n),
    };
    format!("{MARK_OPEN}{c}{n}{MARK_CLOSE}")
}
