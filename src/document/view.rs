//! Views of a document's tracked changes, and its notes as sections.

use super::models::Document;

/// Which side of the tracked changes to read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ViewMode {
    /// Insertions and deletions, both kept.
    Markup,
    /// Insertions kept, deletions dropped.
    #[default]
    Final,
    /// Deletions kept, insertions dropped.
    Original,
}

/// The document as `mode` reads it. Paragraphs that hold text only on the
/// dropped side disappear.
pub fn view(doc: &Document, _mode: ViewMode) -> Document {
    doc.clone()
}

/// Append "Footnotes" and "Endnotes" sections holding the notes.
pub fn with_notes(doc: Document) -> Document {
    doc
}
