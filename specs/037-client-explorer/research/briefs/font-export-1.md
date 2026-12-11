Slots: none.

# Brief: plan-FONT-EXPORT-1: `font export` and `font import`, rGUIFont to AngelCode BMFont and back (037 B68)

Role: implementer, plan-FONT-EXPORT-1. Backlog B68. Time box: 3.5 hours. At 3.25 hours, commit and end with a handoff.

IDA: none.

Usage: the user (2026-12-02): "We should also be able to export font files to common open formats and reimport them to the game specific format." GUI-EXPORT-RESEARCH-1 §3a (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-export-research-1/report.md`) did it in a script: 88 of 88 read and written back, 23 of 23 distinct fonts through BMFont and back byte-identical, `load-bmfont` 1.4.2 read 46 of 46 files. `gfd.py` is a reference only. rBrowserFont is FONT-EXPORT-2 (below).

## Premise check (2026-12-02)

- FONT-READ-1 (B86) hands the typed rGUIFont (header, f32 bits, descents, CHAR bit fields with `pad`) and the page paths; nothing of it is on main 1b85930.
- The page encoders are TEXTURE-IMPORT-1's (B45): branch `texture-import-1` (4c6119b: `texture --from dds|png --like`, texpresso 2.0 MIT for BC1-BC5) is **not merged** and still names `ddon_schema` (before CRATES-1); its handoff leaves the unchanged-page hash rule and `--coverage alpha` for YCCA font pages. This package needs B45 merged with both; it never adds a second encoder.
- PNG out exists on main (`texture --to png`, the YCoCg transform in `crates/ddon-cli/src/texture/format.rs`, whose comment says YCCA keeps alpha in alpha; the research measured the font pages' coverage in luma, `ddo_font_vivi` page 00 alpha min 0.906).

## Order

After FONT-READ-1 (B86) and TEXTURE-IMPORT-1 (B45). Independent of the GUI line; runs beside GUI-RESOLVE-1.

## Where you work

A new explorer worktree from main: `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/font-export-1 -b font-export-1 main`. `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/font-export-1`; scratch under `C:/ddon-dwarf-reconstructor-rust/target/scratch/font-export-1/`. The explorer's `AGENTS.md` is binding; gate `cargo xtask check` and release conformance. Never push; never write into the client folders.

## The rule (research §3a)

- BMFont text `.fnt` (and XML beside it) through `bmfont_rs` 0.4.0 (MIT OR Apache-2.0; crates.io 2026-12-02; check that it writes both forms, else write them by hand with the reason beside it): `id`=code, `x,y`=u,v, `width,height`=tw,th, `xoffset`=offset, `xadvance`=w, `page`=textureIndex, `yoffset` = round(maxAscent − (th − descent[descentIndex])) (inferred, named so in the sidecar), `base` = round(maxAscent), `lineHeight` = round(maxAscent + maxDescent).
- Pages: white glyphs, coverage in alpha (from luma), padded to the largest page with the original size in the sidecar (vivi: 512x256 and 128x128).
- `<name>.ddon.json`: version, attr, suffix, type, size, the exact f32 bits of ascent and descent, the descent table, the texture path and count, per character `descentIndex`/`isValid`/`requestLayout`/`invisible`/`pad`, each page's decode hash and original size.
- Import: characters sorted by code; an unchanged page (its PNG's pixels hash to the recorded decode) keeps its `.tex` bytes; a changed page through B45's encoder to its own format.
- Refusals, each reported by name: a negative `xoffset` (clamped, warned), a 17th descent value, kerning pairs (dropped, warned), u/v/tw/th/w past 4095, offset past 255, more than 255 pages, a page format with no encoder.

## Do

1. `font export <.gfd | entry> --out <dir>` and `font import <.fnt> --sidecar <.ddon.json> --out <.gfd>` (pages written beside), pages found through RESOLVE-1 when merged, else beside the `.gfd`.
2. Tests (rstest tables over synthetic fonts): unchanged round trip; each CHAR field at 0 and at its maximum through BMFont and back; each refusal; a new glyph inserted in code order; a new descent value appended (the 16th accepted, the 17th refused); an unchanged page kept and a changed page re-encoded; mixed page sizes padded and restored.

## Canary and picture check

- Conformance: 88 of 88 `.gfd` unchanged imports byte-identical (23 distinct); a BMFont reader reads all 23 exports in the test (`bmfont_rs` parsing what the exporter wrote, text and XML).
- Named fonts: `ui/uGUIGaugeExp/ui/00_font/ddo_font_rodan_mini.gfd` (image font, one page), `launcher/ui/l_uGUITitle/ui/00_font/ddo_font_vivi.gfd` (81 characters, 2 pages of different sizes), `launcher/ui/l_uGUITitle/ui/00_font/ddo_font_jpn_win.gfd` (7,326 characters, 9 pages, 3 descents, non-zero offsets).
- Third-party consumer, once in the receipt (not a gate): `load-bmfont` 1.4.2 and `layout-bmfont-text` 1.3.4 (MIT) as the research ran them (`target/explorer-samples/gui-export/node-bmfont/`, `bmfont_render.js`), drawing "Dragon's Dogma Online 2.3: PRESS START" from vivi and "ドラゴンズドグマ オンライン 覚者 Arisen 123" from jpn_win, compared with `cargo xtask compare-png` (GUI-RENDER-1's, or added here if first) against `target/explorer-samples/gui-export/bmfont/ddo_font_vivi_alpha_sample.png` and `ddo_font_jpn_win_alpha_sample.png`.
- The added-glyph fixture: a glyph added to rodan_mini on a new page, written, re-read by FONT-READ-1's reader, its page loaded by `texture`.

## Files

New `crates/ddon-cli/src/font.rs`, `crates/ddon-cli/src/font/{bmfont,sidecar,pages}.rs`, the `font` subcommand line, new `crates/ddon-cli/tests/fonts.rs`, `crates/ddon-cli/tests/conformance/font_export.rs` and its `families!` line, the README's rows; `bmfont_rs` in `Cargo.toml` with its comment.

## Never

No change outside your worktree; no push; no write into the client folders. No TTF/OTF (no `.gfd` holds outlines). No second encoder beside B45's. No Python or node in a gate; no committed game file; no `unwrap`; no `#[cfg(test)]` in `src/`. No model call.

## Done

88 of 88 unchanged imports byte-identical; 23 of 23 exports read by a BMFont reader in the test; the added-glyph fixture re-reads; each refusal has its row; the receipt's third-party picture check; check and conformance green; a handoff with the tip.

---

# The second package (split): plan-FONT-EXPORT-2: rBrowserFont to BMFont and back (037 B68)

Time box: 2 hours, after FONT-READ-1 (its typed `.bft` view: pages, slot to code, the byte swap) and FONT-EXPORT-1. Export each file's glyphs as BMFont: code to Unicode through cp932 (`encoding_rs` 0.8.44, `(Apache-2.0 OR MIT) AND BSD-3-Clause`: WHATWG Shift_JIS, check its table against cp932 on the 8,057 codes and name each difference), 4-bit coverage to alpha (`× 255/15`), 30x30 glyphs from their 32x32 cells, 4 pages per file of 1024x1024; or the 4 coverage pages alone (`--pages`). Import writes the texels back byte-swapped: exact by construction, and refused when a glyph's coverage is not a multiple of 17 (not a 4-bit value). Canary: `launcher/ui/l_uGUITitle/etc/browser/fontjpn00.bft` and `fontjpn01.bft`, 8,057 glyphs, both byte-identical back; picture check: 'A' (0x41), あ (0x82A0), 欺 (0x8B5C), 治 (0x8EA1), ⅰ (0xFA40) drawn through the exported BMFont, compared with GUI-ELF-EVIDENCE-1's `bft_decode.out.txt` ASCII art.
