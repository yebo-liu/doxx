# Word content: tracked changes, comments, notes, links and citations

Part 3 of 5 of the reading roadmap (see `2026-12-15-reading-core-design.md`).
Parts 4 (review view) and 5 (citations) build on what this part parses; this
part makes the text right and keeps everything Word stores about it.

## Problem

doxx reads only the runs that sit directly in a paragraph. Text inside
`w:ins` (tracked insertions), `w:hyperlink` and content controls is dropped,
so a manuscript with tracked changes reads with every insertion missing: the
32 MB test manuscript has 1,483 insertions. Comments, footnotes, endnotes and
reference-manager fields are not read at all, and docx-rs ignores the parts
of the file that carry them (`w:fldData`, `w:endnoteReference`,
`w:delInstrText`, `w:moveFrom`/`w:moveTo`, endnotes.xml).

## What the reader gets

- **Final text by default.** Insertions are part of the text, deletions are
  not. A paragraph left empty by deletions disappears.
- **Notes.** A footnote or endnote reference shows as a superscript number
  (`¹`, `²³`). The notes follow the document under a "Footnotes" or "Endnotes"
  heading (so they are in the outline and can be folded), each paragraph
  starting with its number.
- **Everything else is kept in the model** for parts 4 and 5: who inserted or
  deleted what and when, which comments cover which text, link targets, and
  each citation's works.

## Model (`src/document/models.rs`)

- `FormattedRun.meta: RunMeta` with `change: Option<Revision>` (kind, author,
  date), `comments: Vec<usize>`, `link: Option<String>` (URL or `#bookmark`),
  `citation: Option<usize>`, `note: Option<usize>`. Deleted runs stay in the
  element's runs, marked `RevisionKind::Delete`.
- `Document.comments: Vec<Comment>` (id, author, date, text, parent index,
  done), `Document.notes: Vec<Note>` (kind, Word id, number, text) and
  `Document.citations: Vec<Citation>` (source, bibliography flag, shown text,
  `items: Vec<CitedItem>`).
- `CitedItem`: authors ("Family, Given"), title, year, container, volume,
  issue, pages, DOI, URL, kind, Zotero item URI, EndNote record number and
  library id.
- Headings, table cells, code blocks and text boxes hold final text only.
- JSON export serialises all of it; the other exports use the final view.

## Reading the package

`parsing::prep::prepare(package)` makes one pass over `word/document.xml`
before docx-rs sees it and rewrites only what docx-rs would drop:

| Found | Becomes |
| --- | --- |
| `<w:fldChar w:fldCharType="begin">` holding `<w:fldData>B64</w:fldData>` | the same `fldChar`, empty, followed by `<w:instrText>⟨D n⟩</w:instrText>`; payload n is kept decoded |
| `<w:footnoteReference w:id="N"/>` | `<w:t>⟨F N⟩</w:t>` |
| `<w:endnoteReference w:id="N"/>` | `<w:t>⟨E N⟩</w:t>` |
| `w:delInstrText` | `w:instrText` (the run is still inside `w:del`) |
| `w:moveFrom` / `w:moveTo` | `w:del` / `w:ins` |

`⟨` and `⟩` are U+E000 and U+E001, private-use characters that never occur in
Word text. Because the markers travel inside the XML, they land exactly
where the original element was, whatever docx-rs or the loader keeps or
drops around them. When nothing needs rewriting the original bytes are used;
otherwise the package is rebuilt in memory, copying every other entry raw.

`prepare` also reads `footnotes.xml` and `endnotes.xml` (note id → final
text: `w:t` of each paragraph, joined with newlines; separators skipped).

## Fields (`parsing::fields`, `parsing::citations`)

A field stack follows `fldChar` begin/separate/end across runs **and
paragraphs** (a bibliography spans many), including runs inside `w:ins` and
`w:del`. Instruction text accumulates until `separate`; then the instruction
is classified:

| Instruction | Kind |
| --- | --- |
| `ADDIN EN.CITE` + XML inline or in the field's payload | EndNote citation |
| `ADDIN EN.CITE.DATA` | data only: its payload goes to the enclosing field |
| `ADDIN ZOTERO_ITEM CSL_CITATION {json}` | Zotero citation |
| `ADDIN CSL_CITATION {json}` | CSL citation (Mendeley and others) |
| `ADDIN EN.REFLIST`, `ADDIN ZOTERO_BIBL`, `… CSL_BIBLIOGRAPHY` | bibliography |
| `HYPERLINK "url"` / `HYPERLINK \l "bookmark"` | link |
| anything else | shown as Word shows it, no meta |

EndNote records give authors, title, secondary title, year, volume, number,
pages, electronic-resource-num (DOI), URL, ref-type, rec-number and db-id;
text inside `<style>` wrappers is read. CSL items give author (family, given,
literal), title, issued, container-title, volume, issue, page, DOI, URL, type
and the first `uris` entry. A citation's text is its shown result text, or
the field's display text (`DisplayText`, `plainCitation`) when the result is
deleted or empty. Result runs carry `meta.citation` or `meta.link`; text
between begin and separate is never shown.

## Runs (`parsing::runs`)

One walker replaces `extract_formatted_runs` and serves paragraphs, list
items and headings. It visits `Run`, `Insert` (its runs, deletes and comment
marks), `Delete`, `Hyperlink` (resolved through the document relationships),
`CommentStart`/`CommentEnd` (an open-comment set that persists across
paragraphs) and content controls, and turns markers into note references and
field payloads. Table cells use the same walker's final text.

Notes are numbered per kind in order of reference.

## Views (`document::view`)

`view(doc, ViewMode)` with `Final` (drop deleted runs, and paragraphs that
held only deleted text), `Original` (drop inserted runs, keep deleted ones)
and `Markup` (keep both). `with_notes(doc)` appends the note sections. The
viewer and the text and ANSI exports read `with_notes(view(doc, Final))`;
markdown reads `view(doc, Final)` and writes `[text](url)` links,
`[^n]`/`[^en]` references and their definitions. Part 4 makes the viewer's
mode switchable.

The unused regex-based `extract_citations`/`extract_bibliography` in
`export.rs` are removed; real citation data replaces them.

## Not in this part

Showing comments, changes or citation details (part 4 and 5), `w:fldSimple`,
`w:smartTag`, `w:customXml`, paragraph-mark and formatting revisions
(`w:pPrChange`, `w:rPrChange`), and comments' own formatting.

## Testing

- `prep`: rewrites on small XML strings (each row of the table, nesting,
  untouched bytes elsewhere), zip rebuild round trip, note bodies.
- `citations`: EndNote XML with `<style>` wrappers and several records; CSL
  JSON with literal names and date parts; every instruction kind.
- `fields`: nesting (EN.CITE around EN.CITE.DATA), a field spanning
  paragraphs, a field inside a deletion, result text.
- Loader: documents built with docx-rs's writer (insertions, deletions,
  hyperlinks, comments with a reply, fields), checked through the model and
  the views.
- Real manuscripts (local only, never committed): the tracked-changes
  manuscript reads with its insertions, EndNote citations resolve to works,
  a Zotero manuscript's citations and comment threads parse.
