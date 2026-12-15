//! Element-by-element layout: each document element becomes blocks and lines
//! with the same look the viewer has always had.

use ratatui::style::{Color, Modifier, Style};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use super::line::LineBuilder;
use super::wrap::{graphemes, plain_graphemes, run_style, wrap, Grapheme};
use super::*;
use crate::document::{
    DocumentElement, FormattedRun, ListItem, TableCell, TableData, TextAlignment,
};

pub(super) fn build(doc: &Document, width: u16, opts: &LayoutOptions) -> DocLayout {
    let mut b = Builder {
        width: width.max(1),
        color: opts.color,
        opts,
        out: DocLayout {
            width,
            sections: sections(doc),
            ..DocLayout::default()
        },
    };
    let mut next_section = 0;
    let mut fold: Option<Hidden> = None;
    for (index, element) in doc.elements.iter().enumerate() {
        if let Some(f) = fold.take_if(|f| index >= f.end) {
            b.hide(f);
        }
        b.out.element_first_line.push(b.out.lines.len());
        let block = b.out.blocks.len();
        b.element(index, element);
        if matches!(element, DocumentElement::Heading { .. }) {
            let section = &mut b.out.sections[next_section];
            next_section += 1;
            section.block = block;
            if fold.is_none() && opts.folds.contains(&index) {
                fold = Some(Hidden {
                    element: index,
                    end: section.end,
                    heading: block,
                    lines: b.out.lines.len(),
                    blocks: b.out.blocks.len(),
                    headings: b.out.headings.len(),
                    figures: b.out.figures.len(),
                });
            }
        }
    }
    if let Some(f) = fold {
        b.hide(f);
    }
    // The separator after the last element would make G land on nothing.
    let out = &mut b.out;
    while out.lines.len() > 1 && out.lines.last().is_some_and(|v| v.kind == LineKind::Blank) {
        out.lines.pop();
    }
    let last = out.lines.len().saturating_sub(1);
    for line in &mut out.element_first_line {
        *line = (*line).min(last);
    }
    b.out
}

/// Every heading's section, with `block` left at 0 for the builder to fill.
fn sections(doc: &Document) -> Vec<Section> {
    let mut out: Vec<Section> = Vec::new();
    // Sections still open, by index into `out`; their levels increase.
    let mut open: Vec<usize> = Vec::new();
    for (index, element) in doc.elements.iter().enumerate() {
        let DocumentElement::Heading { level, .. } = element else {
            continue;
        };
        while let Some(i) = open.pop_if(|&mut i| out[i].level >= *level) {
            out[i].end = index;
        }
        open.push(out.len());
        out.push(Section {
            element: index,
            level: *level,
            end: doc.elements.len(),
            block: 0,
        });
    }
    out
}

/// A closed heading whose section is being laid out, to be hidden once its
/// last element is done. The counts are the output lengths just after the
/// heading (and its separator) were laid out.
struct Hidden {
    element: usize,
    end: usize,
    heading: usize,
    lines: usize,
    blocks: usize,
    headings: usize,
    figures: usize,
}

struct Builder<'a> {
    width: u16,
    color: bool,
    opts: &'a LayoutOptions,
    out: DocLayout,
}

impl Builder<'_> {
    /// Drop the lines laid out for a closed section's body. Its blocks stay
    /// (same index and text) with an empty line range at the heading, and the
    /// heading's last line gets `  ⋯ N lines`.
    fn hide(&mut self, f: Hidden) {
        let removed = self.out.lines.len() - f.lines;
        self.out.lines.truncate(f.lines);
        self.out.headings.truncate(f.headings);
        self.out.figures.truncate(f.figures);
        let heading = self.out.blocks[f.heading].lines.clone();
        for block in &mut self.out.blocks[f.blocks..] {
            block.hidden = true;
            block.lines = heading.start..heading.start;
        }
        for line in &mut self.out.element_first_line[f.element + 1..f.end] {
            *line = heading.start;
        }
        if removed == 0 {
            return;
        }
        let unit = if removed == 1 { "line" } else { "lines" };
        let suffix = format!("  ⋯ {removed} {unit}");
        let style = self.style(Color::DarkGray);
        let width = self.width;
        if let Some(v) = self.out.lines.get_mut(heading.end.saturating_sub(1)) {
            append(v, &suffix, style, width);
        }
    }

    fn style(&self, color: Color) -> Style {
        if self.color {
            Style::default().fg(color)
        } else {
            Style::default()
        }
    }

    fn line(&self) -> LineBuilder {
        LineBuilder::new(self.width)
    }

    fn blank(&mut self) {
        let v = self.line().finish(LineKind::Blank, None);
        self.out.lines.push(v);
    }

    fn push(&mut self, lb: LineBuilder, kind: LineKind, block: Option<usize>) {
        let v = lb.finish(kind, block);
        self.out.lines.push(v);
    }

    fn begin_block(
        &mut self,
        element: usize,
        kind: BlockKind,
        text: String,
        para_start: bool,
    ) -> usize {
        let start = self.out.lines.len();
        let chars: Vec<char> = text.chars().collect();
        self.out.blocks.push(Block {
            element,
            kind,
            len: chars.len(),
            chars,
            text,
            lines: start..start,
            para_start,
            hidden: false,
        });
        self.out.blocks.len() - 1
    }

    fn end_block(&mut self, id: usize) {
        self.out.blocks[id].lines.end = self.out.lines.len();
    }

    fn element(&mut self, index: usize, element: &DocumentElement) {
        match element {
            DocumentElement::Heading {
                level,
                text,
                number,
            } => self.heading(index, *level, text, number.as_deref()),
            DocumentElement::Paragraph { runs } => self.paragraph(index, runs),
            DocumentElement::List { items, ordered } => self.list(index, items, *ordered),
            DocumentElement::Table { table } => self.table(index, table),
            DocumentElement::Image {
                description,
                image_path,
                ..
            } => self.figure(index, description, image_path.is_some()),
            DocumentElement::Equation { latex, .. } => self.equation(index, latex),
            DocumentElement::CodeBlock { text } => self.code(index, text),
            DocumentElement::TextBox { lines } => self.text_box(index, lines),
            DocumentElement::PageBreak => {
                let mut lb = self.line();
                let style = self.style(Color::DarkGray);
                lb.push(&"─".repeat(self.width as usize), style, None);
                self.push(lb, LineKind::Rule, None);
                self.blank();
            }
        }
    }

    /// Lines for wrapped graphemes, each starting with `first` (first line) or
    /// `rest` (continuation lines) as decoration.
    fn wrapped(&mut self, gs: &[Grapheme], block: usize, first: (&str, Style), rest: &str) {
        let indent = first.0.width().max(rest.width()) as u16;
        let avail = self.width.saturating_sub(indent).max(1) as usize;
        for (n, line) in wrap(gs, avail).into_iter().enumerate() {
            let mut lb = self.line();
            if n == 0 {
                lb.push(first.0, first.1, None);
            } else {
                lb.push(rest, Style::default(), None);
            }
            for i in line {
                let g = &gs[i];
                lb.push_grapheme(g.s, g.style, Some(g.ch));
            }
            self.push(lb, LineKind::Text, Some(block));
        }
    }

    fn heading(&mut self, index: usize, level: u8, text: &str, number: Option<&str>) {
        let (color, marker) = match level {
            1 => (Color::Yellow, "■ "),
            2 => (Color::Green, "  ▶ "),
            _ => (Color::Cyan, "    ◦ "),
        };
        let style = self.style(color).add_modifier(Modifier::BOLD);
        let title = match number {
            Some(n) => format!("{n} {text}"),
            None => text.to_string(),
        };
        let line = self.out.lines.len();
        let block = self.begin_block(index, BlockKind::Heading(level), title.clone(), true);
        let gs = plain_graphemes(&title, style);
        let rest = " ".repeat(marker.width());
        self.wrapped(&gs, block, (marker, style), &rest);
        self.end_block(block);
        self.out.headings.push(HeadingRef {
            line,
            level,
            title,
            element: index,
            block,
        });
        self.blank();
    }

    fn paragraph(&mut self, index: usize, runs: &[FormattedRun]) {
        let text: String = runs.iter().map(|r| r.text.as_str()).collect();
        let block = self.begin_block(index, BlockKind::Paragraph, text, true);
        let gs = graphemes(runs, self.color);
        self.wrapped(&gs, block, ("", Style::default()), "");
        self.end_block(block);
        self.blank();
    }

    fn list(&mut self, index: usize, items: &[ListItem], ordered: bool) {
        let bullet_style = self.style(Color::Cyan);
        for (n, item) in items.iter().enumerate() {
            let nest = "  ".repeat(item.level as usize);
            let bullet = if ordered {
                format!("{nest}{}. ", n + 1)
            } else {
                format!("{nest}• ")
            };
            let text: String = item.runs.iter().map(|r| r.text.as_str()).collect();
            let block = self.begin_block(index, BlockKind::ListItem, text, true);
            let gs = graphemes(&item.runs, self.color);
            let rest = " ".repeat(bullet.width());
            self.wrapped(&gs, block, (&bullet, bullet_style), &rest);
            self.end_block(block);
        }
        self.blank();
    }

    fn table(&mut self, index: usize, table: &TableData) {
        let cols = table
            .metadata
            .column_count
            .max(table.headers.len())
            .max(table.rows.iter().map(Vec::len).max().unwrap_or(0));
        let widths = column_widths(table, cols, self.width as usize);

        let mut first_block = true;
        if let Some(title) = &table.metadata.title {
            let style = self.style(Color::Cyan).add_modifier(Modifier::BOLD);
            let block = self.begin_block(index, BlockKind::Caption, title.clone(), true);
            let gs = plain_graphemes(title, style);
            self.wrapped(&gs, block, ("", style), "");
            self.end_block(block);
            first_block = false;
        }
        if table.metadata.has_headers && !table.headers.is_empty() {
            self.table_row(index, &table.headers, &widths, true, first_block);
            first_block = false;
            let mut lb = self.line();
            let sep_width = (widths.iter().sum::<usize>() + widths.len().saturating_sub(1))
                .min(self.width as usize);
            lb.push(&"─".repeat(sep_width), Style::default(), None);
            self.push(lb, LineKind::Rule, None);
        }
        for row in &table.rows {
            self.table_row(index, row, &widths, false, first_block);
            first_block = false;
        }
        self.blank();
    }

    fn table_row(
        &mut self,
        index: usize,
        cells: &[TableCell],
        widths: &[usize],
        header: bool,
        para_start: bool,
    ) {
        let text = cells
            .iter()
            .map(|c| c.content.as_str())
            .collect::<Vec<_>>()
            .join("\t");
        let block = self.begin_block(index, BlockKind::TableRow, text, para_start);
        let mut lb = self.line();
        let mut x = 0usize;
        let mut offset = 0usize; // char offset of this cell in the row text
        for (i, cell) in cells.iter().enumerate() {
            let w = widths.get(i).copied().unwrap_or(10);
            let mut style = run_style(&cell.formatting, self.color);
            if header {
                style = style.add_modifier(Modifier::BOLD);
                if self.color {
                    style = style.fg(Color::Yellow);
                }
            }
            let (shown, truncated) = truncate_to_width(&cell.content, w);
            let shown_w = shown.width() + usize::from(truncated);
            let pad = w.saturating_sub(shown_w);
            let left = match cell.alignment {
                TextAlignment::Right => pad,
                TextAlignment::Center => pad / 2,
                TextAlignment::Left | TextAlignment::Justify => 0,
            };
            lb.pad_to((x + left) as u16, Style::default());
            lb.push(shown, style, Some(offset));
            if truncated {
                lb.push("…", style, None);
            }
            x += w + 1;
            lb.pad_to((x - 1) as u16, Style::default());
            if i + 1 < cells.len() && x <= self.width as usize {
                lb.push("│", Style::default(), None);
            }
            offset += cell.content.chars().count() + 1;
        }
        self.push(lb, LineKind::Text, Some(block));
        self.end_block(block);
    }

    fn figure(&mut self, index: usize, description: &str, extracted: bool) {
        let caption_style = self.style(Color::Magenta);
        let block = self.begin_block(index, BlockKind::Figure, description.to_string(), true);
        match self.opts.figure_rows.get(&index) {
            Some(&rows) if extracted && rows > 0 => {
                let figure = self.out.figures.len();
                self.out.figures.push(FigureRef {
                    first_line: self.out.lines.len(),
                    rows,
                    element: index,
                });
                for row in 0..rows {
                    let lb = self.line();
                    self.push(lb, LineKind::Figure { figure, row }, Some(block));
                }
                let mut lb = self.line();
                lb.push("🖼️  ", caption_style, None);
                lb.push(description, caption_style, Some(0));
                self.push(lb, LineKind::Text, Some(block));
            }
            _ => {
                let status = if extracted {
                    " [Image available - use --images flag]"
                } else {
                    " [Image not extracted]"
                };
                let mut lb = self.line();
                lb.push("🖼️  ", Style::default(), None);
                lb.push(description, Style::default(), Some(0));
                lb.push(status, Style::default(), None);
                self.push(lb, LineKind::Text, Some(block));
            }
        }
        self.end_block(block);
        self.blank();
    }

    fn equation(&mut self, index: usize, latex: &str) {
        let icon = self.style(Color::Cyan);
        let style = self.style(Color::White).add_modifier(Modifier::BOLD);
        let block = self.begin_block(index, BlockKind::Equation, latex.to_string(), true);
        let gs = plain_graphemes(latex, style);
        let marker = "📐 ";
        let rest = " ".repeat(marker.width());
        self.wrapped(&gs, block, (marker, icon), &rest);
        self.end_block(block);
        self.blank();
    }

    fn code(&mut self, index: usize, text: &str) {
        let style = self.style(Color::Green);
        let block = self.begin_block(index, BlockKind::Code, text.to_string(), true);
        let mut offset = 0;
        for line in text.split('\n') {
            let mut lb = self.line();
            lb.push(line, style, Some(offset));
            self.push(lb, LineKind::Text, Some(block));
            offset += line.chars().count() + 1;
        }
        self.end_block(block);
        self.blank();
    }

    fn text_box(&mut self, index: usize, lines: &[String]) {
        let border = self.style(Color::Cyan);
        let block = self.begin_block(index, BlockKind::TextBox, lines.join("\n"), true);
        let inner = (self.width as usize).saturating_sub(4);
        let bar = "─".repeat((self.width as usize).saturating_sub(2));

        let mut lb = self.line();
        lb.push(&format!("┌{bar}┐"), border, None);
        self.push(lb, LineKind::Text, Some(block));

        let mut offset = 0;
        for line in lines {
            let (shown, _) = truncate_to_width(line, inner);
            let mut lb = self.line();
            lb.push("│ ", border, None);
            lb.push(shown, border, Some(offset));
            lb.pad_to((inner + 2) as u16, border);
            lb.push(" │", border, None);
            self.push(lb, LineKind::Text, Some(block));
            offset += line.chars().count() + 1;
        }

        let mut lb = self.line();
        lb.push(&format!("└{bar}┘"), border, None);
        self.push(lb, LineKind::Text, Some(block));
        self.end_block(block);
        self.blank();
    }
}

/// Append decoration (cells without source) to a finished line, with the
/// [`LineBuilder`] rules: graphemes past `limit` columns are dropped and
/// trailing spaces get no cells.
fn append(v: &mut VLine, text: &str, style: Style, limit: u16) {
    let mut col: u16 = v
        .spans
        .iter()
        .flat_map(|s| s.content.graphemes(true))
        .map(|g| g.width().min(u8::MAX as usize) as u16)
        .sum();
    for g in text.graphemes(true) {
        let width = g.width().min(u8::MAX as usize) as u16;
        if col + width > limit {
            continue;
        }
        v.cells.push(Cell {
            col,
            width: width as u8,
            ch: None,
            c: g.chars().next().unwrap_or(' '),
        });
        col += width;
        match v.spans.last_mut() {
            Some(last) if last.style == style => last.content.to_mut().push_str(g),
            _ => v.spans.push(Span::styled(g.to_string(), style)),
        }
    }
    while matches!(v.cells.last(), Some(c) if c.ch.is_none() && c.c == ' ') {
        v.cells.pop();
    }
}

/// Column widths from the table metadata, scaled down to fit the line with a
/// one-column separator between columns.
fn column_widths(table: &TableData, cols: usize, available: usize) -> Vec<usize> {
    let mut widths: Vec<usize> = (0..cols)
        .map(|c| {
            table
                .metadata
                .column_widths
                .get(c)
                .copied()
                .unwrap_or(10)
                .max(1)
        })
        .collect();
    let room = available.saturating_sub(cols.saturating_sub(1));
    let total: usize = widths.iter().sum();
    if total > room {
        for w in &mut widths {
            *w = (*w * room / total.max(1)).max(1);
        }
    }
    widths
}

/// The longest prefix of `s` that fits in `width` columns. When `s` is wider,
/// the prefix leaves one column for an ellipsis and the flag is true.
fn truncate_to_width(s: &str, width: usize) -> (&str, bool) {
    if s.width() <= width {
        return (s, false);
    }
    let limit = width.saturating_sub(1);
    let mut used = 0;
    let mut end = 0;
    for (i, g) in s.grapheme_indices(true) {
        let w = g.width();
        if used + w > limit {
            break;
        }
        used += w;
        end = i + g.len();
    }
    (&s[..end], width > 0)
}

#[cfg(test)]
mod tests {
    use super::truncate_to_width;

    #[test]
    fn truncation_respects_display_width() {
        assert_eq!(truncate_to_width("abc", 5), ("abc", false));
        assert_eq!(truncate_to_width("abcdef", 4), ("abc", true));
        assert_eq!(truncate_to_width("古地磁学", 5), ("古地", true));
        assert_eq!(truncate_to_width("abc", 0), ("", false));
    }
}
