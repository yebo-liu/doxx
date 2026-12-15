# Citations (part 5 of 5)

Part 3 reads EndNote, Zotero and CSL citation fields into `Citation`
records with their works (`CitedItem`); part 4 lists them in the sidebar,
jumps between them (`]r` `[r`) and shows their full references in `K`.
Part 5 makes a citation lead somewhere.

## Keys

| Key | Effect |
|-----|--------|
| `gd` | On a citation: jump to the first cited work's entry in the reference list. On a note reference: jump to the note in the "Footnotes"/"Endnotes" section. `Ctrl-o` comes back. |
| `gz` | Show the cited work in Zotero. With several works, open the `K` popup to choose. |
| `gx` | Open the link or the work's DOI/URL. With several works that have one, open the popup to choose. |
| `K` on a citation | Lists the works; with several, `j`/`k` move a `▸` marker. `Enter` (or `o`/`x`) opens the DOI/URL, `z` shows the work in Zotero, `d` jumps to its reference-list entry, `y` copies the formatted reference. Other keys scroll or close as before. |

## Reference-list entries

`reader::review::bibliography_entry(doc, layout, item)`:

1. The candidate blocks are those inside a bibliography field (EndNote
   `EN.REFLIST`, Zotero `ZOTERO_BIBL`): citation anchors whose citation
   has `bibliography = true`. Without such a field, the blocks under a
   heading named like a reference list ("References", "Bibliography",
   "Literature cited", "Works cited").
2. A block must contain the first author's family name (text before the
   first comma). Score: 10 for the name, 5 for the year, 1 per shared title
   word longer than three letters. With no author, more than half of the
   title words must match.
3. The best score wins; ties go to the first block.

`note_entry` finds the block that starts with the note's superscript
number after the last heading titled "Footnotes" or "Endnotes"; `with_notes`
writes those sections.

## Zotero

`src/zotero.rs` talks to the Zotero running on this computer
(`127.0.0.1:23119`, Zotero 7+, with "Allow other applications on this
computer to communicate with Zotero" on). Plain HTTP/1.0 over `TcpStream`,
no new dependency; a 500 ms connect timeout and a 5 s read timeout.

- A Zotero citation stores its item URI
  (`http://zotero.org/users/…/items/KEY`, `…/groups/ID/items/KEY`). If the
  local library has that key, open `zotero://select/library/items/KEY`
  (or `zotero://select/groups/ID/items/KEY`).
- Otherwise (EndNote citations, or a document written in another
  library), search `/api/users/0/items/top?q=<title>&qmode=titleCreatorYear`
  and take the result with the same DOI, else the same title (letters and
  digits compared), else a title that contains the other (20+ letters) with
  the same year.
- Messages: "Showing in Zotero: …", "Not in your Zotero library: …",
  "Zotero is not answering (is it running, with its local API on?)".

The `zotero://` URL goes to the system opener (`open`, `xdg-open`,
`start`), or `DOXX_OPENER` when set.

## Also

- EndNote keeps database links (`<Go to ISI>://…`) among a record's URLs;
  only `http(s)://` URLs are kept.
- Help (`F1`) and which-key list `gd` and `gz`.

## Testing

Unit tests: entry matching in a bibliography field and under a heading, note
entries, URI → select URL, DOI/title/prefixed-title matching, HTTP response
parsing (plain and chunked), query encoding, EndNote URL filtering, key
parsing. Manual: the EndNote and Zotero manuscripts in a pty, with
`DOXX_OPENER` recording what would open.
