# Citations Implementation Plan

**Goal:** Citations lead somewhere: `gd` to the reference list or note, `gz` to Zotero, `gx` and `K` to choose among several works.

**Architecture:** Two new keys pass through the reader as `Outcome::App`. Lookup of reference-list and note entries lives in `reader::review` (lib, tested on built layouts). The Zotero client is a small lib module over `TcpStream`. The citation popup keeps its works and a selection.

**Tech stack:** Rust, ratatui, serde_json; no new dependencies.

---

### Task 1: Keys
- `vim/mod.rs`: `Command::GotoTarget`, `Command::OpenInZotero`.
- `vim/parser.rs`: `gd`, `gz`; test in `review_keys`.
- `vim/hints.rs`: `g` table entries.
- `reader/view.rs`: both return `Outcome::App`.

### Task 2: Entry lookup
- `reader/review.rs`: `bibliography_entry`, `note_entry`; tests
  `finds_the_entry_in_a_bibliography_field`,
  `falls_back_to_a_references_heading`, `note_entries_in_their_section`.

### Task 3: Zotero client
- `src/zotero.rs` (lib and bin): `select_url_from_uri`, `find`,
  `best_match`, HTTP `get` and `parse_response`; tests for each.

### Task 4: Popup and app wiring
- `ui/review.rs`: `Popup` gains `works`, `work_lines`, `selected`, `view`;
  `popup_key` handles `j`/`k`/`Enter`/`z`/`d`/`y` when works are listed;
  `App::goto_target`, `open_in_zotero`, `zotero_open`, `open_work`,
  `goto_reference`; `gx` opens the chooser for several works.
- `ui/draw.rs`: help lines.

### Task 5: EndNote URLs
- `document/parsing/citations.rs`: keep only `http(s)://` URLs; the
  EndNote test record gains a `<Go to ISI>` URL.

### Task 6: Verify and ship
- `cargo fmt`, clippy `-D warnings`, `cargo test`.
- pty: Zotero manuscript (`]r K z`, `gd`, `K j d`, `gz` on two works),
  EndNote manuscript (`gd`, `K j z` finds the work by DOI).
- README, CHANGELOG, FORK.md; `./scripts/check.sh`; merge into `yebo`.
