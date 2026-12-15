# Reading core: line layout, cursor and vim keys

Status: approved 2026-12-15. Part 1 of 5 of the "vim plus + Zotero" reading
experience for the yebo-liu/doxx fork.

| Part | Scope | Depends on |
|---|---|---|
| **1. Reading core (this spec)** | Screen-line layout, cursor, smooth scrolling, vim motions, search, marks, jumplist, visual select and yank | none |
| 2. Vim plus | Folds (zc/zo/za/zM/zR), jump labels, which-key popup, `:` command line | 1 |
| 3. Word content | Comments and replies, tracked changes, footnotes, hyperlinks, EndNote and Zotero citation fields | none |
| 4. Review view | Markup / Final / Original toggle, Zotero-style sidebar, change and comment jumps, popups | 1, 3 |
| 5. Citations | Full-reference popup, jump to bibliography, open DOI, open in Zotero | 3, 4 |

Built fork-first: the view layer is restructured freely; the parsing work of
part 3 stays in separate commits so it can be offered upstream.

## Problem

doxx scrolls by document element: one `j` skips a whole paragraph, a long
paragraph jumps off screen at once, and there is no cursor, so no word motion,
selection or copy of a passage is possible. Search finds only the first match in
each element, and its byte offsets misplace highlights in non-ASCII text. Table
cells are truncated by byte index, which panics on non-ASCII text (upstream
#103). Figures that reach the screen edge are squashed to fit.

## Goals

- Every scroll moves by screen line (keys, mouse wheel, every keymap preset).
- A block cursor with the full set of vim reading motions, counts, marks,
  jumplist, search and visual selection with yank.
- No lag when a key is held: a frame is drawn only after all waiting input is
  handled.
- Positions (last position, marks) survive a window resize or a change of
  `max_width`.

Non-goals for part 1: folds, jump labels, which-key, `:` commands (part 2);
comments, tracked changes, citations (parts 3 to 5); editing.

## Screen

- No border box. The text column keeps `[display] max_width` and stays centred.
- Bottom two rows replace the three-row status bar:
  - status row: mode (`NORMAL`, `VISUAL`, `V-LINE`), current section (nearest
    heading at or above the cursor), pending keys and count (vim's showcmd),
    `line/total` and percent;
  - message row: the `/` or `?` prompt while searching, otherwise the last
    message (copied, search wrapped, pattern not found).
- The terminal's own cursor marks the cursor position (block shape).
- The full-screen outline (`o`) stays as it is; choosing a heading moves the
  cursor to it and records a jump. The full-screen search results page is
  removed in every preset; search is the bottom prompt.

## Keys

Counts prefix any motion or scroll (`5j`, `3}`, `2n`). Keys that start no
command are ignored. `Esc` cancels a pending count or prefix, leaves visual
mode, or clears search highlights.

| Group | Keys |
|---|---|
| Characters and lines | `h j k l`, arrows, `0 ^ $`, `gj gk` (same as `j k`) |
| Words | `w b e ge W B E gE` |
| Find in line | `f F t T` + char, `; ,` |
| Sentences | `( )`; boundary is `.`, `?` or `!` followed by space and an upper-case letter, digit or quote, except after abbreviations (et al., e.g., i.e., Fig., Figs., Eq., Eqs., ca., c., cf., vs., etc., No., Vol., pp., initials such as `J.`) |
| Paragraphs | `{ }` move to the start of the previous/next block |
| Headings | `[[ ]]` previous/next heading |
| File | `gg`, `G`, `{n}G` (screen line n), `{n}%` |
| Window | `H M L` |
| Scroll | `Ctrl-e Ctrl-y` (one line), `Ctrl-d Ctrl-u` and `d u` (half page), `Ctrl-f Ctrl-b`, `Space`, PageDown/PageUp (page), `zz zt zb` |
| Search | `/` and `?` with incremental highlight, smartcase (case-insensitive unless the query has an upper-case letter), Enter accepts, Esc returns to where the search started, Up/Down recall history; `n N` repeat in/against the search direction and wrap with a message; `* #` search the word under the cursor as a whole word |
| Marks | `m{a-z}`, `'{a-z}` (line start), `` `{a-z} `` (exact), `''` and ``` `` ``` (previous jump position) |
| Jumplist | `Ctrl-o`, `Ctrl-i`/Tab; jumps are `G gg / ? n N * # ' ` { } ( ) [[ ]] H M L {n}%` and outline selection |
| Visual | `v`, `V`, `o` (swap ends), any motion extends, `y` yanks and leaves visual mode |
| Yank | `y{motion}`, `yy`, text objects `iw aw is as ip ap` (also after `v`) |
| Other | `q` and `ZZ` quit, `o` outline, `F1` help, mouse wheel scrolls 3 lines, click places the cursor, drag selects (visual mode) |

Yank copies source text: soft-wrapped lines are joined back with spaces,
blocks are separated by a blank line. Clipboard via `arboard`; if that fails,
OSC 52; if both fail, a message says so.

`d`/`u` stay half-page (as in the existing vim preset): delete and undo have no
meaning in a viewer.

The `vim` preset is the built-in default in this fork. The `default` and `less`
presets keep their single-key bindings, mapped onto the new view (scroll by
line, page by page). `[keymap.custom]` single-key overrides apply in every
preset and win over the vim parser when no prefix is pending.

## Architecture

Three new modules, declared in both `lib.rs` (tested there) and `main.rs` (the
binary has its own module tree):

### `layout`: document to screen lines

`DocLayout::build(&Document, width: u16, &LayoutOptions) -> DocLayout`, rebuilt
only when the text width or figure set changes.

```rust
pub struct DocLayout {
    pub width: u16,
    pub lines: Vec<VLine>,
    pub blocks: Vec<Block>,             // text units in document order
    pub element_first_line: Vec<usize>, // element index -> first line
    pub headings: Vec<HeadingRef>,      // line, level, title
    pub figures: Vec<FigureRef>,        // first line, rows, image index
}
pub struct VLine {
    pub spans: Vec<Span<'static>>,       // styled, as drawn
    pub kind: LineKind,                  // Text, Blank, Rule, TableRow, Figure { figure, row }
    pub block: Option<usize>,            // block this line shows
    pub cells: Vec<Cell>,                // per grapheme: display column, width, char index in block
}
pub struct Block {
    pub element: usize,
    pub kind: BlockKind,                 // Heading, Paragraph, ListItem, TableRow, Code, TextBox, Equation, Caption
    pub text: String,                    // plain, unwrapped text the yank and search use
    pub lines: Range<usize>,
}
```

Positions are `TextPos { block, ch }` (char index in the block's text); a
screen position is `(line, col)`. `DocLayout` converts between them. Saved
state and marks use `TextPos`, so they survive relayout.

The per-element drawing in `widgets/document.rs` (headings, paragraphs, lists,
tables, equations, code, text boxes, page breaks, figure placeholders) moves
into `layout` and produces `VLine`s with today's look. Word wrapping keeps the
existing algorithm. Table cells are truncated by display width (fixes #103).
Search highlights are not baked into lines; they are painted at draw time.

Search lives here too: `layout::search(&DocLayout, &Query) -> Vec<Match>`
finds every occurrence in every block, char-indexed, smartcase, optional whole
word. The library's `document::search_document` stays for the CLI and its tests.

### `reader`: state and motions

- `Cursor { line, col, want_col }` (`want_col` keeps the column across `j k`),
  `Viewport { top, height }` with `scrolloff` (default 5).
- `motions`: pure functions `fn(&DocLayout, Pos, count) -> Pos` for every motion
  in the key table. Word classes follow vim (word chars, punctuation, space);
  CJK characters each count as a word. Figures are one stop for `j k`; `Ctrl-e
  Ctrl-y` move through them row by row.
- `marks`: `m`/`'`/`` ` ``, previous-jump mark, jumplist (max 100, vim
  semantics: a jump truncates the forward list).
- `selection`: visual range (charwise or linewise) and text objects to source
  text.
- `ReaderState` holds the above plus search state; `apply(Command)` mutates it.

### `vim`: keys to commands

`VimParser::feed(KeyEvent) -> Feed` where `Feed` is `Pending` (show in status),
`Command(Command)` or `Ignored`. It handles counts, prefixes (`g z [ ] m ' `
f F t T y Z`), visual modes and the search prompt. No terminal code, no
document access: tests feed key strings and assert the commands.

### `ui` and `widgets`

- Event loop: block for the first event, then drain every event already waiting
  (`poll(0)`) before drawing. Redraw only when state changed.
- `widgets::ReaderView` paints lines `top..top+height` (plus `max_width`
  centring), then search highlights, the visual selection and the cursor, then
  figures.
- `ui.rs` keeps setup, the loop and screen composition; App state moves into
  `ReaderState`.

## Figures

Each figure is scaled once per text width to exactly its column by row size in
pixels (font cell size from the picker), then rendered with
`ratatui-image::Resize::Crop`: `clip_top` when its top is above the screen,
default (clip bottom) when its bottom is below. No squashing.

## Smooth paging

`Ctrl-d Ctrl-u Ctrl-f Ctrl-b`, `d u`, `Space`, PageUp/PageDown animate the move
over about 100 ms (frames about 16 ms apart); figures are drawn when the
animation ends. Any key ends the animation at its target at once.
`[display] smooth_scroll = false` turns it off. Jumps (`G`, search, marks) do not
animate.

## Persistence

`state.json` per document gains `pos: TextPos`, `marks: {char: TextPos}`,
`search_history` (last 50). Old entries with only `scroll_offset` restore to
that element. `[display] restore_position` (default true) restores the last
position; `--restore-position` remains accepted. A position past the end
(the file changed) is clamped.

## Config

```toml
[display]
scrolloff = 5           # lines kept above/below the cursor
smooth_scroll = true    # animate page moves
restore_position = true # reopen where you left off
```

## Errors

- Clipboard: arboard, then OSC 52, then a message.
- Unknown key or sequence: ignored, pending state cleared.
- Unreadable state file: open at the top (as now).
- Figure that fails to scale or encode: placeholder line with its description.

## Performance

Key press to frame under 16 ms for text; layout of a 50-page manuscript under
50 ms; memory within the existing 50 MB target.

## Testing

- `layout`: wrap ranges and `TextPos` round trips, CJK widths, table
  truncation with non-ASCII (no panic), figures occupy their rows, headings and
  element index.
- `vim`: table-driven key strings to commands (`3w`, `gg`, `d`, `f,`, `vipy`,
  `ma`, `'a`, counts with prefixes, Esc cancels).
- `reader`: motions on synthetic documents (word, sentence with "et al.",
  paragraph, heading, find, H M L, scrolloff, Ctrl-e keeping the cursor on
  screen), jumplist and marks, yank text of visual and text-object ranges.
- Screen: ratatui `TestBackend` snapshots of a few states (cursor, visual
  selection, search highlights, status row).
- By hand: the user's real manuscripts in a pseudo-terminal (pyte harness
  described in FORK.md). Never committed.
