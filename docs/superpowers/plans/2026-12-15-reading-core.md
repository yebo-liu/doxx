# Reading Core Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace doxx's element-by-element scrolling with a screen-line layout, a cursor and vim keys (spec: `docs/superpowers/specs/2026-12-15-reading-core-design.md`).

**Architecture:** `layout` turns a `Document` into screen lines with a source map; `reader` holds cursor, viewport, marks, jumps, search and selection and applies `Command`s; `vim` turns key events into `Command`s; `widgets::ReaderView` paints; `ui` runs the loop. The three new modules are declared in both `src/lib.rs` and `src/main.rs` (the binary compiles its own module tree).

**Tech Stack:** Rust 2021 (MSRV 1.88), ratatui 0.29, crossterm 0.28, ratatui-image 9 (`Resize::Crop`), unicode-segmentation, unicode-width, arboard, serde.

Plan scope note: the type contracts and the tests are written out in full; each
implementation step names the algorithm and the files, and the code lands in the
task's commit. Every task ends with `cargo test` green and `cargo clippy
--all-targets -- -D warnings` clean.

---

## File map

| File | Responsibility |
|---|---|
| `src/layout/mod.rs` | Types (`DocLayout`, `VLine`, `Cell`, `Block`, `TextPos`, ...), `TextPos` <-> screen conversion, `LayoutOptions` |
| `src/layout/line.rs` | `LineBuilder`: append styled text with source char indices, produce `VLine` with cells |
| `src/layout/wrap.rs` | Word wrap of `FormattedRun`s (moved from `widgets/document.rs`), no search styling |
| `src/layout/build.rs` | Element -> lines for every `DocumentElement` kind |
| `src/layout/search.rs` | `Query`, `Match`, `search()` over block texts |
| `src/layout/test_util.rs` | `#[cfg(test)]` builders for synthetic documents |
| `src/vim/mod.rs` | `Command`, `Motion`, `Scroll`, `YankTarget`, `TextObject`, `FindKind` |
| `src/vim/parser.rs` | `VimParser::feed(KeyEvent, in_visual) -> Feed` |
| `src/reader/mod.rs` | `ReaderState`, `apply(&DocLayout, Command) -> Outcome`, viewport and scrolloff |
| `src/reader/motion.rs` | Pure motion functions |
| `src/reader/text.rs` | Character classes, sentence boundaries, word boundaries in block text |
| `src/reader/marks.rs` | Marks and jumplist |
| `src/reader/search.rs` | Search state, prompt editing, incremental search |
| `src/reader/select.rs` | Visual ranges, text objects, range -> text |
| `src/widgets/reader_view.rs` | Paint visible lines, highlights, selection; report cursor cell; figure placement |
| `src/widgets/mod.rs` | Export `ReaderView` (old `DocumentWidget`/`LayoutCache` removed) |
| `src/ui.rs` | App, loop with input draining, smooth paging, status and message rows, outline, help, mouse, clipboard |
| `src/state.rs` | Persist `pos`, `marks`, `search_history` |
| `src/config.rs` | `scrolloff`, `smooth_scroll`, `restore_position`; vim default preset; `custom_bindings()` |
| `FORK.md` | Document the change |

---

## Core contracts (used by every task)

```rust
// src/layout/mod.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
pub struct TextPos { pub block: usize, pub ch: usize }

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Pos { pub line: usize, pub col: u16 }   // screen position in layout coordinates

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell { pub col: u16, pub width: u8, pub ch: Option<usize>, pub c: char }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind { Text, Blank, Rule, Figure { figure: usize, row: u16 } }

#[derive(Debug, Clone)]
pub struct VLine { pub spans: Vec<Span<'static>>, pub kind: LineKind, pub block: Option<usize>, pub cells: Vec<Cell> }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind { Heading(u8), Paragraph, ListItem, TableRow, Caption, Code, TextBox, Equation, Figure }

#[derive(Debug, Clone)]
pub struct Block { pub element: usize, pub kind: BlockKind, pub text: String, pub lines: Range<usize>, pub para_start: bool }

pub struct HeadingRef { pub line: usize, pub level: u8, pub title: String, pub element: usize }
pub struct FigureRef { pub first_line: usize, pub rows: u16, pub image: usize, pub element: usize }

pub struct LayoutOptions { pub color: bool, pub figure_rows: Vec<u16> } // rows per displayable figure, in order

pub struct DocLayout {
    pub width: u16,
    pub lines: Vec<VLine>,
    pub blocks: Vec<Block>,
    pub element_first_line: Vec<usize>,
    pub headings: Vec<HeadingRef>,
    pub figures: Vec<FigureRef>,
}
impl DocLayout {
    pub fn build(doc: &Document, width: u16, opts: &LayoutOptions) -> DocLayout;
    pub fn text_pos(&self, p: Pos) -> TextPos;          // nearest source position of a screen position
    pub fn screen_pos(&self, t: TextPos) -> Pos;         // clamps block and ch
    pub fn cell_index(&self, p: Pos) -> Option<usize>;   // cell at or left of p.col
    pub fn snap(&self, line: usize, want_col: u16) -> Pos; // nearest cell start to want_col
    pub fn heading_at(&self, line: usize) -> Option<&HeadingRef>; // last heading at or above line
}
```

Block text rules: paragraph = runs concatenated; heading = `"{number} {text}"` or
`text`; list item = runs; table row = cell contents joined by `\t` (title line is
a `Caption` block, header row is a `TableRow`); code = text; text box = lines
joined by `\n`; equation = latex; figure = description (its block spans the
figure rows and the caption line). `para_start` is false only for table rows
after the first row of the same table. Prefix graphemes (heading markers, list
bullets, table separators, box borders, `📐 `) get cells with `ch: None`;
trailing padding cells with `ch: None` that are spaces are trimmed.

```rust
// src/vim/mod.rs
pub enum FindKind { F, BackF, T, BackT }               // f F t T
pub enum Motion {
    Left, Right, Up, Down, LineStart, FirstNonBlank, LineEnd,
    WordFwd { big: bool }, WordBack { big: bool }, WordEnd { big: bool }, WordEndBack { big: bool },
    Find { kind: FindKind, c: char }, RepeatFind { reverse: bool },
    SentenceFwd, SentenceBack, ParaFwd, ParaBack, SectionFwd, SectionBack,
    FileStart,                       // gg (with count: that line)
    FileEnd,                         // G  (with count: that line)
    Percent,                         // {n}%
    WindowTop, WindowMiddle, WindowBottom,
}
pub enum Scroll { LineDown, LineUp, HalfDown, HalfUp, PageDown, PageUp, CursorCenter, CursorTop, CursorBottom }
pub enum TextObject { Word { around: bool, big: bool }, Sentence { around: bool }, Paragraph { around: bool } }
pub enum YankTarget { Motion(Motion), Line, Object(TextObject), Selection }
pub enum VisualKind { Char, Line }
pub enum Command {
    Move { motion: Motion, count: Option<usize> },
    Scroll { scroll: Scroll, count: Option<usize> },
    Yank { target: YankTarget, count: Option<usize> },
    SelectObject(TextObject),               // i/a object in visual mode
    Visual(VisualKind), SwapVisualEnds,
    StartSearch { forward: bool },
    SearchNext { reverse: bool, count: Option<usize> },
    SearchWord { forward: bool, count: Option<usize> },
    SetMark(char), JumpMark { mark: char, exact: bool },
    JumpOlder { count: Option<usize> }, JumpNewer { count: Option<usize> },
    ClearHighlight, Escape, Quit, ToggleOutline, ToggleHelp, CopyDocument,
}
pub enum Feed { Pending(String), Command(Command), Ignored }
```

```rust
// src/reader/mod.rs
pub enum Outcome { None, Quit, Yank(String), Message(String), OpenOutline, ToggleHelp, CopyDocument, Animate { from_top: usize } }
pub enum Mode { Normal, Visual { kind: VisualKind, anchor: TextPos }, Prompt }
pub struct ReaderState {
    pub cursor: Pos, pub want_col: u16, pub top: usize, pub height: u16, pub scrolloff: u16,
    pub mode: Mode, pub marks: Marks, pub jumps: JumpList, pub search: SearchState,
    pub last_find: Option<(FindKind, char)>,
}
impl ReaderState {
    pub fn new(scrolloff: u16) -> Self;
    pub fn apply(&mut self, l: &DocLayout, cmd: Command) -> Outcome;
    pub fn prompt_key(&mut self, l: &DocLayout, key: KeyEvent) -> Outcome; // while Mode::Prompt
    pub fn set_height(&mut self, l: &DocLayout, h: u16);
    pub fn relayout(&mut self, old: &DocLayout, new: &DocLayout); // keep cursor TextPos and its screen row offset
    pub fn goto_text(&mut self, l: &DocLayout, t: TextPos, jump: bool);
    pub fn selection(&self, l: &DocLayout) -> Option<(Pos, Pos, VisualKind)>;
}
```

---

### Task 1: layout types, line builder, wrap, paragraphs and headings

**Files:** Create `src/layout/{mod,line,wrap,build,test_util}.rs`; modify `src/lib.rs`, `src/main.rs` (add `mod layout;`).

- [ ] Write tests in `src/layout/mod.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::test_util::*;

    #[test]
    fn paragraph_wraps_and_maps_chars() {
        let d = doc(vec![para("alpha beta gamma delta")]);
        let l = DocLayout::build(&d, 11, &opts());
        let texts: Vec<String> = l.lines.iter().map(line_text).collect();
        assert_eq!(texts, vec!["alpha beta ", "gamma delta", ""]);
        assert_eq!(l.blocks.len(), 1);
        assert_eq!(l.blocks[0].text, "alpha beta gamma delta");
        assert_eq!(l.screen_pos(TextPos { block: 0, ch: 11 }), Pos { line: 1, col: 0 });
        assert_eq!(l.text_pos(Pos { line: 1, col: 6 }), TextPos { block: 0, ch: 17 });
    }

    #[test]
    fn heading_has_marker_cells_without_source() {
        let d = doc(vec![heading(1, "Intro", Some("1"))]);
        let l = DocLayout::build(&d, 40, &opts());
        assert_eq!(line_text(&l.lines[0]), "■ 1 Intro");
        assert_eq!(l.blocks[0].text, "1 Intro");
        assert_eq!(l.lines[0].cells[0].ch, None);
        assert_eq!(l.lines[0].cells[2].ch, Some(0));
        assert_eq!(l.headings[0].line, 0);
        assert_eq!(l.heading_at(5).map(|h| h.title.as_str()), Some("1 Intro"));
    }

    #[test]
    fn cjk_cells_are_two_columns_wide() {
        let d = doc(vec![para("古地磁学")]);
        let l = DocLayout::build(&d, 40, &opts());
        let cols: Vec<u16> = l.lines[0].cells.iter().map(|c| c.col).collect();
        assert_eq!(cols, vec![0, 2, 4, 6]);
        assert_eq!(l.snap(0, 3), Pos { line: 0, col: 2 });
    }

    #[test]
    fn element_first_line_indexes_elements() {
        let d = doc(vec![para("one"), para("two")]);
        let l = DocLayout::build(&d, 40, &opts());
        assert_eq!(l.element_first_line, vec![0, 2]);
    }
}
```

`test_util.rs` provides `doc(Vec<DocumentElement>) -> Document`, `para(&str)`,
`heading(level, &str, Option<&str>)`, `list(&[&str], ordered)`, `table(&[&[&str]])`,
`figure(&str)`, `opts() -> LayoutOptions`, `line_text(&VLine) -> String`.

- [ ] Run `cargo test --lib layout` and see them fail (module missing).
- [ ] Implement: `LineBuilder { spans, cells, col }` with `push(&str, Style, Option<usize>)` that splits graphemes, records `Cell { col, width, ch, c }` per grapheme, advances `col` by display width; `finish(kind, block) -> VLine` trims trailing `ch: None` space cells. `wrap.rs`: move `wrap_formatted_runs` from `widgets/document.rs`, drop search parameters, produce `Vec<Vec<(String grapheme, Style, usize ch)>>` per line using the same word buffering; `"\n"` breaks a line. `build.rs`: paragraph -> wrapped lines + one blank; heading -> marker by level (`"■ "`, `"  ▶ "`, `"    ◦ "`), styles as today, wrapped to width minus marker, + one blank. Conversions: `screen_pos` finds the block's line whose cells hold the largest `ch <= t.ch`; `text_pos` uses the cell at or left of the column, or the nearest cell with a `ch` on the line, or `{block, 0}` for a cell-less line of a block, or the previous block's end for blank lines.
- [ ] Run tests: pass. Commit `Add screen-line layout for paragraphs and headings`.

### Task 2: layout for lists, tables, equations, code, text boxes, page breaks, figures

**Files:** `src/layout/build.rs`, tests in `src/layout/mod.rs`.

- [ ] Tests:

```rust
#[test]
fn list_items_are_blocks_with_bullets() {
    let d = doc(vec![list(&["first item", "second"], false)]);
    let l = DocLayout::build(&d, 40, &opts());
    assert_eq!(line_text(&l.lines[0]), "• first item");
    assert_eq!(l.blocks.len(), 2);
    assert_eq!(l.blocks[1].kind, BlockKind::ListItem);
    assert_eq!(l.lines[0].cells[0].ch, None);
}

#[test]
fn table_truncates_non_ascii_by_width_without_panic() {
    let d = doc(vec![table(&[&["名称", "值"], &["古地磁学研究进展与展望", "x"]])]);
    let l = DocLayout::build(&d, 12, &opts());
    let row = l.lines.iter().find(|v| line_text(v).contains('…')).expect("truncated row");
    assert!(unicode_width::UnicodeWidthStr::width(line_text(row).as_str()) <= 12);
    assert_eq!(l.blocks.iter().filter(|b| b.kind == BlockKind::TableRow).count(), 2);
    assert!(!l.blocks[1].para_start);
    assert_eq!(l.blocks[1].text, "古地磁学研究进展与展望\tx");
}

#[test]
fn figure_occupies_its_rows_then_caption() {
    let d = doc(vec![figure("Fig. 1 Map")]);
    let mut o = opts();
    o.figure_rows = vec![4];
    let l = DocLayout::build(&d, 30, &o);
    assert!(matches!(l.lines[0].kind, LineKind::Figure { figure: 0, row: 0 }));
    assert!(matches!(l.lines[3].kind, LineKind::Figure { figure: 0, row: 3 }));
    assert!(line_text(&l.lines[4]).contains("Fig. 1 Map"));
    assert_eq!(l.figures[0].rows, 4);
    assert_eq!(l.blocks[0].kind, BlockKind::Figure);
}

#[test]
fn figure_without_image_is_one_caption_line() {
    let d = doc(vec![figure("Fig. 2")]);
    let l = DocLayout::build(&d, 40, &opts()); // figure_rows empty: not displayable
    assert!(line_text(&l.lines[0]).contains("Fig. 2"));
    assert!(l.figures.is_empty());
}
```

- [ ] Run, see fail. Implement each kind with today's look: list bullets (`"• "`, `"{n}. "`) and hanging indent; table title (Caption), header row bold, `─` rule, rows with columns scaled to width, cells truncated by display width with `…`, aligned, `│` separators, blank after; equation `📐 ` + latex wrapped; code lines clipped at width; text box with `┌─┐ │ │ └─┘` (content truncated by display width); page break `─` rule + blank; figure: if `figure_rows` has an entry for this figure index, `rows` Figure lines then caption `🖼️  {description}` + blank, else the caption with today's status text + blank. A figure counts as displayable when `Image { image_path: Some(_) }` and the options give it rows; the figure index advances only over displayable figures (matches protocol order).
- [ ] Pass, clippy clean. Commit `Lay out lists, tables, figures and other elements as screen lines`.

### Task 3: search over block texts

**Files:** `src/layout/search.rs`.

- [ ] Tests:

```rust
#[test]
fn finds_every_match_char_indexed() {
    let d = doc(vec![para("Ab ab AB"), para("café ab")]);
    let l = DocLayout::build(&d, 40, &opts());
    let m = search(&l, &Query::new("ab"));
    assert_eq!(m.iter().map(|m| (m.block, m.start, m.end)).collect::<Vec<_>>(),
               vec![(0, 0, 2), (0, 3, 5), (0, 6, 8), (1, 5, 7)]);
}
#[test]
fn smartcase_upper_query_is_case_sensitive() {
    let d = doc(vec![para("Ab ab AB")]);
    let l = DocLayout::build(&d, 40, &opts());
    assert_eq!(search(&l, &Query::new("AB")).len(), 1);
}
#[test]
fn whole_word_query() {
    let d = doc(vec![para("pole poles pole.")]);
    let l = DocLayout::build(&d, 40, &opts());
    let q = Query { text: "pole".into(), whole_word: true, ..Query::new("pole") };
    assert_eq!(search(&l, &q).len(), 2);
}
```

- [ ] Implement `Query { text, case_sensitive, whole_word }`, `Query::new` sets `case_sensitive = text.chars().any(char::is_uppercase)`; `Match { block, start, end }` (char indices); compare on `Vec<char>` with per-char lowercase (single-char mapping, so indices stay aligned); whole word checks keyword chars on both sides. Pass, commit `Search every occurrence in the layout`.

### Task 4: vim key parser

**Files:** `src/vim/mod.rs` (types above), `src/vim/parser.rs`; add `mod vim;` to lib and main.

- [ ] Tests (helper `feed_str(&mut VimParser, "3w", visual) -> Vec<Feed>`; special keys via `KeyEvent`):

```rust
#[test] fn count_and_motion() { assert_eq!(last("3w"), cmd(Move { motion: WordFwd { big: false }, count: Some(3) })); }
#[test] fn zero_is_line_start_unless_counting() {
    assert_eq!(last("0"), cmd(Move { motion: LineStart, count: None }));
    assert_eq!(last("10j"), cmd(Move { motion: Down, count: Some(10) }));
}
#[test] fn gg_and_counted_g() {
    assert_eq!(last("gg"), cmd(Move { motion: FileStart, count: None }));
    assert_eq!(last("42G"), cmd(Move { motion: FileEnd, count: Some(42) }));
}
#[test] fn pending_shows_keys() { let mut p = VimParser::default(); assert_eq!(p.feed(key('2'), false), Feed::Pending("2".into())); assert_eq!(p.feed(key('g'), false), Feed::Pending("2g".into())); }
#[test] fn find_char() { assert_eq!(last("f,"), cmd(Move { motion: Find { kind: FindKind::F, c: ',' }, count: None })); }
#[test] fn brackets() { assert_eq!(last("]]"), cmd(Move { motion: SectionFwd, count: None })); assert_eq!(last("[["), cmd(Move { motion: SectionBack, count: None })); }
#[test] fn yank_forms() {
    assert_eq!(last("yy"), cmd(Yank { target: YankTarget::Line, count: None }));
    assert_eq!(last("y2w"), cmd(Yank { target: YankTarget::Motion(WordFwd { big: false }), count: Some(2) }));
    assert_eq!(last("yip"), cmd(Yank { target: YankTarget::Object(TextObject::Paragraph { around: false }), count: None }));
}
#[test] fn visual_keys() {
    assert_eq!(last_v("y"), cmd(Yank { target: YankTarget::Selection, count: None }));
    assert_eq!(last_v("o"), cmd(SwapVisualEnds));
    assert_eq!(last_v("ip"), cmd(SelectObject(TextObject::Paragraph { around: false })));
    assert_eq!(last("o"), cmd(ToggleOutline));
}
#[test] fn marks_and_jumps() {
    assert_eq!(last("ma"), cmd(SetMark('a')));
    assert_eq!(last("'a"), cmd(JumpMark { mark: 'a', exact: false }));
    assert_eq!(last("``"), cmd(JumpMark { mark: '`', exact: true }));
    assert_eq!(last_key(ctrl('o')), cmd(JumpOlder { count: None }));
}
#[test] fn scrolls() {
    assert_eq!(last("d"), cmd(Scroll { scroll: Scroll::HalfDown, count: None }));
    assert_eq!(last("zz"), cmd(Scroll { scroll: Scroll::CursorCenter, count: None }));
    assert_eq!(last_key(ctrl('e')), cmd(Scroll { scroll: Scroll::LineDown, count: None }));
}
#[test] fn search_keys() { assert_eq!(last("/"), cmd(StartSearch { forward: true })); assert_eq!(last("*"), cmd(SearchWord { forward: true, count: None })); }
#[test] fn unknown_sequence_is_ignored_and_resets() { let mut p = VimParser::default(); feed_str(&mut p, "gx", false); assert_eq!(p.feed(key('j'), false), cmd(Move { motion: Down, count: None })); }
#[test] fn escape_cancels_pending() { let mut p = VimParser::default(); p.feed(key('3'), false); assert_eq!(p.feed(esc(), false), cmd(Escape)); }
#[test] fn quit_keys() { assert_eq!(last("q"), cmd(Quit)); assert_eq!(last("ZZ"), cmd(Quit)); }
```

- [ ] Implement the parser as a small state machine: `count: Option<usize>`, `prefix: Option<Prefix>` (`G` for `g`, `Z`, `Bracket(char)`, `Mark`, `Quote(exact)`, `Find(kind)`, `Yank`, `YankObject(around)`, `VisualObject(around)`), `keys: String` for the pending display. Key table from the spec; `Home`/`End` are `LineStart`/`LineEnd`; Enter is `Down`; Backspace is `Left`; `F1` is `ToggleHelp`; Tab and Ctrl-i are `JumpNewer`. Shift is dropped from char keys before matching (terminals report `G` with Shift).
- [ ] Pass, commit `Parse vim key sequences into commands`.

### Task 5: reader state, vertical motions, scrolling, viewport

**Files:** `src/reader/mod.rs`, `src/reader/motion.rs`.

- [ ] Tests (helper `fixture(n_paras, width, height) -> (DocLayout, ReaderState)` with one-line paragraphs `"line {i}"`, so line `2*i` is paragraph i):

```rust
#[test] fn j_moves_and_keeps_scrolloff() {
    let (l, mut r) = fixture(50, 40, 10);  // scrolloff 3 in fixture
    for _ in 0..7 { r.apply(&l, mv(Down)); }
    assert_eq!(r.cursor.line, 7);
    assert_eq!(r.top, 1); // 7 + 3 - (10 - 1)
}
#[test] fn ctrl_e_keeps_cursor_on_screen() {
    let (l, mut r) = fixture(50, 40, 10);
    r.apply(&l, sc(Scroll::LineDown, Some(5)));
    assert_eq!(r.top, 5);
    assert_eq!(r.cursor.line, 8); // top + scrolloff
}
#[test] fn half_page_moves_view_and_cursor() {
    let (l, mut r) = fixture(50, 40, 10);
    r.apply(&l, sc(Scroll::HalfDown, None));
    assert_eq!((r.top, r.cursor.line), (5, 8));
}
#[test] fn g_and_gg_and_percent() {
    let (l, mut r) = fixture(50, 40, 10);
    r.apply(&l, mv(FileEnd)); assert_eq!(r.cursor.line, l.lines.len() - 1);
    r.apply(&l, Command::Move { motion: FileEnd, count: Some(5) }); assert_eq!(r.cursor.line, 4);
    r.apply(&l, Command::Move { motion: Percent, count: Some(50) }); assert_eq!(r.cursor.line, (l.lines.len() * 50).div_ceil(100) - 1);
    r.apply(&l, mv(FileStart)); assert_eq!(r.cursor.line, 0);
}
#[test] fn h_m_l_respect_scrolloff() {
    let (l, mut r) = fixture(50, 40, 10);
    r.apply(&l, sc(Scroll::LineDown, Some(10)));
    r.apply(&l, mv(WindowTop)); assert_eq!(r.cursor.line, 13);
    r.apply(&l, mv(WindowBottom)); assert_eq!(r.cursor.line, 16);
    r.apply(&l, mv(WindowMiddle)); assert_eq!(r.cursor.line, 14);
}
#[test] fn zt_zz_zb() {
    let (l, mut r) = fixture(50, 40, 10);
    r.apply(&l, Command::Move { motion: FileEnd, count: Some(30) });
    r.apply(&l, sc(Scroll::CursorTop, None)); assert_eq!(r.top, 29 - 3);
    r.apply(&l, sc(Scroll::CursorCenter, None)); assert_eq!(r.top, 29 - 5);
    r.apply(&l, sc(Scroll::CursorBottom, None)); assert_eq!(r.top, 29 + 3 + 1 - 10);
}
#[test] fn j_k_keep_wanted_column() { /* paragraphs "long line here", "ab", "long line here": l l l l j j -> col back to 4 */ }
#[test] fn figure_is_one_stop_for_j() { /* para, figure(rows 4), para: from line 0: j -> blank(1), j -> figure first row(2), j -> caption line(6) */ }
```

- [ ] Implement `apply` for `Move` (vertical, line start/end/first-non-blank, Left/Right within the line's cells, FileStart/FileEnd/Percent, H/M/L) and `Scroll`. `clamp_view()` enforces scrolloff after cursor moves; `follow_cursor()` moves the cursor into `[top+so, top+h-1-so]` after view scrolls. Figure rows other than row 0 are skipped by `j k`; when the cursor sits on a figure, `clamp_view` treats the figure's rows as the cursor extent. `top` is at most `lines.len() - 1`. Page scrolls return `Outcome::Animate { from_top }` when `top` changed.
- [ ] Pass, commit `Add cursor, viewport and vertical motions`.

### Task 6: word, find, sentence, paragraph and heading motions

**Files:** `src/reader/text.rs`, `src/reader/motion.rs`.

- [ ] Tests:

```rust
#[test] fn w_crosses_wrapped_lines_and_blocks() { /* para "one two three four" width 9, para "five": w x4 -> start of "five" */ }
#[test] fn w_e_b_ge_basic() { /* "foo.bar baz": w -> '.', w -> 'bar', e -> 'r', b -> 'b' of bar, W -> baz */ }
#[test] fn cjk_chars_are_words() { /* "地磁 data": w from 地 -> 磁 -> d */ }
#[test] fn find_in_block_and_repeat() { /* "a,b,c,d": f, -> col1; ; -> col3; , -> col1; t, from col0 -> col0? (vim: t lands before) */ }
#[test] fn sentence_motion_skips_abbreviations() {
    // "Smith et al. (2020) found poles. Fig. 3 shows them. Next one."
    // ) from start -> "Fig." is NOT a boundary after "found poles." ... ) lands on "Fig." (start of 2nd sentence), ) -> "Next"
}
#[test] fn paragraph_motion_treats_table_as_one_stop() { /* para, table(3 rows), para: } from para0 -> table first line, } -> para after */ }
#[test] fn section_motion_goes_to_headings() { /* h1, para, h2, para: ]] from 0 -> h2 line, [[ -> 0 */ }
```

- [ ] Implement `text.rs`: `CharClass { Space, Word, Punct, Cjk }` (`Word` = alphanumeric or `_`; `Cjk` = CJK ideographs, kana, hangul, each char a separate word); a document char stream over `(Pos, char)` that walks cells with `ch: Some` across lines, inserting one virtual space between lines of different blocks and at wrap points; `w/b/e/ge` and their big variants follow vim's rules over that stream; `f/t` search the current block text and map back with `screen_pos`; `sentence_starts(text) -> Vec<usize>` with the abbreviation list in the spec; `( )` move to the previous/next start, across blocks; `{ }` to the previous/next block with `para_start`; `[[ ]]` to `headings`.
- [ ] Pass, commit `Add word, find, sentence, paragraph and heading motions`.

### Task 7: marks, jumplist and search

**Files:** `src/reader/marks.rs`, `src/reader/search.rs`, `src/reader/mod.rs`.

- [ ] Tests:

```rust
#[test] fn mark_and_return() { /* ma at line 10, G, 'a -> line 10, `` -> back to last line */ }
#[test] fn jumplist_ctrl_o_ctrl_i() { /* G, gg, 20G: Ctrl-o -> line 0? order: jumps [start, end, 0]; Ctrl-o returns to previous positions, Ctrl-i forward */ }
#[test] fn jump_truncates_forward_list() { /* G, Ctrl-o, 10G, Ctrl-i -> stays (nothing newer) */ }
#[test] fn search_prompt_incremental_and_cancel() {
    // StartSearch, type "line 3" -> top shows match while typing, Esc -> cursor and top restored
}
#[test] fn search_accept_n_and_wrap() {
    // "/line 1" Enter: cursor at first match after cursor; n repeats; past last -> wraps with Message containing "BOTTOM"
}
#[test] fn backward_search_and_capital_n() { /* "?" search moves backwards; N reverses */ }
#[test] fn star_searches_whole_word_under_cursor() { /* "pole poles pole": * from first 'pole' -> third word */ }
#[test] fn history_recall_with_up() { /* two searches, StartSearch, Up -> second query text */ }
```

- [ ] Implement `Marks { map: HashMap<char, TextPos>, last_jump: Option<TextPos> }` and `JumpList { list: Vec<TextPos>, idx: usize }` (max 100; `push(pos)` truncates entries after `idx`, removes an equal entry, appends, sets `idx = len`; `older(cur)` appends `cur` first if `idx == len`). Jumps listed in the spec call `record_jump()` before moving. `SearchState { query: Option<Query>, forward: bool, matches: Vec<Match>, history: Vec<String> (max 50), prompt: Option<Prompt> }`; `Prompt { text, forward, origin: (Pos, usize), hist_idx }`. Typing recomputes matches and places the view at the first match at/after origin (cursor shown there); Enter records a jump from origin and moves; Esc restores; Backspace on empty text cancels. `n`/`N` pick the next match after/before the cursor's `TextPos` in document order and wrap with `Message("search hit BOTTOM, continuing at TOP")` or the TOP variant; no match gives `Message("Pattern not found: {q}")`.
- [ ] Pass, commit `Add marks, jumplist and incremental search`.

### Task 8: visual mode, text objects and yank

**Files:** `src/reader/select.rs`, `src/reader/mod.rs`.

- [ ] Tests:

```rust
#[test] fn visual_char_yank_joins_wrapped_lines() {
    // para "alpha beta gamma delta" width 11; v, then move to "gamma" end -> y -> "alpha beta gamma"
}
#[test] fn visual_line_yank_spans_blocks() { /* V j j over para0, blank, para1 -> "line 0\n\nline 1" */ }
#[test] fn yank_inner_paragraph() { /* yip on a wrapped paragraph -> full block text */ }
#[test] fn yank_word_objects() { /* yiw on "beta" -> "beta"; yaw -> "beta " */ }
#[test] fn yank_inner_sentence() { /* "One. Two two. Three." cursor in Two -> yis -> "Two two." */ }
#[test] fn yank_motion() { /* y2w from "alpha" -> "alpha beta " ; yy -> current screen line's text */ }
#[test] fn escape_leaves_visual() { /* v, Escape -> Mode::Normal */ }
#[test] fn swap_ends() { /* v, w, o -> cursor at anchor */ }
```

- [ ] Implement: `range_text(l, a: TextPos, b: TextPos) -> String` (inclusive, ordered; slices of each touched block's text, joined with `"\n\n"`; figure blocks contribute their description only when wholly inside); charwise visual selects `[min, max]` cells; linewise covers whole screen lines; text objects compute ranges in block text; `Yank` returns `Outcome::Yank(text)` and leaves visual mode; `y{motion}` is exclusive for `w`/`b`/`(` etc. and inclusive for `e`/`f`/`t`/`$` like vim.
- [ ] Pass, commit `Add visual selection, text objects and yank`.

### Task 9: ReaderView widget

**Files:** `src/widgets/reader_view.rs`, `src/widgets/mod.rs`.

```rust
pub struct ReaderView<'a> {
    pub layout: &'a DocLayout, pub top: usize,
    pub matches: &'a [Match], pub current: Option<usize>,
    pub selection: Option<(Pos, Pos, VisualKind)>,
}
impl ReaderView<'_> {
    /// Paints text into `area` and returns the visible figures as (figure, area, clip_top).
    pub fn render(&self, area: Rect, buf: &mut Buffer) -> Vec<(usize, Rect, bool)>;
}
```

- [ ] Tests with `Buffer::empty(Rect::new(0, 0, 20, 5))`: paints lines from `top`; current match cells have yellow bg, others indexed 240; selection reversed; a figure starting above `top` reports `clip_top = true` and an area clipped to the screen; a figure reaching past the bottom reports a shorter area and `clip_top = false`.
- [ ] Implement (search highlight by mapping match char ranges to cells of the block's lines). Commit `Add ReaderView that paints the layout window`.

### Task 10: wire the app

**Files:** `src/ui.rs`, `src/widgets/mod.rs`, delete `src/widgets/document.rs`, `src/config.rs`, `src/keymap/*` (unchanged API).

- [ ] App holds `document`, `layout: DocLayout` (rebuilt when text width or height changes, calling `reader.relayout`), `reader`, `parser`, `keymap`, `custom: HashMap<KeyBinding, Action>`, `vim: bool`, `view: Document | Outline`, `outline_state`, `show_help`, `clipboard`, `message`, figures, `max_width`, `smooth_scroll`, `anim`.
- [ ] Loop: draw if dirty; wait with `event::poll` (16 ms while animating, otherwise blocking `read`); handle the event, then drain `while poll(Duration::ZERO)`; resize events relayout.
- [ ] Key routing: prompt mode -> `reader.prompt_key`; outline view -> existing outline handling via `keymap` actions; vim preset -> custom single-key overrides when parser idle, else `parser.feed`; other presets -> `keymap` actions mapped to commands (`ScrollUp/Down` -> `Scroll::LineUp/Down`, page and half page, `GotoStart/End`, `EnterSearch` -> `StartSearch`, `SearchNext/Previous`, `ToggleSearchState` -> `ClearHighlight` toggle, `Copy` -> `CopyDocument`, `ToggleOutline`, `ToggleHelp`, `Quit`, `Escape`).
- [ ] Outcomes: `Yank(text)` -> clipboard (arboard, else OSC 52 `\x1b]52;c;{base64}\x07` written to stdout, else message) and message `"{n} lines yanked"` or `"{n} characters yanked"`; `CopyDocument` -> `export::format_as_text`.
- [ ] Screen: text column (no border, `max_width` centred) above a status row and a message row. Status: ` NORMAL ` / ` VISUAL ` / ` V-LINE ` badge, `§{heading}`, right side `{pending}  {line}/{total}  {pct}%`. Message row: prompt `/{text}` with the terminal cursor at its end, else the message. Terminal cursor at the document cursor (`Frame::set_cursor_position`) when not animating.
- [ ] Outline: selecting a heading -> `reader.goto_text(l, TextPos { block of heading, ch: 0 }, jump = true)`; `open_outline` selects the heading at the cursor.
- [ ] Mouse: wheel = 3 x `Scroll::LineDown/Up`; left click -> cursor to the cell under the pointer; drag -> charwise visual from the press position.
- [ ] Help overlay (F1): static vim key reference for the vim preset; the existing action list for others.
- [ ] CLI: `--search` runs the search and jumps to the first match; `--page n` -> element `(n-1)*10`; `--outline` opens the outline.
- [ ] Remove `ViewMode::Search`, `render_search`, `DocumentWidget`, `LayoutCache`. `cargo test` and clippy clean; run `cargo run -- tests/fixtures/comprehensive.docx` in a pty (pyte harness) and check j/k, `/`, `v`/`y`. Commit `Drive the viewer with the layout, cursor and vim keys`.

### Task 11: figures cropped at the edges

**Files:** `src/ui.rs` (figure setup), `src/widgets/reader_view.rs` (already reports clip).

- [ ] On image init keep each decoded image (downscaled to at most 1600 px wide) and its aspect; on every layout build compute rows = `round(cols * aspect)` clamped to `3..=height-3`, scale the image to fit `cols*cell_w x rows*cell_h`, make a new resize protocol. Render each visible figure with `StatefulImage::new().resize(Resize::Crop(Some(CropOptions { clip_top, clip_left: false })))`. Skip figures while animating.
- [ ] Check by hand on `tests/fixtures/images.docx` with kitty detection (FORK.md harness): a figure half above the top shows its lower part. Commit `Crop figures at the screen edge instead of squashing them`.

### Task 12: smooth paging

**Files:** `src/ui.rs`.

- [ ] `Animation { from: usize, to: usize, start: Instant }`; on `Outcome::Animate { from_top }` with `smooth_scroll` on, set it; draw uses `from + (to - from) * eased(t)` with `t = elapsed / 100 ms`, ease-out cubic; done at `t >= 1`; any key clears it first. Unit test the interpolation function (`t=0 -> from`, `t=1 -> to`, monotone). Commit `Animate page moves`.

### Task 13: persistence and config

**Files:** `src/state.rs`, `src/config.rs`, `src/ui.rs`.

- [ ] Tests: `DocumentState` round-trips `pos`, `marks`, `search_history` through JSON; an old JSON with only `scroll_offset` loads (fields default); config `[display]` parses `scrolloff`, `smooth_scroll`, `restore_position` with defaults 5 / true / true when absent; default preset is `vim`; `custom_bindings()` returns only the `[keymap.custom]` entries.
- [ ] Implement; on start, restore `pos` (or the old `scroll_offset` element) when `restore_position || --restore-position`; restore marks and history; on quit save them. Commit `Remember position, marks and search history; add reading options`.

### Task 14: docs and verification

- [ ] Update `FORK.md` (table row "Reading core" with the key summary and new config keys). Run `./scripts/check.sh`. Install with `cargo install --path . --locked --force`. Exercise a real manuscript from `~/Dropbox/Project` in the pty harness (not committed). Commit `Document the reading core in FORK.md`.
