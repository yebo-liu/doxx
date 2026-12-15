//! Complex fields (`fldChar` begin / separate / end), followed across runs and
//! paragraphs while the runs are walked.

use crate::document::models::Citation;
use crate::document::parsing::citations::{classify, FieldKind};
use crate::document::parsing::prep::{split_markers, Marker, Segment};

/// The fields open at the current run, outermost first.
#[derive(Debug, Default)]
pub struct FieldStack {
    open: Vec<Field>,
}

/// An open field.
#[derive(Debug, Default)]
struct Field {
    /// Instruction text so far, markers removed.
    instr: String,
    /// Index into the prepared field payloads.
    data: Option<usize>,
    /// Past `separate`: the field is showing its result.
    in_result: bool,
    kind: Kind,
}

/// What a field turned out to be, once classified.
#[derive(Debug, Default)]
enum Kind {
    #[default]
    Unclassified,
    Citation {
        index: usize,
        bibliography: bool,
        display: Option<String>,
    },
    Link(String),
    Other,
}

impl FieldStack {
    pub fn new() -> Self {
        Self::default()
    }

    /// `fldChar begin`.
    pub fn begin(&mut self) {
        self.open.push(Field::default());
    }

    /// Instruction text, which may hold a `Marker::FieldData` marker.
    pub fn instr(&mut self, text: &str) {
        let Some(field) = self.open.last_mut().filter(|f| !f.in_result) else {
            return;
        };
        for segment in split_markers(text) {
            match segment {
                Segment::Text(text) => field.instr.push_str(text),
                Segment::Marker(Marker::FieldData(n)) => {
                    field.data.get_or_insert(n);
                }
                Segment::Marker(_) => {}
            }
        }
    }

    /// `fldChar separate`: the instruction is complete and is classified. A
    /// citation or bibliography is pushed to `citations`.
    pub fn separate(&mut self, field_data: &[String], citations: &mut Vec<Citation>) {
        let Some(field) = self.open.last_mut().filter(|f| !f.in_result) else {
            return;
        };
        field.classify(field_data, citations);
        field.in_result = true;
    }

    /// `fldChar end`. A field that never separated is classified here (it
    /// has no result). A citation whose shown text is empty takes its
    /// display text.
    pub fn end(&mut self, field_data: &[String], citations: &mut Vec<Citation>) {
        let Some(mut field) = self.open.pop() else {
            return;
        };
        if !field.in_result {
            field.classify(field_data, citations);
        }
        // EndNote keeps the payload in a nested EN.CITE.DATA field inside the
        // citation's instruction; it belongs to the citation.
        if let (Some(data), Some(parent)) = (field.data, self.open.last_mut()) {
            if !parent.in_result && parent.data.is_none() {
                parent.data = Some(data);
            }
        }
        if let Kind::Citation {
            index,
            bibliography: false,
            display: Some(display),
        } = field.kind
        {
            if let Some(citation) = citations.get_mut(index) {
                // Only punctuation left (the rest deleted): the display text says more.
                if !citation.text.chars().any(char::is_alphanumeric) {
                    citation.text = display;
                }
            }
        }
    }

    /// Between begin and separate of some open field: text here is not shown.
    pub fn in_instruction(&self) -> bool {
        self.open.iter().any(|f| !f.in_result)
    }

    /// The innermost open citation or bibliography whose result this is.
    pub fn citation(&self) -> Option<usize> {
        self.open.iter().rev().find_map(|f| match f.kind {
            Kind::Citation { index, .. } if f.in_result => Some(index),
            _ => None,
        })
    }

    /// The innermost open HYPERLINK field's target.
    pub fn link(&self) -> Option<String> {
        self.open.iter().rev().find_map(|f| match &f.kind {
            Kind::Link(url) if f.in_result => Some(url.clone()),
            _ => None,
        })
    }

    /// Shown result text: appended to the open citation's text unless the
    /// run is deleted.
    pub fn result_text(&mut self, text: &str, deleted: bool, citations: &mut [Citation]) {
        if deleted || self.in_instruction() {
            return;
        }
        if let Some(citation) = self.citation().and_then(|i| citations.get_mut(i)) {
            if !citation.bibliography {
                citation.text.push_str(text);
            }
        }
    }
}

impl Field {
    fn classify(&mut self, field_data: &[String], citations: &mut Vec<Citation>) {
        let data = self
            .data
            .and_then(|i| field_data.get(i))
            .map(String::as_str);
        self.kind = match classify(&self.instr, data) {
            FieldKind::Citation {
                source,
                items,
                display,
            } => {
                citations.push(Citation {
                    source,
                    bibliography: false,
                    text: String::new(),
                    items,
                });
                Kind::Citation {
                    index: citations.len() - 1,
                    bibliography: false,
                    display,
                }
            }
            FieldKind::Bibliography(source) => {
                citations.push(Citation {
                    source,
                    bibliography: true,
                    text: String::new(),
                    items: Vec::new(),
                });
                Kind::Citation {
                    index: citations.len() - 1,
                    bibliography: true,
                    display: None,
                }
            }
            FieldKind::Hyperlink(url) => Kind::Link(url),
            FieldKind::Data | FieldKind::Other => Kind::Other,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::models::CitationSource;
    use crate::document::parsing::prep::marker_text;

    const PAYLOAD: &str = "<EndNote><Cite><Author>Smith</Author><Year>2019</Year><DisplayText>(Smith, 2019)</DisplayText><record><titles><title>T</title></titles></record></Cite></EndNote>";

    fn d(n: usize) -> String {
        marker_text(Marker::FieldData(n))
    }

    #[test]
    fn endnote_citation_around_its_data_field() {
        // Both begin fldChars carried the payload; the outer one's is used.
        let data = vec![PAYLOAD.to_string(), "ignored".to_string()];
        let mut citations = Vec::new();
        let mut f = FieldStack::new();
        f.begin();
        f.instr(&d(0));
        f.instr(" ADDIN EN.CITE ");
        f.begin();
        f.instr(&d(1));
        f.instr(" ADDIN EN.CITE.DATA ");
        assert!(f.in_instruction());
        f.end(&data, &mut citations);
        assert!(citations.is_empty());
        assert!(f.in_instruction());
        f.separate(&data, &mut citations);
        assert!(!f.in_instruction());
        assert_eq!(f.citation(), Some(0));
        f.result_text("(Smith, ", false, &mut citations);
        f.result_text("2019)", false, &mut citations);
        f.end(&data, &mut citations);
        assert_eq!(f.citation(), None);

        assert_eq!(citations.len(), 1);
        let c = &citations[0];
        assert_eq!(c.source, CitationSource::EndNote);
        assert!(!c.bibliography);
        assert_eq!(c.text, "(Smith, 2019)");
        assert_eq!(c.items.len(), 1);
        assert_eq!(c.items[0].title.as_deref(), Some("T"));
    }

    #[test]
    fn citation_takes_the_payload_of_its_data_field() {
        let data = vec![PAYLOAD.to_string()];
        let mut citations = Vec::new();
        let mut f = FieldStack::new();
        f.begin();
        f.instr(" ADDIN EN.CITE ");
        f.begin();
        f.instr(&format!("{} ADDIN EN.CITE.DATA ", d(0)));
        f.end(&data, &mut citations);
        f.separate(&data, &mut citations);
        f.end(&data, &mut citations);
        assert_eq!(citations[0].items[0].title.as_deref(), Some("T"));
        // The result was empty: the display text stands in.
        assert_eq!(citations[0].text, "(Smith, 2019)");
    }

    #[test]
    fn first_payload_marker_wins() {
        let data = vec![
            PAYLOAD.to_string(),
            "<EndNote><Cite><Author>Other</Author></Cite></EndNote>".to_string(),
        ];
        let mut citations = Vec::new();
        let mut f = FieldStack::new();
        f.begin();
        f.instr(&format!("{} ADDIN {}EN.CITE ", d(0), d(1)));
        f.separate(&data, &mut citations);
        f.end(&data, &mut citations);
        assert_eq!(citations[0].items[0].title.as_deref(), Some("T"));
    }

    #[test]
    fn deleted_result_text_gives_way_to_the_display_text() {
        let data = vec![PAYLOAD.to_string()];
        let mut citations = Vec::new();
        let mut f = FieldStack::new();
        f.begin();
        f.instr(&d(0));
        f.instr(" ADDIN EN.CITE ");
        f.separate(&data, &mut citations);
        f.result_text("(Smith, 2019)", true, &mut citations);
        f.result_text("  ", false, &mut citations);
        f.end(&data, &mut citations);
        assert_eq!(citations[0].text, "(Smith, 2019)");
    }

    #[test]
    fn shown_text_is_kept_over_the_display_text() {
        let json = r#"{"citationItems":[{"itemData":{"title":"X"}}],"properties":{"plainCitation":"(Old, 2000)"}}"#;
        let mut citations = Vec::new();
        let mut f = FieldStack::new();
        f.begin();
        f.instr(" ADDIN ZOTERO_ITEM CSL_CITATION ");
        f.instr(json);
        f.separate(&[], &mut citations);
        f.result_text("(New, 2001)", false, &mut citations);
        f.end(&[], &mut citations);
        assert_eq!(citations[0].source, CitationSource::Zotero);
        assert_eq!(citations[0].text, "(New, 2001)");
        assert_eq!(citations[0].items[0].title.as_deref(), Some("X"));
    }

    #[test]
    fn a_field_that_never_separates_is_classified_at_its_end() {
        let data = vec![PAYLOAD.to_string()];
        let mut citations = Vec::new();
        let mut f = FieldStack::new();
        f.begin();
        f.instr(&d(0));
        f.instr(" ADDIN EN.CITE ");
        f.end(&data, &mut citations);
        assert_eq!(citations.len(), 1);
        assert_eq!(citations[0].text, "(Smith, 2019)");
        assert!(!f.in_instruction());
    }

    #[test]
    fn bibliography_spans_paragraphs() {
        let mut citations = Vec::new();
        let mut f = FieldStack::new();
        f.begin();
        f.instr(" ADDIN EN.REFLIST ");
        f.separate(&[], &mut citations);
        for paragraph in ["Smith, J. (2019) T.", "Jones, B. (2001) A book."] {
            assert_eq!(f.citation(), Some(0));
            f.result_text(paragraph, false, &mut citations);
        }
        f.end(&[], &mut citations);
        assert_eq!(f.citation(), None);
        assert_eq!(citations.len(), 1);
        assert!(citations[0].bibliography);
        assert_eq!(citations[0].source, CitationSource::EndNote);
        assert_eq!(citations[0].text, "");
        assert!(citations[0].items.is_empty());
    }

    #[test]
    fn hyperlink_field() {
        let mut citations = Vec::new();
        let mut f = FieldStack::new();
        assert_eq!(f.link(), None);
        f.begin();
        f.instr(r#" HYPERLINK "https://example.com" "#);
        assert!(f.in_instruction());
        assert_eq!(f.link(), None);
        f.separate(&[], &mut citations);
        assert_eq!(f.link().as_deref(), Some("https://example.com"));
        assert_eq!(f.citation(), None);
        f.result_text("example", false, &mut citations);
        f.end(&[], &mut citations);
        assert_eq!(f.link(), None);
        assert!(citations.is_empty());
    }

    #[test]
    fn hyperlink_inside_a_citation_result() {
        let json = r#"{"citationItems":[],"properties":{"plainCitation":"(A)"}}"#;
        let mut citations = Vec::new();
        let mut f = FieldStack::new();
        f.begin();
        f.instr(&format!("ADDIN CSL_CITATION {json}"));
        f.separate(&[], &mut citations);
        f.result_text("(", false, &mut citations);
        f.begin();
        f.instr(r#"HYPERLINK \l "ref_a""#);
        // The nested instruction is not shown and not part of the citation.
        f.result_text("hidden", false, &mut citations);
        assert_eq!(f.citation(), Some(0));
        f.separate(&[], &mut citations);
        assert_eq!(f.link().as_deref(), Some("#ref_a"));
        assert_eq!(f.citation(), Some(0));
        f.result_text("A", false, &mut citations);
        f.end(&[], &mut citations);
        assert_eq!(f.link(), None);
        f.result_text(")", false, &mut citations);
        f.end(&[], &mut citations);
        assert_eq!(citations.len(), 1);
        assert_eq!(citations[0].source, CitationSource::Csl);
        assert_eq!(citations[0].text, "(A)");
    }

    #[test]
    fn other_fields_show_nothing_special() {
        let mut citations = Vec::new();
        let mut f = FieldStack::new();
        f.begin();
        f.instr(" PAGE ");
        f.separate(&[], &mut citations);
        assert_eq!((f.citation(), f.link()), (None, None));
        f.result_text("3", false, &mut citations);
        f.end(&[], &mut citations);
        assert!(citations.is_empty());
    }

    #[test]
    fn unbalanced_field_chars_are_ignored() {
        let mut citations = Vec::new();
        let mut f = FieldStack::new();
        f.end(&[], &mut citations);
        f.separate(&[], &mut citations);
        f.instr(" ADDIN EN.REFLIST ");
        f.result_text("x", false, &mut citations);
        assert!(citations.is_empty());
        assert!(!f.in_instruction());

        // A second separate, and instruction text after the first, change nothing.
        f.begin();
        f.instr(" ADDIN EN.REFLIST ");
        f.separate(&[], &mut citations);
        f.instr(" HYPERLINK \"x\" ");
        f.separate(&[], &mut citations);
        assert_eq!(citations.len(), 1);
        assert_eq!(f.link(), None);
        f.end(&[], &mut citations);
        f.end(&[], &mut citations);
        assert_eq!(citations.len(), 1);
    }
}
