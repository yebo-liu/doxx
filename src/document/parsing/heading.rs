//! Heading detection and classification
//!
//! This module handles detection of headings from Word paragraphs,
//! including style-based detection, text-based heuristics, and
//! numbering extraction.

use std::collections::HashMap;

use super::super::cleanup::is_likely_sentence;
use super::super::models::*;
use super::formatting::{extract_numbering_info, reconstruct_heading_number};
use super::list::is_likely_list_item;
use super::numbering::{extract_heading_number_from_text, HeadingInfo};

/// Heading levels of a document's paragraph styles. A style is a heading
/// when its id or name says so (`Heading2`, `heading 2`; Word writes the
/// English name even in other languages, where ids may be `2` or a GUID),
/// when it sets an outline level, or when the style it is based on is one.
#[derive(Debug, Default, Clone)]
pub(crate) struct HeadingStyles {
    levels: HashMap<String, Option<u8>>,
}

impl HeadingStyles {
    pub(crate) fn new(styles: &docx_rs::Styles) -> Self {
        let by_id: HashMap<&str, &docx_rs::Style> = styles
            .styles
            .iter()
            .filter(|s| s.style_type == docx_rs::StyleType::Paragraph)
            .map(|s| (s.style_id.as_str(), s))
            .collect();
        let levels = by_id
            .keys()
            .map(|id| (id.to_string(), style_level(&by_id, id, 0)))
            .collect();
        Self { levels }
    }

    /// The heading level of `para`: its own outline level, else its style's.
    pub(crate) fn level(&self, para: &docx_rs::Paragraph) -> Option<u8> {
        if let Some(outline) = &para.property.outline_lvl {
            return outline_level(outline.v);
        }
        let id = &para.property.style.as_ref()?.val;
        match self.levels.get(id) {
            Some(level) => *level,
            None => level_from_id(id),
        }
    }
}

/// Outline levels 0-8 are headings 1-9 (capped at 6); 9 is body text.
fn outline_level(v: usize) -> Option<u8> {
    (v < 9).then(|| (v + 1).min(6) as u8)
}

/// `Heading1`, `heading2`, `Heading` (level 1).
fn level_from_id(id: &str) -> Option<u8> {
    if !(id.starts_with("Heading") || id.starts_with("heading")) {
        return None;
    }
    match id.chars().last().and_then(|c| c.to_digit(10)) {
        Some(level) => Some(level.clamp(1, 6) as u8),
        None => Some(1),
    }
}

fn style_level(by_id: &HashMap<&str, &docx_rs::Style>, id: &str, depth: usize) -> Option<u8> {
    if let Some(level) = level_from_id(id) {
        return Some(level);
    }
    let style = by_id.get(id)?;
    if let Some(n) = style.name.get_heading_number() {
        return Some(n.clamp(1, 6) as u8);
    }
    if let Some(outline) = &style.paragraph_property.outline_lvl {
        return outline_level(outline.v);
    }
    if depth >= 10 {
        return None;
    }
    // `BasedOn` keeps its value private; it serializes as the style id.
    let parent = serde_json::to_value(style.based_on.as_ref()?).ok()?;
    style_level(by_id, parent.as_str()?, depth + 1)
}

/// Detect heading with automatic or manual numbering. `text` is the
/// paragraph's final text (insertions, links and content controls included,
/// deletions left out), as the run walker reads it.
pub(crate) fn detect_heading_with_numbering(
    para: &docx_rs::Paragraph,
    text: &str,
    styles: &HeadingStyles,
) -> Option<HeadingInfo> {
    // First check if this is a heading style
    let heading_level = styles.level(para)?;

    let text = text.trim().to_string();

    // Priority order for numbering detection:
    // 1. Manual numbering in text content (highest priority - user explicitly typed)
    // 2. Word's automatic numbering (w:numPr) - explicit numbering properties
    // 3. Style-based automatic generation (lowest priority - our inference)

    // First, check for manual numbering in text content
    if let Some((number, remaining_text)) = extract_heading_number_from_text(&text) {
        return Some(HeadingInfo {
            level: heading_level,
            number: Some(number),
            clean_text: Some(remaining_text),
        });
    }

    // Second, check for Word's automatic numbering
    if let Some(num_pr) = &para.property.numbering_property {
        // This is automatic Word numbering - try to reconstruct
        if let Some((num_id, level)) = extract_numbering_info(num_pr) {
            let number = reconstruct_heading_number(num_id, level, heading_level);
            return Some(HeadingInfo {
                level: heading_level,
                number: Some(number),
                clean_text: Some(text), // Keep original text since number is automatic
            });
        }
    }

    // If no numbering found, return heading info without number
    Some(HeadingInfo {
        level: heading_level,
        number: None,
        clean_text: None,
    })
}

/// Detect headings based on text content and formatting heuristics
pub(crate) fn detect_heading_from_text(text: &str, formatting: &TextFormatting) -> Option<u8> {
    let text = text.trim();

    // Be much more conservative and selective
    if text.len() < 100 && !text.contains('\n') {
        // Exclude common non-heading patterns first
        if is_likely_list_item(text) || is_likely_sentence(text) {
            return None;
        }

        // Exclude if it contains typical sentence patterns
        if text.contains(" the ")
            || text.contains(" and ")
            || text.contains(" with ")
            || text.contains(" for ")
        {
            return None;
        }

        // Strong indicators of headings
        if formatting.bold && text.len() < 60 && text.len() > 5 {
            // Bold text that's reasonably short is likely a heading
            if !text.ends_with('.')
                && !text.ends_with(',')
                && !text.ends_with(';')
                && !text.ends_with(':')
            {
                return Some(determine_heading_level_from_text(text));
            }
        }

        // Check if it's all caps (but not just a short word)
        if text.len() > 15
            && text.len() < 50
            && text.chars().all(|c| {
                c.is_uppercase() || c.is_whitespace() || c.is_numeric() || c.is_ascii_punctuation()
            })
        {
            return Some(1);
        }

        // Very specific patterns that indicate headings
        if text.starts_with("Chapter ") || text.starts_with("Section ") || text.starts_with("Part ")
        {
            return Some(determine_heading_level_from_text(text));
        }

        // Look for standalone phrases that could be headings (very conservative)
        if text.len() < 40
            && text.len() > 10
            && !text.ends_with('.')
            && !text.contains(',')
            && !text.contains('(')
            && !text.contains(':')
        {
            // Check if it has heading-like characteristics
            let words = text.split_whitespace().count();
            if (2..=5).contains(&words) {
                // Must contain at least one meaningful word (longer than 3 chars)
                let has_meaningful_word = text
                    .split_whitespace()
                    .any(|word| word.len() > 3 && word.chars().all(|c| c.is_alphabetic()));

                if has_meaningful_word && text.chars().next().is_some_and(|c| c.is_uppercase()) {
                    return Some(determine_heading_level_from_text(text));
                }
            }
        }
    }

    None
}

/// Determine heading level from text length heuristic
pub(crate) fn determine_heading_level_from_text(text: &str) -> u8 {
    // Simple heuristic: shorter text = higher level (lower number)
    if text.len() < 20 {
        1
    } else if text.len() < 40 {
        2
    } else {
        3
    }
}

#[cfg(test)]
mod tests {
    use docx_rs::{Paragraph, Style, StyleType, Styles};

    fn styles() -> HeadingStyles {
        let styles = Styles::new()
            .add_style(Style::new("Heading2", StyleType::Paragraph).name("heading 2"))
            .add_style(
                Style::new("71e7dc79-1ff7", StyleType::Paragraph)
                    .name("71e7dc79-1ff7")
                    .based_on("Heading2"),
            )
            .add_style(Style::new("3", StyleType::Paragraph).name("heading 3"))
            .add_style(Style::new("Chapter", StyleType::Paragraph).outline_lvl(0))
            .add_style(Style::new("Quote", StyleType::Paragraph).based_on("Normal"))
            .add_style(Style::new("Normal", StyleType::Paragraph).name("Normal"));
        HeadingStyles::new(&styles)
    }

    fn styled(id: &str) -> Paragraph {
        Paragraph::new().style(id)
    }

    #[test]
    fn heading_styles_follow_names_outline_levels_and_based_on() {
        let s = styles();
        assert_eq!(s.level(&styled("Heading2")), Some(2));
        assert_eq!(s.level(&styled("71e7dc79-1ff7")), Some(2));
        assert_eq!(s.level(&styled("3")), Some(3));
        assert_eq!(s.level(&styled("Chapter")), Some(1));
        assert_eq!(s.level(&styled("Quote")), None);
        assert_eq!(s.level(&styled("Normal")), None);
        // A style missing from styles.xml still reads from its id.
        assert_eq!(s.level(&styled("Heading4")), Some(4));
        assert_eq!(s.level(&Paragraph::new()), None);
        // The paragraph's own outline level wins; 9 is body text.
        assert_eq!(s.level(&styled("Normal").outline_lvl(1)), Some(2));
        assert_eq!(s.level(&styled("Heading2").outline_lvl(9)), None);
    }

    use super::*;

    #[test]
    fn test_heading_number_extraction() {
        // Test most common formats (decimal hierarchical)
        assert_eq!(
            extract_heading_number_from_text("1. Introduction"),
            Some(("1".to_string(), "Introduction".to_string()))
        );

        assert_eq!(
            extract_heading_number_from_text("1.1 Project Overview"),
            Some(("1.1".to_string(), "Project Overview".to_string()))
        );

        assert_eq!(
            extract_heading_number_from_text("2.1.1 Something Important"),
            Some(("2.1.1".to_string(), "Something Important".to_string()))
        );

        // Test alternative numbering schemes
        assert_eq!(
            extract_heading_number_from_text("A. First Section"),
            Some(("A".to_string(), "First Section".to_string()))
        );

        assert_eq!(
            extract_heading_number_from_text("I. Roman Numeral"),
            Some(("I".to_string(), "Roman Numeral".to_string()))
        );

        // Test section numbering
        assert_eq!(
            extract_heading_number_from_text("Section 1.2 Overview"),
            Some(("Section 1.2".to_string(), "Overview".to_string()))
        );

        // Test no numbering (should fall back to automatic generation)
        assert_eq!(extract_heading_number_from_text("Introduction"), None);

        // Test titles with numbers that should NOT be treated as numbered headings
        assert_eq!(extract_heading_number_from_text("Heading 1"), None);
        // Note: "Chapter 5 Summary" will match the section pattern, which is intentional
        // The section pattern is designed to match "Chapter 5 Something" formats
        assert_eq!(
            extract_heading_number_from_text("Chapter 5 Summary"),
            Some(("Chapter 5".to_string(), "Summary".to_string()))
        );
        assert_eq!(extract_heading_number_from_text("Version 2"), None);
    }
}
