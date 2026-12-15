# Word Content Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Read tracked changes, comments, footnotes/endnotes, hyperlinks and reference-manager citations from .docx into doxx's model, and show the final text with notes.

**Architecture:** A preparation pass rewrites what docx-rs would drop into marker text inside `document.xml`; a single run walker turns docx-rs paragraphs into runs carrying `RunMeta`; a field stack classifies field instructions into citations and links; views derive Final/Original/Markup documents. Spec: `docs/superpowers/specs/2026-12-15-word-content-design.md`.

**Tech Stack:** Rust 2021, docx-rs 0.4.20 (reader and, in tests, writer), quick-xml 0.36, zip 2, base64 0.22, serde_json.

---

## Contracts (committed before the tasks start)

- `src/document/models.rs`: `RunMeta`, `Revision`, `RevisionKind`, `Comment`,
  `Note`, `NoteKind`, `Citation`, `CitationSource`, `CitedItem`;
  `FormattedRun::meta`, `is_deleted`, `final_text`; `Document::{comments,
  notes, citations}`. Run consolidation merges only runs with equal meta.
- `src/document/parsing/prep.rs`: `MARK_OPEN`, `MARK_CLOSE`, `Marker`,
  `Segment`, `Prepared`, `prepare`, `rewrite_document_xml`, `read_notes`,
  `split_markers`, `marker_text` (stubs that find nothing).
- `src/document/parsing/citations.rs`: `FieldKind`, `classify`,
  `parse_endnote`, `parse_csl` (stubs).
- `src/document/parsing/fields.rs`: `FieldStack` API (stub).
- `src/document/view.rs`: `ViewMode`, `view`, `with_notes` (stubs).
- `src/document/parsing/runs.rs`: empty, owned by Task 2.

## Task 1: Parsing primitives (prep, citations, fields)

**Files:** `src/document/parsing/prep.rs`, `citations.rs`, `fields.rs` only.

- [ ] `rewrite_document_xml`: byte-level scan (no re-serialisation), each
  row of the spec's table; payload whitespace stripped before base64
  decoding, decoded lossily as UTF-8; a self-closing begin `fldChar` is left
  alone. Tests per row, plus nesting and untouched surroundings.
- [ ] `prepare`: read `word/document.xml`; rebuild the zip in memory only
  when the rewrite changed something (rewritten entry stored, all others
  `raw_copy_file`); read `word/footnotes.xml` and `word/endnotes.xml` with
  `read_notes`. Test: build a zip in memory, prepare it, read it back with
  `docx_rs::read_docx`, and find the markers in run text / instr text.
- [ ] `read_notes`: quick-xml; skip `w:type` separator,
  continuationSeparator, continuationNotice; `w:t` text per `w:p` (tabs as a
  space), the leading `footnoteRef`/`endnoteRef` mark dropped, trimmed,
  paragraphs joined with "\n".
- [ ] `split_markers`, `marker_text` round trip; malformed markers stay text.
- [ ] `parse_endnote`: quick-xml over `<EndNote><Cite>…<record>…`; text under
  `<style>` wrappers; fields per spec; `DisplayText` of the first Cite.
- [ ] `parse_csl`: serde_json; `citationItems[].itemData` and `uris[0]`;
  authors "Family, Given" or literal; year from `issued.date-parts[0][0]`
  or `issued.raw`/`literal`; `properties.plainCitation`.
- [ ] `classify`: instruction kinds per spec (case-insensitive keywords,
  surrounding whitespace ignored). EN.CITE takes XML from `data` first, else
  from the instruction after `EN.CITE`.
- [ ] `FieldStack`: stack of open fields with instruction text, payload
  index, phase, kind. `instr` text markers set the payload. When a nested
  field ends while its parent is in the instruction phase and the child had
  a payload (`Data` or not), the parent takes it if it has none. `separate`
  classifies and pushes citations; `end` pops (classifying first when no
  separate came), and fills an empty citation text from `display`. Unbalanced
  `end`/`separate` are ignored. Tests: EN.CITE around EN.CITE.DATA, a
  bibliography over several "paragraphs", HYPERLINK, nested HYPERLINK inside
  a citation result, deleted result text.

## Task 2: Runs, loader, views, exports

**Files:** `src/document/parsing/runs.rs`, `loader.rs`, `parsing/table.rs`,
`parsing/formatting.rs`, `document/view.rs`, `export.rs`, `ansi.rs`,
`main.rs`, `ui/mod.rs` (only where the document is handed in), tests.

- [ ] Walker in `runs.rs`: `ParagraphChild::{Run, Insert, Delete, Hyperlink,
  CommentStart, CommentEnd, StructuredDataTag}`, `InsertChild`,
  `DeleteChild`, `RunChild::{Text, DeleteText, Tab, Break, Sym?, FieldChar,
  InstrTextString, CommentStart, CommentEnd, Drawing(textbox)}`; markers via
  `split_markers`; note references become superscript-digit runs with
  `meta.note`; field result runs get `meta.citation` / `meta.link`;
  instruction-phase text dropped. State (field stack, open comments,
  citations, notes) lives across paragraphs.
- [ ] Loader: `prepare` first and read docx-rs from `Prepared::package` when
  present; hyperlinks map rid → URL from `docx.hyperlinks`; comments from
  `docx.comments` (+ `comments_extended` for `done` if derivable), Word id →
  index, parent from `parent_comment_id`; total text, word count, headings,
  code blocks use final text; tables through the walker's final text.
- [ ] `view` and `with_notes` per spec; remove export.rs's regex citation code.
- [ ] Exports: markdown links, `[^n]`/`[^en]` and definitions; text and ANSI
  through `with_notes(view(.., Final))`; JSON raw. Viewer gets
  `with_notes(view(.., Final))`.
- [ ] Tests with documents built by docx-rs's writer; end-to-end citation /
  note tests that need Task 1 are written and marked
  `#[ignore = "needs parsing primitives"]`.

## Task 3: Integration (lead)

- [ ] Cherry-pick both, remove the ignores, run fmt, clippy, tests.
- [ ] Real manuscripts: tracked-changes manuscript reads with insertions;
  EndNote and Zotero citations resolve (`--export json`); notes appear.
- [ ] README, CHANGELOG, FORK.md; `./scripts/check.sh`; merge into `yebo`;
  install.
