Slots: none.

# Brief: plan-GUI-READ-1: rGUI (`.gui`) read and written back, PC 32-bit and PS4 64-bit (037 B87, B21)

Role: implementer, plan-GUI-READ-1. Time box: 6 hours. At 5.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: rGUI holds every screen's objects, animations, states and flow; GUI-EXPORT (B66), GUI-RESOLVE (B88) and GUI-RENDER (B89) read it. GUI-EXPORT-RESEARCH-1 parsed 484 of 484 PC files with a script (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-export-research-1/report.md` §1-§3, `gui.py` a reference only).

## Where you work

A new explorer worktree from main (f121e24 or later): `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/gui-read-1 -b gui-read-1 main`. Build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/gui-read-1` in every cargo and xtask call (never a target/ on D); scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/gui-read-1/`. Work only in your worktree, with absolute paths; never push; never write into the client folders.

The explorer's `AGENTS.md` is binding (Architecture, Rust, Writing, Tests, Coverage, Evidence, Never). Its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build, `cargo test --release --locked -p ddon-cli --test conformance`). After CRATES-1 the domain crate is `ddon-client` (`crates/ddon-client/src/`), containers are `ddon_client::container`, the DTI table is `ddon_client::dti`, the file system is `ddon-client-fs`; conformance is `crates/ddon-cli/tests/conformance/*.rs` (one module per family, `families!` in `main.rs`).

How a class is added: a `#[resource(...)]` version enum over binrw records with `#[derive(FieldTable)]` (`core.rs`: `Magic`, `Version16`, `Version32`, `Word`, `Zeros`, `Bits`, `bit_field`, `RelOffset`, `Rest`, `Align`), one line in `catalog.rs`'s `resources!` table, its module line in `lib.rs`, its PS4 route (`Ps4Route::Same` when the layouts do not differ, `ViaPc(&Crossing)` through `pc32` when they do), and its conformance family. Examples to copy the shape from: `stage_adjoin.rs` (a small versioned class), `montage.rs` with `pc32/montage.rs` (a PC image crossed to the PS4), `gui_message.rs` (a pooled GUI format), `tests/conformance/stage.rs` (a family).

Facts come from the reconstruction sources' `load` and `save` (`D:/ddon-data-s2/recompilation/src`, read only), the class pages (`D:/ddon-data-s2/docs/reference/resource-classes/<category>/<class>.md`, read only) and the DWARF layouts in `C:/ddon-dwarf-reconstructor-rust/output_2026-12-01_024_merge900/` (`rg PAT output_2026-12-01_024_merge900`; a class only forward-declared there has its definition in the recompilation headers). The reconstructor harness's PC readers (`C:/ddon-dwarf-reconstructor-rust/crates/reconstructor-harness/src/pc32/`) are facts to copy, never a code dependency. A comment cites the header or function that defines a layout (`rGUIFont::load`), never the source project, a task id or a count. A part with no source stays bytes and is named; a width is never guessed from a sample. A version is data: each class's season 2 word is a variant, plus `Unknown`.

Registry lines (`lib.rs`, `catalog.rs`, `conformance/main.rs`) are append-only one-liners that other reader packages also add; the coordinator resolves those at merge. Keep every other edit inside your package's files.

## Do

1. **Measure first:** 484 `.gui` under the PC rom; `verify` reads none today.
2. **The image** (`crates/ddon-client/src/gui.rs` and `gui/`): `rGUI::load` (`XFramework/rGUI.cpp` 43) reads the whole file, checks `GUI\0` and version 0x21f13, and `rGUI::setData` (`rGUI.cpp` 474-540) relocates. The PC layout: the 0xa0-byte HEADER, then 33 slots of 4 bytes (PS4: 8); the record sections in `ORDER` (copy the order and record sizes from the harness's `pc32/gui.rs` as facts, citing `rGUI.h`'s HEADER and `nGUI.h`'s records), each at the next multiple of 16, zero gaps, the last ending the file; `HEADER::size` equals the file length (484 of 484 measured).
3. **The model:** the records typed; the string pool, the 8-, 32- and 128-bit value pools and the extend data kept as byte blocks in their order; init params resolved as `setData` does, `INIT_BOOL`/`INIT_INT` values inline in `valueOffset` (outside `setData`'s switch); `ControlPoint` = H | V<<2 and text `Layout` = H | V<<4 as typed fields (values measured: 17,975 and 3,038, never 3 or 7). The writer re-emits every section in `ORDER` with zero padding; a non-zero gap or a section off its place is refused by name.
4. **PS4:** a `pc32/gui.rs` crossing (`Ps4Route::ViaPc`): slots widen from 4 to 8; a string-typed value slot (`PARAM_TYPE_STRING`) is refused by name (no PC file has one); the texture slot is a `uintptr` carried zero-extended.
5. **Export:** `export` writes a JSON and a YAML document for `launcher/ui/l_uGUITitle/ui/05_title/title_00.gui` and `ui/uGUIGaugeExp/ui/01_hud/gauge_exp.gui` (the research's tree: title_00 9 animations, 72 objects, 14 instances, 8 TEXTURE and 2 FONT records).
6. **Tests:** rstest tables over a synthetic GUI: empty sections; one record per section; a gap that is not zero; `size` not the length; an unknown version; `ControlPoint` at each of the nine values; a PS4 image with a non-zero high half.

## Files

New `crates/ddon-client/src/gui.rs`, `crates/ddon-client/src/gui/` (records, pools), `crates/ddon-client/src/pc32/gui.rs`, `pc32.rs` (one module line), `crates/ddon-client/tests/gui.rs`; registry lines; the `gui` conformance family (shared with FONT-READ-1).

## Never

- No change outside your worktree; no push; no write into `D:/DDON_02030004` or `D:/ddon-data-s2`.
- No Python or script in the explorer: a generator is an xtask command with `--check`.
- No guessed width, no name heuristic, no `unwrap`, no `#[cfg(test)]` in `src/`, no committed game file (tests write synthetic files).
- No claim that every client file round-trips: `verify` counts the classes the schema reads; say how many classes with files are still unread beside it.
- No model call.

## Done

- `verify`: rGUI 484 of 484 round-tripped on the PC, and crossed to the PS4 and back; `export` gives the two documents above.
- `cargo xtask check` green; conformance before and after (release): every earlier count identical or higher, and each new class N of N read and written back byte for byte (PC), crossed PC to PS4 to PC where its route says so.
- `export` and `import` cover each new class (the whole-folder check does it once the class is registered).
- A handoff in your final message: the counts per class, what stays bytes with its reason, crates added (version, licence), the tip. Hand back the tip; the coordinator reviews and merges.
