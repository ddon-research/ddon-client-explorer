Slots: none.

# Brief: plan-FONT-EXPORT-2: rBrowserFont (`.bft`) to AngelCode BMFont and back (037 B1999)

Role: implementer, plan-FONT-EXPORT-2. Backlog B1999 (037). Size M. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: the user (2026-12-02) asked for fonts exported to open formats and imported back. FONT-EXPORT-1 (merged 47d8151) did rGUIFont; its brief's second section (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/briefs/font-export-1.md`) queued this one. On explorer main 827796e:

- FONT-READ-1's typed view, `crates/ddon-client/src/browser_font.rs`: `BrowserFont::V20140000(BrowserFontData { texels })`, `SIDE` 1024, `PAGES` 4, `CELL` 32, `GLYPH` 30, `SLOTS_PER_FILE` 4096, `RANGES` (9 Shift-JIS ranges), `slot_codes()`, `slot_of`, `code_of`, `cell_of` (file, page, x, y), `coverage_page(page)` and its inverse `from_coverage_pages` (exact: 4-bit values, big-endian texels).
- FONT-EXPORT-1's `crates/ddon-cli/src/font.rs` (525 lines; `font export`/`font import` for `.gfd`), `font/bmfont.rs` (244, `bmfont_rs` 0.4), `font/pages.rs` (208), `font/sidecar.rs` (135), `tests/fonts.rs` (607). No `encoding_rs` in the workspace.
- The files: `rom/launcher/ui/l_uGUITitle/etc/browser/fontjpn00.bft` and `fontjpn01.bft`, 2,097,160 bytes each (version 0x20140000, `mFontSize` 2,097,152).

Measured (PREP13-037-READY, a script over the two files with the layout above; Python's `cp932`, Microsoft's table, as a stand-in for the crate's):

- 8,057 slot codes; every slot's cell has coverage (8,057 of 8,057).
- cp932 decodes 7,880 codes to one character; 177 decode to none (166 in 0x8140-0x84be, such as 0x81ad-0x81b7; 9 in 0x8740-0x879c; 2 in 0xed40-0xeefc), and their cells still hold glyphs.
- 396 characters are decoded from more than one code (794 codes: NEC row 13, NEC-selected IBM and IBM extensions, such as U+2252 from 0x81e0 and 0x8790; U+FFE2 from 0x81ca, 0xeef9 and 0xfa54); in all 396 every code's glyph texels are identical.
- The canaries' slots: 'A' 0x41 slot 32, あ 0x82a0 slot 439, 欺 0x8b5c slot 1436, 治 0x8ea1 slot 2068, ⅰ 0xfa40 slot 7669.

So a BMFont `id` per code cannot be both Unicode and unique. The draft's rule (the handoff names it): a character's `id` is its Unicode scalar from the first code in slot order that decodes to it; every other code (a duplicate or one with no character) is listed in the sidecar with its slot. Its glyph stays on its page, so the import is exact either way. No invented code points (no Private Use Area ids).

## Where you work

The font lane (FONT-EXPORT-1's worktree by reuse, or one the coordinator names); a new branch `font-export-2` from main. `CARGO_TARGET_DIR` and scratch as the coordinator names. The explorer's `AGENTS.md` is binding. Never push; never write into `D:/ddon-data-s2/client/` or `D:/DDON_02030004`.

## Do

1. **Measure first:** `encoding_rs` (latest stable 0.8.x, `(Apache-2.0 OR MIT) AND BSD-3-Clause`; check `deny.toml` allows BSD-3-Clause, else name the gap) `SHIFT_JIS.decode_without_bom_handling` on each of the 8,057 codes, against the counts above: one character, none, shared. Name each code where it differs from cp932 in the handoff. Keep the numbers in the receipt, not in a comment.
2. **Export** `font export <fontjpn00.bft> [<fontjpn01.bft>] --out <dir>` (the existing `font export` dispatches by class): one BMFont for the font, text `.fnt` and XML beside it through `font/bmfont.rs`; the file's place in the font (0 or 1) from its resource name (`RES_ID_FONTJPN00`/`01`, `sBrowser::loadFontData`), or `--file N` for another name; 4 PNG pages per file, 1024 x 1024, white with coverage × 17 in alpha (`255/15`), through `font/pages.rs`; each glyph `x,y` its cell's (`cell_of`), `width,height` 30, `xadvance` 30 (inferred, named in the sidecar); the sidecar `<name>.ddon.json` (version, file indices, each page's coverage hash, the codes with no `id` and their slots). `--pages`: the 4 coverage pages alone, no descriptor.
3. **Import** `font import <fnt> --sidecar <json> --out <dir>`: each page's alpha back to coverage (`/ 17`), refused at the first texel not a multiple of 17 (page, x, y named); `from_coverage_pages`; the `.bft` written with its version and `mFontSize`. A descriptor char whose `x,y` is not its code's cell, a code with no slot, or a page past 4 per file is refused by name.
4. **Tests** (rstest tables, synthetic fonts, `crates/ddon-cli/tests/fonts.rs` or a new `tests/browser_fonts.rs` if `fonts.rs` would pass 800 lines): unchanged round trip; coverage 0, 1 and 15; a texel not a multiple of 17 (refused); a code with a duplicate character (sidecar, not `id`); a code with no character (sidecar); file 0 alone, file 1 alone, both; a misplaced char; `--pages`; an unknown version (refused).
5. **Conformance:** both files byte-identical back; 7,880 (or step 1's count) `id`s, the rest in the sidecar, sum 8,057; `bmfont_rs` reads both exported forms.
6. **Picture check (receipt, not a gate):** 'A', あ, 欺, 治, ⅰ drawn through the exported BMFont (`load-bmfont`/`layout-bmfont-text` as FONT-EXPORT-1 ran them), compared with GUI-ELF-EVIDENCE-1's `research/scripts/gui-elf-evidence-1/bft_decode.out.txt` ASCII art.

## Files

New `crates/ddon-cli/src/font/browser.rs`; `crates/ddon-cli/src/font.rs` (dispatch by class), `font/bmfont.rs` and `font/sidecar.rs` (extended, not copied); tests as above; `crates/ddon-cli/tests/conformance/gui.rs` or a new `conformance/font_export.rs` row; workspace and `ddon-cli` `Cargo.toml` (`encoding_rs` with its licence comment); the README row. Overlap: none with TEXTURE-RESOLVE-1, MATERIAL-BLEND-1, LAYOUT-GROUP-1 or TABLES-REST-1 (`Cargo.lock` merges by regeneration).

## Never

No second BMFont writer or PNG encoder beside FONT-EXPORT-1's; no code point invented; no Python or node in a gate; no committed game file; no `unwrap`; no `#[cfg(test)]` in `src/`.

## Done

`fontjpn00.bft` and `fontjpn01.bft` exported and imported byte-identical; the `id` and sidecar counts summing to 8,057; each refusal with its row; the encoding comparison and the picture check in the receipt; check and conformance green; a handoff with the tip.
