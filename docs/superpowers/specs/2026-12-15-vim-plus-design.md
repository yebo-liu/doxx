# Vim plus: folds, jump labels, which-key and the command line

Status: approved 2026-12-15 (the user delegated design decisions for parts 2
to 5). Part 2 of 5 of the "vim plus + Zotero" reading experience; builds on
part 1 (`2026-12-15-reading-core-design.md`).

## Goals

- Fold any heading's section to one line, vim style, and keep folds per document.
- Jump anywhere on screen in two or three keys with labels.
- After a prefix key (`g`, `z`, `[`, `'`, `y`, ...) pause and see what can follow.
- A `:` command line for the things that have no key: options, export, marks.

Non-goals: folding figures or tables on their own, label jumps as a `y` target,
editing commands, opening other files.

## Folds

A section is a heading plus every element up to the next heading of the same
or a higher level. Every heading starts a fold; there is no fold for text
before the first heading.

A closed fold shows the heading line followed by `  ⋯ N lines` (dark grey), where
N counts the screen lines it hides at the current width. Nested state is kept:
closing a parent hides its children, and reopening it shows them as they were.

| Keys | Effect |
|---|---|
| `zc` | Close the innermost open section that contains the cursor |
| `zo` | Open the closed fold under the cursor |
| `za` | `zo` on a closed fold, else `zc` |
| `zC` `zO` `zA` | The same for the section and every section inside it |
| `zM` / `zR` | Close / open all |
| `zm` / `zr` | Close / open one more heading level (fold level) |
| `zj` / `zk` | Next / previous fold start (same as `]]` / `[[`) |

Moves that leave the cursor inside a closed fold open it, as vim's default
`foldopen` does: search (`n`, `*`, `/`), marks, the jump list, the outline,
`:N` and counted `G`. `j`/`k` treat a closed fold as one line. A `yy` or a
selection over a closed fold yanks its hidden text too.

Closed folds are saved per document with the reading position.

**Layout.** `LayoutOptions` gains `folds: HashSet<usize>` (element indices of
closed headings). The builder lays out hidden elements as usual so their
blocks keep the same indices and text (search, marks and `TextPos` stay
valid), then drops their lines: a hidden block has an empty line range at the
start of the closed heading and `hidden = true`. Hidden figures and headings
are left out of `figures` and `headings`. `DocLayout.sections` lists every
heading's section (element, level, end element, heading block) whatever the
folds. `screen_pos` of a hidden position is the closed heading's first text
cell.

**Reader.** `ReaderState.folds: BTreeSet<usize>` holds closed headings. A fold
command or an auto-open sets `refold`; the app then rebuilds the layout and
calls `refolded(old, new)`, which keeps the cursor's row and, after an
auto-open, moves to the position that caused it.

## Jump labels

`s` starts a label jump (flash.nvim style). Type one or more characters: every
visible match gets a one-letter label drawn over the character after it, the
nearest to the cursor first. Typing a label jumps there; typing more
characters narrows the matches. Labels never use a letter that would continue
a match, so typing on is never mistaken for a label. `Enter` jumps to the
nearest match, `Backspace` deletes a character, `Esc` cancels. Smartcase as in
search.

`S` labels the start of every visible block (paragraph, heading, list item,
table row, figure) at once; one key jumps there.

Labels come from `asdfghjklqwertyuiopzxcvbnm`, then the same letters in upper
case. A jump is recorded in the jump list. In visual mode `s`/`S` move the
cursor and keep the selection. The status badge reads `JUMP`.

## Which-key

When the parser waits for the next key of a sequence and no key comes for
`which_key_delay` ms (default 400), a panel opens above the status line listing
each possible next key and what it does, in columns. Pressing a key completes
the sequence as usual and closes the panel.

| Prefix | Panel |
|---|---|
| `g` `z` `Z` `[` `]` | That prefix's commands |
| `y` | Yank targets: `y` line, motions, `i`/`a` objects |
| `i` `a` (after `y` or in visual mode) | Text objects |
| `m` | The marks already set, with their line, plus "a-z: set a mark" |
| `'` `` ` `` | The marks set, with their line text, and `'`/`` ` `` for the last jump |

No panel after a count or after `f`/`t` (any character follows).
Config: `[display] which_key = true`, `which_key_delay = 400`.

## Command line

`:` opens a command line on the message row with the same editing keys as the
search prompt, its own history (`Up`/`Down`, saved per document) and `Tab`
completion of command and option names.

| Command | Effect |
|---|---|
| `:q` `:q!` `:qa` `:x` `:wq` `:quit` | Quit |
| `:{N}` `:$` | Go to line N (the status line's count) or the last line |
| `:noh[lsearch]` | Hide search highlights |
| `:set opt`, `:set noopt`, `:set opt!`, `:set opt=val`, `:set opt?`, `:set` | Options for this session |
| `:marks` | List marks in a panel |
| `:delm[arks] {marks}`, `:delm!` | Delete marks |
| `:foldc[lose][!]`, `:foldo[pen][!]` | `zc`/`zo`; with `!` every level (`zC`/`zO`) |
| `:w[rite][!] file` | Export the document: `.md`, `.txt`, `.json`, `.csv`, `.ansi` by extension; `!` overwrites |
| `:%y[ank]` / `:y[ank]` | Copy the document / the cursor line |
| `:outline` `:toc`, `:h[elp]` | Outline, help |

Options (long and short names): `scrolloff`/`so` (number), `smoothscroll`/`sms`
(bool), `textwidth`/`tw` (number, the `max_width` cap; 0 = full width),
`images` (bool), `color` (bool), `whichkey`/`wk` (bool), `foldlevel`/`fdl`
(number: headings deeper than this start closed).

Errors use vim's numbers: `E492: Not an editor command: x`, `E518: Unknown
option: x`, `E521: Number required after =: so=x`, `E474: Invalid argument`,
`E13: File exists (add ! to override)`, `E212: Can't open file for writing`,
`E490: No fold found`, `E283: No marks matching "x"`.

## Panels

Which-key, `:marks` and `:set` share one panel widget: a bordered box above the
status line, as wide as the window, with `key  description` entries in
columns. The `:marks` and `:set` panels close on the next key, which is
otherwise ignored.

## Architecture

| Unit | Change |
|---|---|
| `vim/mod.rs` | `Command::Fold(Fold)`, `Command::Label { structural }`, `Command::CommandLine`; `zj`/`zk` map to section motions |
| `vim/parser.rs` | New keys; `pending_kind()` tells which-key what is pending |
| `vim/hints.rs` | Which-key tables, tested against the parser |
| `vim/ex.rs` | `parse(&str) -> Result<Ex, String>` and `complete`; pure |
| `vim/line_edit.rs` | Shared line editing for the search prompt and the command line |
| `layout` | Folds in `LayoutOptions`, `sections`, hidden blocks, the fold suffix |
| `reader/fold.rs` | Fold operations on the closed set |
| `reader/labels.rs` | Label targets and keys |
| `reader/view.rs` | `Mode::Label`, fold commands, auto-open, `refolded` |
| `widgets/reader_view.rs` | Draw labels |
| `widgets/panel.rs` | The panel |
| `ui` | Command line, which-key timer, `:set`, `:w`, relayout on fold change |
| `state.rs` | `folds`, `command_history` |
| `config.rs` | `which_key`, `which_key_delay` |

## Testing

Unit tests for fold layout (hidden blocks, suffix count, nested folds, search
over hidden text), fold operations and auto-open, label assignment (exclusion,
ordering, narrowing, structural), the parser's new keys, hint tables against
the parser, ex parsing and completion, and line editing. Panel and label
drawing are tested on a `Buffer`. The whole viewer is driven in a pty harness
on the fixtures and a real manuscript.
