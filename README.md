# doxx

[![License: MIT](https://img.shields.io/badge/License-MIT-%232196F3.svg?style=for-the-badge)](https://opensource.org/licenses/MIT)
[![Rust](https://img.shields.io/badge/rust-1.88%2B-%23D34516.svg?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Fork of bgreenwell/doxx](https://img.shields.io/badge/fork%20of-bgreenwell%2Fdoxx-%232B579A?style=for-the-badge)](https://github.com/bgreenwell/doxx)

> **For people who want to read Word documents in the terminal.**

Vim and Zotero for `.docx`: folds, jumps, marks and a `Space` menu, with tracked changes, comments and citations that lead to your reference list and your Zotero library.

This is a fork of [bgreenwell/doxx](https://github.com/bgreenwell/doxx), the terminal viewer for Word documents. Upstream doxx shows a document; this fork makes it a place to *read* one, the way you read code in Vim. It was built for reading and reviewing scientific manuscripts, but it works for any Word file.

<div align="center">
  <img src="assets/fork-review.png" alt="A manuscript in Markup view: tracked insertions and deletions, a highlighted comment, citations, and the review sidebar listing comments" width="860">
  <br><em>A manuscript in Markup view: tracked changes, citations and a commented citation, with the review sidebar (<code>R</code>) following the cursor</em>
</div>

## What this fork adds

| | |
|---|---|
| **A reader that moves like Vim** | A cursor, motions with counts (`w` `}` `5j` `50%`), search, marks, a jump list (`Ctrl-o`), visual selection and yank, text objects (`yap`), folds (`zc` `zM` `zR`), jump labels (`s`, `S`), a `:` command line and a which-key panel. The reading position is remembered per document. |
| **A `Space` menu with LazyVim's keys** | Press `Space` and a panel lists what follows. Where LazyVim has a key for the same job, doxx uses it: `Space e` and `Space c s` the outline, `Space x x` the review list, `Space s s` headings, `Space /` grep, `Space s w` the word under the cursor, `Space s R` the last list again, `Space u w` text width, `Space f o` open in Word, `gr` references. |
| **Lists you can type into** | Headings, figures, tables, equations, citations, comments, notes, links, marks, jumps and grep results open in a list along the bottom of the screen, like LazyVim's pickers. Typing filters, the document previews the entry, `Enter` goes there; `Esc` stops typing so `j`/`k` move, and a second `Esc` takes you back. |
| **Figures, tables and equations as places** | `]f` `[f`, `]t` `[t`, `]e` `[e` move between them. In a manuscript whose figures sit in separate files, `]f` stops at the captions instead. |
| **Review** | Tracked changes in Markup, Final or Original (`Space r r`), comments with replies, footnotes and endnotes, and a sidebar that follows the cursor (`R`). `]c` `]a` `]n` move between changes, comments and notes; `K` shows who changed what and when. |
| **Citations that resolve** | EndNote, Zotero and Mendeley citations are read from the document. `K` lists the full references, `gd` jumps to the entry in the reference list, `gr` lists everywhere the work is cited, `gx` opens the DOI, and `gz` shows the work in your Zotero library. |
| **Citations typed as text** | In a manuscript whose citation fields were flattened to text, `(Smith et al., 2020)` is still linked to its reference-list entry, and a work missing from the list is flagged (`Space z m` lists them all). |
| **Manuscripts as they are** | Headings in custom styles based on Word's Heading styles, figure captions listed at the end, captions with or without a full stop, tables split across pages, and old `.doc` files. |

Everything upstream doxx does still works: formatting, tables, equations as LaTeX, terminal images, colours, and export to Markdown, text, CSV, JSON and ANSI.

## Screenshots

<div align="center">
  <table>
    <tr>
      <td align="center" width="50%">
        <img src="assets/fork-leader.png" alt="The Space menu listing commands and groups">
        <br><em><code>Space</code>: the leader menu, with groups for lists, Zotero, review and toggles</em>
      </td>
      <td align="center" width="50%">
        <img src="assets/fork-citation.png" alt="The K popup on a citation of two works, listing their full references">
        <br><em><code>K</code> on a citation: the full references; <code>z</code> shows the work in Zotero</em>
      </td>
    </tr>
    <tr>
      <td align="center" width="50%">
        <img src="assets/fork-picker.png" alt="The citation list along the bottom of the screen, filtered by typing">
        <br><em><code>Space s c</code>: every citation, filtered as you type</em>
      </td>
      <td align="center" width="50%">
        <img src="assets/fork-grep.png" alt="Grep across the document with the matches highlighted">
        <br><em><code>Space /</code>: grep the text; the document follows the selection</em>
      </td>
    </tr>
    <tr>
      <td align="center" width="50%">
        <img src="assets/fork-figure.png" alt="A figure drawn in the terminal above its caption">
        <br><em><code>Space s f</code>, <code>]f</code>: figures, drawn in the terminal with <code>--images</code></em>
      </td>
      <td align="center" width="50%">
        <img src="assets/fork-folds.png" alt="Sections folded to their headings, with line counts">
        <br><em><code>zM</code>: fold every section to its heading</em>
      </td>
    </tr>
    <tr>
      <td align="center" colspan="2">
        <img src="assets/fork-help.png" alt="The cheat sheet of every key" width="50%">
        <br><em><code>?</code>: every key on one page</em>
      </td>
    </tr>
  </table>
</div>

The screenshots show [`assets/demo-manuscript.docx`](assets/demo-manuscript.docx), an invented manuscript made by [`scripts/make_demo_docx.py`](scripts/make_demo_docx.py). [`scripts/screenshot.py`](scripts/screenshot.py) drives doxx in a pseudo-terminal and renders the screen.

## Install

This fork is not on crates.io or in package managers; those install upstream doxx, without the features above. Build it with Cargo (Rust 1.88 or later):

```bash
cargo install --git https://github.com/yebo-liu/doxx --branch yebo --locked
```

or from a clone:

```bash
git clone -b yebo https://github.com/yebo-liu/doxx.git
cd doxx
cargo install --path . --locked
```

On Linux you also need `libxcb` (clipboard). Optional extras:

- [Zotero](https://www.zotero.org) 7 or later, for `gz` (see [Citations](#citations)).
- [LibreOffice](https://www.libreoffice.org), to read `.doc` files with their tables and pictures (`brew install --cask libreoffice`).

## Quick start

```bash
doxx manuscript.docx
```

| Try | What happens |
|-----|--------------|
| `Space` | The leader menu. Wait a moment and it lists every command. |
| `Space Space` | Pick a heading by typing part of it. |
| `]r`, then `K` | Next citation, and its full references. `gd` jumps to the reference list, `Ctrl-o` comes back. |
| `]c`, `]a` | Next tracked change, next comment. `R` or `Space x x` opens the sidebar of all of them. |
| `gr` | On a citation or a reference-list entry: every place the work is cited. |
| `Space r r` | Markup → Final → Original. |
| `]f`, `Space s f` | Next figure; all figures in a list. |
| `zM`, `zo` | Fold every section to its heading; open the one under the cursor. |
| `/word`, `n` | Search, next match. `Space /` lists every match. |
| `?` | Every key on one page. |
| `q` | Quit. Next time the document opens where you left it. |

## Reading like Vim

With the `vim` preset (the default) doxx shows a cursor and reads like vim in normal mode. Most keys take a count (`5j`, `3}`, `2n`). Press `?` (or `F1`) for a cheat sheet of every key.

| Keys | Action |
|------|--------|
| `h` `j` `k` `l`, arrows | Move the cursor (a figure is one stop) |
| `w` `b` `e` `ge`, `W` `B` `E` `gE` | Words |
| `0` `^` `$` | Line start, first character, line end |
| `f` `F` `t` `T` + char, `;` `,` | Find a character on the line, repeat |
| `(` `)` / `{` `}` | Previous / next sentence, paragraph |
| `[[` `]]` | Previous / next heading |
| `]f` `[f`, `]t` `[t`, `]e` `[e`, `]u` `[u` | Next / previous figure, table, display equation, link (`3]f` skips three). Without pictures in the file, `]f` stops at figure captions |
| `gg` `G`, `42G`, `50%` | Start, end, line 42, halfway |
| `H` `M` `L` | Top, middle, bottom of the window |
| `Ctrl-e` `Ctrl-y` | Scroll one line |
| `d` `u`, `Ctrl-d` `Ctrl-u` | Half page down / up |
| `Ctrl-f` `PageDown`, `Ctrl-b` `PageUp` | Page down / up |
| `zz` `zt` `zb` | Put the cursor line in the middle, at the top, at the bottom |
| `/` | Search (smartcase; `Up`/`Down` recall earlier searches; `N` goes backward) |
| `n` `N`, `*` `#` | Next / previous match, search for the word under the cursor |
| `Esc` | Hide search highlights, leave visual mode |
| `m{a-z}`, `'{a-z}`, `` `{a-z} `` | Set a mark, jump to its line, jump to its exact place |
| `''`, `Ctrl-o` `Ctrl-i` | Back to the last jump, older / newer jumps |
| `v` `V`, `o` | Select characters / lines, go to the other end |
| `y` | Yank the selection; `yy` a line; `y` + motion (`yw`, `y}`); `yiw` `yap` `yis` objects |
| `s` + characters, then a label | Jump to any visible match: each gets a one-letter label (`Enter` takes the nearest) |
| `S`, then a label | Jump to any visible paragraph, heading, list item or table row |
| `zc` `zo` `za` | Close, open, toggle the section under the cursor (`zC` `zO` `zA`: with every section inside it) |
| `zM` `zR`, `zm` `zr` | Close / open all sections, one heading level more / less |
| `zj` `zk` | Next / previous section |
| `o` | Outline (`j`/`k` and `Enter` to jump, `o` or `Esc` to close) |
| `:` | Command line (below) |
| `Space` | Leader menu (below) |
| `?` `F1` | Cheat sheet (`j`/`k` scroll it on a short screen) |
| `q` | Quit |

Yanked text goes to the system clipboard, or through the terminal (OSC 52) over SSH. The mouse wheel scrolls, a click places the cursor and a drag selects. A closed section shows its heading and `⋯ N lines`; searching, jumping to a mark or choosing a heading opens the sections it lands in. After a prefix key such as `Space`, `g`, `z`, `[`, `m`, `'` or `y`, a short pause lists what can follow.

### The `Space` menu

`Space` opens a menu in the style of LazyVim. `Space` no longer pages down in the `vim` preset (`Ctrl-f`, `PageDown` and `Ctrl-d` do).

| Keys | Action |
|------|--------|
| `Space Space`, `Space s s` | Find a heading |
| `Space /`, `Space s g`, `Space s b` | Grep the text: the list shows matching paragraphs with the matches highlighted; `Enter` goes to the match (`/` is still plain search) |
| `Space e`, `Space c s`, `Space o` | Outline |
| `Space x x` | Review sidebar (as Trouble's list) |
| `Space :`, `Space ?` | Command line, cheat sheet |
| `Space s` + key | Lists: `s` headings, `f` figures, `t` tables, `e` equations, `c` citations, `a` comments, `n` notes, `l` links, `g` or `b` grep, `w` grep the word under the cursor, `m` marks, `j` jumps, `R` the last list again, `k` or `h` keys |
| `Space z` + key | Citations and Zotero: `z` show the cited work in Zotero (`gz`), `o` open the DOI or link (`gx`), `d` reference-list entry (`gd`), `r` everywhere the work is cited (`gr`), `k` full references (`K`), `y` copy the references, `c` all citations, `m` citations missing from the reference list |
| `Space r` + key | Review: `r` cycle Markup, Final, Original; `m` `f` `o` choose one; `s` sidebar; `c` `a` `n` sidebar on changes, comments, notes |
| `Space f` + key | File: `o` open the document in Word (the system's app for it), `s` save a copy: fills in `:w <name>.md`; change the extension to `.txt`, `.json`, `.csv` or `.ansi` for other formats |
| `Space u` + key | Toggles: `w` or `z` text width (full or capped), `c` colour, `b` light or dark background, `l` line numbers, `L` relative line numbers, `i` pictures, `h` search highlights, `r` clear them, `S` smooth scrolling, `k` which-key panel |
| `Space y` + key | Yank: `y` line, `p` paragraph, `r` the citation's references, `d` whole document |
| `Space w` + key | Windows: `w` other, `h` text, `l` sidebar, `p` previous, `d` close the sidebar |
| `Space q q` | Quit |

#### If you use LazyVim

The keys below do in doxx what they do in LazyVim, or the nearest thing a reader has. Keys LazyVim does not use (`Space z`, `Space r`, `Space y`, `]f`, `]t`) hold what is particular to documents.

| LazyVim | In LazyVim | In doxx |
|---------|------------|---------|
| `Space Space`, `Space s s` | Find files, symbols | Headings |
| `Space /`, `Space s g`, `Space s b` | Grep, buffer lines | Grep the document |
| `Space s w`, `Space s R` | Grep word, resume | The same |
| `Space s m`, `Space s j`, `Space s k` | Marks, jumps, keymaps | The same |
| `Space e`, `Space c s` | Explorer, outline | Outline |
| `Space x x` | Trouble: the list of problems | Review sidebar: comments, changes, notes |
| `Space u w`, `Space u z` | Wrap, zen mode | Text width |
| `Space u S`, `Space u r` | Smooth scroll, clear highlights | The same |
| `Space u l`, `Space u L`, `Space u b` | Line numbers, relative numbers, dark background | The same |
| `Space w d`, `Ctrl-w c`, `Ctrl-h` `Ctrl-l` | Close a window, move between windows | Close the sidebar, move between text and sidebar |
| `Space f o` | Open the file in its app (your config) | Open the document in Word |
| `Space q q`, `Space ?` | Quit, keys | The same |
| `K`, `gd`, `gr`, `gx` | Hover, definition, references, open | Details, reference-list entry, where the work is cited, open the DOI |
| `s`, `S` | Flash jump, Flash Treesitter | Jump labels on matches, on blocks |
| `]h` `[h`, `]c` `[c` | Next / previous hunk, diff change | Next / previous tracked change |
| `Esc`, then `j` `k` in a picker | Leave insert mode, move | The same |

Moving from `Ctrl-h` and `Ctrl-l` to another kitty window (smart-splits) happens in kitty before doxx sees the keys; `Ctrl-w h` and `Ctrl-w l` always reach doxx.

### Lists

The lists (`Space Space`, `Space /`, `Space s …`, `Space z c`, `Space z m`, `gr`) open along the bottom of the screen on the entry nearest the cursor. As in LazyVim's pickers you start out typing; `Esc` stops typing.

| Keys | Action |
|------|--------|
| Typing | Filter: every word must match, in any case; matches are highlighted |
| `Backspace`, `Ctrl-w` | Delete a character, a word |
| `Up` `Down`, `Ctrl-n` `Ctrl-p`, `Ctrl-j` `Ctrl-k`, `Tab` `Shift-Tab` | Move; the document above shows the selected entry |
| `Ctrl-d` `Ctrl-u`, `PageDown` `PageUp` | Half a page, a page |
| `Enter` | Go there (`Ctrl-o` comes back) |
| `Esc` | Stop typing: then `j` `k` move, `gg` `G` go to the first and last entry, `i` or `/` type again |
| `Esc` again, `q` (not typing), `Ctrl-c` | Close and return to where you were, with sections folded as before |

### Command line

`:` takes vim's commands where they make sense for reading; `Tab` completes and `Up`/`Down` recall earlier commands.

| Command | Effect |
|---------|--------|
| `:42`, `:$` | Go to line 42, to the last line |
| `:noh` | Hide search highlights |
| `:set so=3`, `:set tw=80`, `:set nu`, `:set rnu`, `:set color!`, `:set so?`, `:set` | Change, toggle or show an option for this session: `scrolloff`, `textwidth` (the column cap, 0 = full width), `number`, `relativenumber`, `smoothscroll`, `images`, `color`, `background`, `whichkey`, `foldlevel`, `review` (`:set rv=final`) |
| `:marks`, `:delm a`, `:delm!` | List marks, delete marks |
| `:foldclose`, `:foldopen` (`!` for every level) | Like `zc` / `zo` |
| `:w notes.md` | Export the document (final text): `.md`, `.txt`, `.json`, `.csv` or `.ansi` by extension (`:w!` overwrites) |
| `:%y`, `:y` | Copy the document, copy the cursor line |
| `:toc`, `:help`, `:q` | Outline, help, quit |

## Review

Documents with tracked changes open in Markup: insertions green and underlined, deletions red and struck through, commented text on a yellow background, citations cyan and links blue. The status bar shows the mode. Colour is on unless `NO_COLOR` is set or the config says `color = false`; `Space u c` or `:set color!` switches it.

doxx asks the terminal whether its background is light or dark and picks the fills behind text (status bar, selected entries, search matches, comments) to suit. Set `background = "light"` or `"dark"` in the config, or `:set background=light` / `Space u b` in a session, if it guesses wrong.

| Keys | Action |
|------|--------|
| `Space r r` | Markup (both sides) → Final → Original (`Space r m`, `f`, `o` choose one) |
| `]c` `[c` (or `]h` `[h`), `]a` `[a`, `]n` `[n` | Next / previous tracked change, comment, note reference |
| `K` | Details of what is under the cursor: the comment thread, the change's author and date, the note, the link |
| `R`, `Space x x` | Review sidebar: comments, changes, citations and notes, following the cursor. `Ctrl-w w` (or `Ctrl-l`) focuses it; then `j`/`k`, `Enter`, `h`/`l` for tabs, `K`, `Esc`; `Ctrl-w c` closes it |

Footnotes and endnotes appear as superscript numbers and are listed at the end of the document; `gd` on a note number jumps to the note.

## Citations

EndNote, Zotero and Mendeley (CSL) citations are read from the document's fields.

| Keys | Action |
|------|--------|
| `]r` `[r` | Next / previous citation |
| `K` | The full references. With several works, `j`/`k` choose one, `Enter` opens its DOI, `z` shows it in Zotero, `d` jumps to its reference-list entry, `y` copies the reference |
| `gd` | The citation's entry in the reference list (`Ctrl-o` back) |
| `gr` | Every place the work is cited, from a citation or from its reference-list entry (with several works, any of them) |
| `gx` | Open the cited work's DOI or link in the browser |
| `gz` | Show the cited work in Zotero |
| `Space z m` | Citations whose work is missing from the reference list |

`gz` uses the Zotero running on your computer: Zotero 7 or later, with *Settings → Advanced → Allow other applications on this computer to communicate with Zotero* switched on. Zotero citations open their own item; EndNote citations are looked up in your library by DOI, title, or first author and year. Nothing leaves your computer.

Citations typed as text work too. When the document has a reference list under a heading such as "References", `(Smith et al., 2020; Jones and Lee, 2019a)` and `Smith et al. (2020)` are linked to its entries. A work the list lacks is shown as "not found in the reference list", which makes missing and mistyped references easy to find.

## Older `.doc` files

Word 97-2003 `.doc` files are converted to `.docx` in a temporary folder, which is removed afterwards. doxx uses [LibreOffice](https://www.libreoffice.org) when it is installed, which keeps tables, pictures, comments, tracked changes and notes; set `DOXX_SOFFICE` if `soffice` is somewhere unusual. Without it, macOS's built-in `textutil` is used, which keeps only the text, headings, lists and formatting, and doxx says so. A `.docx` renamed `.doc` is read directly.

## Configuration

Nothing is required: doxx works out of the box with the `vim` preset. A config file switches presets, remaps keys and tunes the reader.

| Platform | Path |
|----------|------|
| macOS | `~/Library/Application Support/doxx/config.toml` |
| Linux | `~/.config/doxx/config.toml` (or `$XDG_CONFIG_HOME/doxx/config.toml`) |
| Windows | `%APPDATA%\doxx\config.toml` |

`doxx config init` writes a default file and prints its path.

```toml
[keymap]
preset = "vim"          # "vim", "default" or "less"

[display]
max_width = 100         # cap the text column and centre it (0 = full width)
images = true           # show figures without passing --images
scrolloff = 5           # lines kept visible above and below the cursor
smooth_scroll = true    # animate page moves (about 100 ms; any key finishes it)
restore_position = true # reopen each document where you left it
which_key = true        # after a prefix key (Space, g, z, [, ', y...), list what can follow
which_key_delay = 400   # milliseconds before that list opens
review = "markup"       # tracked changes at start: "markup", "final" or "original"
color = true            # colour markup, citations, links and headings (default true)
background = "auto"     # "auto" asks the terminal; "light" or "dark" to choose
number = false          # line numbers beside the text (:set number, Space u l)
relative_number = false # numbers counted from the cursor (:set relativenumber, Space u L)
```

doxx remembers, per document, the cursor position, the marks `a`-`z`, closed folds, and recent searches and commands.

<details>
<summary><b>Custom key bindings</b></summary>

Add a `[keymap.custom]` table to override or add bindings on top of the active preset:

```toml
[keymap.custom]
n = "scroll_up"
m = "scroll_down"
```

Each entry maps a **key string** to an **action name**. A custom binding always wins over the preset. With the `vim` preset it applies when no key sequence is pending, so `x = "quit"` makes `x` quit while `gx` still waits for its second key.

- Key strings: a character (`"n"`, `"/"`), a modifier combo (`"ctrl-d"`, `"shift-h"`), or a named key (`"enter"`, `"esc"`, `"backspace"`, `"tab"`, `"up"`, `"down"`, `"left"`, `"right"`, `"pageup"`, `"pagedown"`, `"home"`, `"end"`, `"f1"`, `"f2"`, `"space"`).
- Actions: `scroll_up`, `scroll_down`, `page_up`, `page_down`, `half_page_up`, `half_page_down`, `goto_start`, `goto_end`, `toggle_outline`, `search`, `search_next`, `search_previous`, `toggle_search_state`, `toggle_help`, `copy`, `outline_select`, `escape`, `search_delete_char`, `search_submit`.

A key or action that can't be parsed is skipped with a warning on stderr (`doxx file.docx 2>/tmp/doxx-config-errors.log` to see it). `doxx config set keymap.preset vim` and `doxx config get keymap.preset` manage the preset from the shell.

</details>

<details>
<summary><b>The <code>default</code> and <code>less</code> presets</b></summary>

For single-key reading without a cursor, run `doxx config set keymap.preset default` (or `less`).

| Key | `default` | `less` changes |
|-----|-----------|----------------|
| `↑`/`k`, `↓`/`j` | Scroll up / down | |
| `PageUp` / `PageDown` | Page up / down | also `b` / `Space` |
| `Home` / `End` | Start / end | also `g` / `G` |
| `u`, `d` | | Half page up / down (also `Ctrl-u` / `Ctrl-d`) |
| `o` | Outline | |
| `s` | Search | `/` |
| `S` | Toggle search highlighting | |
| `n` / `p` | Next / previous match | `n` / `N` |
| `c`, `F2` | Copy the view, copy search results with context | |
| `h` / `F1` | Help | |
| `q` | Quit | |

</details>

## Command-line options

```bash
doxx [OPTIONS] <FILE>
```

| Option | Description |
|--------|-------------|
| `-o, --outline` | Start in the outline |
| `-p, --page <PAGE>` | Start at a page |
| `-s, --search <TERM>` | Search and highlight a term at start |
| `-r, --restore-position` | Reopen at the last position even if `restore_position = false` |
| `--color` | Colour on, whatever the config or `NO_COLOR` says |
| `--images`, `--no-images` | Show figures inline (Kitty, iTerm2, WezTerm, Sixel, half-blocks elsewhere), or never |
| `--image-width <COLS>`, `--image-height <ROWS>`, `--image-scale <S>` | Limit or scale figures |
| `--extract-images <DIR>` | Save the document's pictures to a folder |
| `--export <FORMAT>` | Print `markdown`, `text`, `csv` (tables only), `json` or `ansi` instead of opening the viewer |
| `-w, --terminal-width <COLS>`, `--color-depth <auto\|1\|4\|8\|24>` | Width and colours for `--export ansi` |
| `--force-ui` | Open the viewer even when output is not a terminal |
| `--debug-terminal` | Print the terminal's image support and exit |

```bash
doxx report.docx --export markdown > report.md      # Markdown
doxx data.docx --export csv > tables.csv            # every table, as CSV
doxx paper.docx --export json | jq '.citations'     # citations, comments, changes and notes, as data
doxx paper.docx --export ansi | less -R             # coloured text in a pager
```

## Known limitations

- Display equations may not sit exactly where Word puts them, because of the docx-rs parser underneath. Equations inside table cells come out of their cells, often at the end of the document.
- Pictures inside table cells are not shown.
- Captions numbered by Word list numbering, and captions not in English, are not found by `]f` and `]t`.
- The AGU template's caption style carries an outline level, so its captions appear as headings.

## Development

```bash
cargo build --release
cargo test
./scripts/check.sh            # fmt, clippy, tests, release build
cargo run -- tests/fixtures/comprehensive.docx
```

[`FORK.md`](FORK.md) lists this fork's changes against upstream and how it is kept in step.

## Credits

doxx was created by [@bgreenwell](https://github.com/bgreenwell) ([bgreenwell/doxx](https://github.com/bgreenwell/doxx)), inspired by Charm's [Glow](https://github.com/charmbracelet/glow). This fork builds on it with [ratatui](https://ratatui.rs), [docx-rs](https://crates.io/crates/docx-rs) and [ratatui-image](https://crates.io/crates/ratatui-image), and borrows its key bindings from [Vim](https://www.vim.org) and [LazyVim](https://www.lazyvim.org).

MIT License; see [LICENSE](LICENSE).
