//! Complex fields (`fldChar` begin / separate / end), followed across runs and
//! paragraphs while the runs are walked.

use crate::document::models::Citation;

/// The fields open at the current run, outermost first.
#[derive(Debug, Default)]
pub struct FieldStack {}

impl FieldStack {
    pub fn new() -> Self {
        Self::default()
    }

    /// `fldChar begin`.
    pub fn begin(&mut self) {}

    /// Instruction text, which may hold a `Marker::FieldData` marker.
    pub fn instr(&mut self, _text: &str) {}

    /// `fldChar separate`: the instruction is complete and is classified. A
    /// citation or bibliography is pushed to `citations`.
    pub fn separate(&mut self, _field_data: &[String], _citations: &mut Vec<Citation>) {}

    /// `fldChar end`. A field that never separated is classified here (it
    /// has no result). A citation whose shown text is empty takes its
    /// display text.
    pub fn end(&mut self, _field_data: &[String], _citations: &mut Vec<Citation>) {}

    /// Between begin and separate of some open field: text here is not shown.
    pub fn in_instruction(&self) -> bool {
        false
    }

    /// The innermost open citation or bibliography whose result this is.
    pub fn citation(&self) -> Option<usize> {
        None
    }

    /// The innermost open HYPERLINK field's target.
    pub fn link(&self) -> Option<String> {
        None
    }

    /// Shown result text: appended to the open citation's text unless the
    /// run is deleted.
    pub fn result_text(&mut self, _text: &str, _deleted: bool, _citations: &mut [Citation]) {}
}
