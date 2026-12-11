Slots: none.

# Brief: plan-FONT-READ-1: rGUIFont (`.gfd`) and rBrowserFont (`.bft`) read and written back (037 B86, B21)

Role: implementer, plan-FONT-READ-1. Time box: 4 hours. At 3.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: The fonts are the first step of B68 (fonts to BMFont and back) and of the GUI picture (B87-B89). GUI-EXPORT-RESEARCH-1 measured the layout and a script round trip (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-export-research-1/report.md` §3a; its `gfd.py` is a reference only, never ported line by line).

## Where you work

A new explorer worktree from main (f121e24 or later): `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/font-read-1 -b font-read-1 main`. Build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/font-read-1` in every cargo and xtask call (never a target/ on D); scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/font-read-1/`. Work only in your worktree, with absolute paths; never push; never write into the client folders.

The explorer's `AGENTS.md` is binding (Architecture, Rust, Writing, Tests, Coverage, Evidence, Never). Its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build, `cargo test --release --locked -p ddon-cli --test conformance`). After CRATES-1 the domain crate is `ddon-client` (`crates/ddon-client/src/`), containers are `ddon_client::container`, the DTI table is `ddon_client::dti`, the file system is `ddon-client-fs`; conformance is `crates/ddon-cli/tests/conformance/*.rs` (one module per family, `families!` in `main.rs`).

How a class is added: a `#[resource(...)]` version enum over binrw records with `#[derive(FieldTable)]` (`core.rs`: `Magic`, `Version16`, `Version32`, `Word`, `Zeros`, `Bits`, `bit_field`, `RelOffset`, `Rest`, `Align`), one line in `catalog.rs`'s `resources!` table, its module line in `lib.rs`, its PS4 route (`Ps4Route::Same` when the layouts do not differ, `ViaPc(&Crossing)` through `pc32` when they do), and its conformance family. Examples to copy the shape from: `stage_adjoin.rs` (a small versioned class), `montage.rs` with `pc32/montage.rs` (a PC image crossed to the PS4), `gui_message.rs` (a pooled GUI format), `tests/conformance/stage.rs` (a family).

Facts come from the reconstruction sources' `load` and `save` (`D:/ddon-data-s2/recompilation/src`, read only), the class pages (`D:/ddon-data-s2/docs/reference/resource-classes/<category>/<class>.md`, read only) and the DWARF layouts in `C:/ddon-dwarf-reconstructor-rust/output_2026-12-01_024_merge900/` (`rg PAT output_2026-12-01_024_merge900`; a class only forward-declared there has its definition in the recompilation headers). The reconstructor harness's PC readers (`C:/ddon-dwarf-reconstructor-rust/crates/reconstructor-harness/src/pc32/`) are facts to copy, never a code dependency. A comment cites the header or function that defines a layout (`rGUIFont::load`), never the source project, a task id or a count. A part with no source stays bytes and is named; a width is never guessed from a sample. A version is data: each class's season 2 word is a variant, plus `Unknown`.

Registry lines (`lib.rs`, `catalog.rs`, `conformance/main.rs`) are append-only one-liners that other reader packages also add; the coordinator resolves those at merge. Keep every other edit inside your package's files.

## Do

1. **Measure first:** count `.gfd` (88, 23 distinct contents) and `.bft` (2) under the PC rom; `verify` reads neither today.
2. **rGUIFont** (`crates/ddon-client/src/gui_font.rs`), from `rGUIFont::load` and `save` (`XFramework/rGUIFont.cpp` 35-145):
   - `GFD\0`, version 0x10c06 (a `Version32` variant plus `Unknown`), then `attr`, `suffix`, `fontType`, `fontSize`, `textureNum`, `charNum`, `descentNum` (u32 each), `maxAscent` and `maxDescent` (f32, kept as their bits);
   - `descentNum` f32 descents, a u32 length and the texture path with its NUL;
   - `charNum` 16-byte CHAR records: `code`; `textureIndex:8 u:12 v:12`; `offset:8 tw:12 th:12`; `w:12 descentIndex:4 isValid:1 requestLayout:1 invisible:1 pad:13` (the bit order from `rGUIFont.h`'s CHAR and the load; use `Bits`/`bit_field`, keep `pad` as a field so a non-zero pad round-trips);
   - an accessor for the page paths `<path>_%02d<suffix>.tex` (format string from the load; resolving them in an archive is GUI-RESOLVE-1's).
3. **rBrowserFont** (`crates/ddon-client/src/browser_font.rs`), from `rBrowserFont::load` (`DD_ONLINE/prog/rBrowserFont.cpp` 42): version 0x20140000, `mFontSize`, then `mFontSize` bytes kept whole as a named opaque block (its layout has no source yet).
4. **PS4 route:** both are stream-serialised with no pointer: check the PS4 layout in `rGUIFont.h`/DWARF; `Ps4Route::Same` if no field changes width, otherwise name why.
5. **Class ids:** `JamCRC(name) & 0x7fffffff` (rGUIFont 0x2d462600, rBrowserFont 0x42c59a8c) through the DTI table, not a literal.
6. **Tests:** rstest tables: a full font; zero characters; each CHAR bit field at 0 and at its maximum (u, v, tw, th, w 4095; textureIndex and offset 255; descentIndex 15; the three flags; pad 0x1fff); a wrong magic and version (`Unknown`); a truncated file refused by name; a `.bft` of size 0 and of 3 bytes.

## Files

New `crates/ddon-client/src/gui_font.rs`, `browser_font.rs`, `crates/ddon-client/tests/gui_font.rs`; registry lines; a `gui` family in `crates/ddon-cli/tests/conformance/` (a new `gui.rs`, shared with GUI-READ-1: whichever lands second appends its class).

## Never

- No change outside your worktree; no push; no write into `D:/DDON_02030004` or `D:/ddon-data-s2`.
- No Python or script in the explorer: a generator is an xtask command with `--check`.
- No guessed width, no name heuristic, no `unwrap`, no `#[cfg(test)]` in `src/`, no committed game file (tests write synthetic files).
- No claim that every client file round-trips: `verify` counts the classes the schema reads; say how many classes with files are still unread beside it.
- No model call.

## Done

- `verify`: rGUIFont 88 of 88 and rBrowserFont 2 of 2 round-tripped; the case table covers every CHAR bit field at 0 and its maximum.
- `cargo xtask check` green; conformance before and after (release): every earlier count identical or higher, and each new class N of N read and written back byte for byte (PC), crossed PC to PS4 to PC where its route says so.
- `export` and `import` cover each new class (the whole-folder check does it once the class is registered).
- A handoff in your final message: the counts per class, what stays bytes with its reason, crates added (version, licence), the tip. Hand back the tip; the coordinator reviews and merges.

## Added by the coordinator (2026-12-02): the `.bft` block is decoded

GUI-ELF-EVIDENCE-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-elf-evidence-1/report.md` §5, measured on both PC files): the block is a 1024x1024 texture of 16-bit texels (pitch 2048), stored byte-swapped on PC (read big-endian), holding 4 glyph pages as one 4-bit coverage nibble each (page p = nibble p); 32x32 cells, glyph 30x30 at offset 1; slots follow the Shift-JIS code ranges of the table at 0x1c20db0 (a code takes the next slot when `is_sjis(c) || c <= 0xFF` and c is not 0, 0x0A or 0x8140), 8,057 slots: file = slot / 4096, page = (slot % 4096) / 1024, cell k = slot % 1024 at (1 + 32(k % 32), 1 + 32(k / 32)). Keep the block as bytes for the round trip, and add a typed view (pages, slot to code) with a case table (the first and last slot of each range, each page, the byte swap); `bft_decode.py` in `research/scripts/gui-elf-evidence-1/` is the reference.
