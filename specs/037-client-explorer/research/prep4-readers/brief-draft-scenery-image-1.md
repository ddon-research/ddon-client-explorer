Slots: none.

# Brief: plan-SCENERY-IMAGE-1: rGrass, rGrassWind, rSwingModel and rOccluder: raw stream images (860 files) (037 B21, B64)

Role: implementer, plan-SCENERY-IMAGE-1. Time box: 6 hours. At 5.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: These loads read raw structures with `MtStream::read` (no `MtDataReader`): headers and arrays copied whole, offsets moved in place. The PS4 layout differs wherever a pointer or `uintptr` member sits in a record.

## Where you work

A new explorer worktree from main (f121e24 or later): `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/scenery-image-1 -b scenery-image-1 main`. Build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/scenery-image-1` in every cargo and xtask call (never a target/ on D); scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/scenery-image-1/`. Work only in your worktree, with absolute paths; never push; never write into the client folders.

The explorer's `AGENTS.md` is binding (Architecture, Rust, Writing, Tests, Coverage, Evidence, Never). Its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build, `cargo test --release --locked -p ddon-cli --test conformance`). After CRATES-1 the domain crate is `ddon-client` (`crates/ddon-client/src/`), containers are `ddon_client::container`, the DTI table is `ddon_client::dti`, the file system is `ddon-client-fs`; conformance is `crates/ddon-cli/tests/conformance/*.rs` (one module per family, `families!` in `main.rs`).

How a class is added: a `#[resource(...)]` version enum over binrw records with `#[derive(FieldTable)]` (`core.rs`: `Magic`, `Version16`, `Version32`, `Word`, `Zeros`, `Bits`, `bit_field`, `RelOffset`, `Rest`, `Align`), one line in `catalog.rs`'s `resources!` table, its module line in `lib.rs`, its PS4 route (`Ps4Route::Same` when the layouts do not differ, `ViaPc(&Crossing)` through `pc32` when they do), and its conformance family. Examples to copy the shape from: `stage_adjoin.rs` (a small versioned class), `montage.rs` with `pc32/montage.rs` (a PC image crossed to the PS4), `gui_message.rs` (a pooled GUI format), `tests/conformance/stage.rs` (a family).

Facts come from the reconstruction sources' `load` and `save` (`D:/ddon-data-s2/recompilation/src`, read only), the class pages (`D:/ddon-data-s2/docs/reference/resource-classes/<category>/<class>.md`, read only) and the DWARF layouts in `C:/ddon-dwarf-reconstructor-rust/output_2026-12-01_024_merge900/` (`rg PAT output_2026-12-01_024_merge900`; a class only forward-declared there has its definition in the recompilation headers). The reconstructor harness's PC readers (`C:/ddon-dwarf-reconstructor-rust/crates/reconstructor-harness/src/pc32/`) are facts to copy, never a code dependency. A comment cites the header or function that defines a layout (`rGUIFont::load`), never the source project, a task id or a count. A part with no source stays bytes and is named; a width is never guessed from a sample. A version is data: each class's season 2 word is a variant, plus `Unknown`.

Registry lines (`lib.rs`, `catalog.rs`, `conformance/main.rs`) are append-only one-liners that other reader packages also add; the coordinator resolves those at merge. Keep every other edit inside your package's files.

## Do

1. **Measure first:** rGrass (`grs` 429, version 4048, `XFramework/rGrass.cpp` 58; load 0x11c7fe0 compares `mHeader.version`, which the constructor sets to 0xFD0), rGrassWind (`grw` 179, 3396, `rGrassWind.cpp` 48), rSwingModel (`swm` 206, 3805, `rSwingModel.cpp` 56), rOccluder (`occ` 46, 3411, `rOccluder.cpp` 53). For each, the PC layout from the load's reads and the headers' structs; measure on every file that the sections tile the file (as GUI-READ-1 does).
2. **The readers:** records typed where the header defines them, raw blocks kept and named; offsets as `RelOffset`.
3. **PS4:** a `pc32` crossing per class whose DWARF records hold pointers; `Ps4Route::Refused` with its reason only where no rule is measured, named in the handoff.
4. **Tests:** rstest tables: zero records, one, many; an offset out of the image; an unknown version.

## Files

New `crates/ddon-client/src/grass.rs`, `swing_model.rs`, `occluder.rs`, their `pc32/` crossings, `pc32.rs` (module lines), new tests, registry lines, conformance family lines.

## Never

- No change outside your worktree; no push; no write into `D:/DDON_02030004` or `D:/ddon-data-s2`.
- No Python or script in the explorer: a generator is an xtask command with `--check`.
- No guessed width, no name heuristic, no `unwrap`, no `#[cfg(test)]` in `src/`, no committed game file (tests write synthetic files).
- No claim that every client file round-trips: `verify` counts the classes the schema reads; say how many classes with files are still unread beside it.
- No model call.

## Done

- `verify`: each class N of N (860 files) on the PC; the PS4 route each class takes, with its count.
- `cargo xtask check` green; conformance before and after (release): every earlier count identical or higher, and each new class N of N read and written back byte for byte (PC), crossed PC to PS4 to PC where its route says so.
- `export` and `import` cover each new class (the whole-folder check does it once the class is registered).
- A handoff in your final message: the counts per class, what stays bytes with its reason, crates added (version, licence), the tip. Hand back the tip; the coordinator reviews and merges.
