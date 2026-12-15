# Review view: markup, the annotation sidebar, jumps and popups

Part 4 of 5 of the reading roadmap. Part 3 put tracked changes, comments,
notes, links and citations in the model; this part shows them, the way
Word's review pane and Zotero's annotation sidebar do, with vim keys.

## Markup / Final / Original

- The viewer keeps the loaded document and reads it through
  `view(doc, mode)`. **Markup** is the default (config `review = "markup"`,
  `"final"` or `"original"`): insertions and deletions both show.
- `gr` cycles Markup → Final → Original. `:set review=final` (short `rv`)
  sets it. The status bar shows the mode when the document has tracked
  changes.
- Switching keeps the cursor, marks and folds: the viewer reads
  `view_in_place`, which keeps every element and list item (emptied when
  nothing is left), so element and block indices are the same in every
  mode. The layout draws nothing for an empty paragraph or list item.
- `:w` and `:%y` export the final text whatever the mode; `:w x.json`
  writes the whole document.
- Markup styles: insertions underlined (green with colour on), deletions
  struck through (red), commented text on a dim yellow background, links
  underlined (blue), citations cyan, note references yellow. Without colour
  only the underline and strike-through remain.

## Anchors

The layout records, while it lays out runs, every stretch of text that
carries meta: `DocLayout.anchors: Vec<Anchor>` with `kind` (Insert, Delete,
Comment, Citation, Note, Link), `id` (index into the document's comments,
citations or notes; for changes, a running number), `start` and `end`
(`TextPos`, inclusive). Adjacent runs with the same revision (kind, author,
date) form one change. A comment's anchor spans from its first to its last
run, across paragraphs. Anchors are sorted by `start`.

Everything below reads anchors: jumps, the sidebar, the popup, `gx`.

## Jumps

| Keys | Moves to |
| --- | --- |
| `]c` `[c` | next / previous tracked change (vim's diff keys) |
| `]a` `[a` | next / previous comment ("annotation") |
| `]r` `[r` | next / previous citation |
| `]n` `[n` | next / previous note reference |

Counts work (`3]c`). Each jump goes in the jump list. No more matches:
"No more changes" (and so on) in the message row. Which-key lists them
under `]` and `[`.

## The sidebar

`R` ("review") toggles a sidebar on the right: 42 columns, or a third of
the screen when that is smaller, never leaving the text under 40 columns.
The text is laid out for the remaining width.

```
┌ Comments 12 · Changes 214 · Citations 110 · Notes 8 ┐
│ ▸ Jane Doe · 3 Mar 2026                             │
│   Is this age consistent with Table 2?              │
│   ↳ Yebo Liu: Yes, fixed.                           │
│ ✓ Ann Lee · 4 Mar 2026  (resolved, dimmed)          │
│   Cite the 2019 paper here.                         │
```

- Tabs: **Comments** (threads: author, date, text up to three lines,
  replies indented with `↳`, resolved ones dimmed with `✓`), **Changes**
  (`+ inserted text` / `− deleted text`, author, date), **Citations** (shown
  text, then the first work's title and container), **Notes** (number and
  text). Empty tabs are skipped.
- It follows the cursor: the entry at or before the cursor is marked `▸`
  and kept in view.
- `Ctrl-w w` (or `Ctrl-w l` / `Ctrl-w h`) moves focus between the text and
  the sidebar. Focused: `j`/`k` select, `Enter` moves the text cursor to the
  entry, `h`/`l` or `Tab` switch tabs, `K` opens the entry's popup, `R` or
  `q` closes, `Esc` returns focus to the text.

## Popup: `K`

`K` shows what is under the cursor, in a box near it: the comment thread,
the change (inserted/deleted, author, date), the citation's works (authors,
year, title, container, volume, issue, pages, DOI), the note's text, the
link's target. `j`/`k` scroll a long popup; `Esc`, `q` or `K` close it.
Nothing there: "Nothing to show here".

## Opening: `gx`

`gx` opens the link under the cursor with the system opener (`open`,
`xdg-open`, `start`). On a citation it opens the first work's DOI
(`https://doi.org/…`) or URL. Part 5 adds choosing among works and Zotero.

## Not in this part

Editing anything; author colours per reviewer; showing formatting
revisions; part 5's bibliography jumps and Zotero.

## Testing

Anchors from layouts built with meta; jump motions with counts and ends;
`view_map` and cursor keeping across modes; sidebar entries, selection and
following; popup content per kind; `gx` target choice (opener stubbed). pty
runs on the tracked-changes manuscript and a commented Zotero manuscript.
