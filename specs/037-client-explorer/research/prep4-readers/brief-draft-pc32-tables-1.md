Slots: none.

# Brief: plan-PC32-TABLES-1: the whole-file images with leading record tables, and rDDOModelMontageEm (8 classes, 717 files) (037 B21)

Role: implementer, plan-PC32-TABLES-1. Time box: 5 hours. At 4.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: These loads read the file whole and move the offsets of its leading record tables in place; the PS4 layout widens the offsets and pointers. The reconstructor harness measured each (`C:/ddon-dwarf-reconstructor-rust/crates/reconstructor-harness/src/pc32/tables.rs` and `montage.rs`, facts to copy), and the explorer already crosses rDDOModelMontage this way (`crates/ddon-client/src/montage.rs`, `pc32/montage.rs`).

## Where you work

A new explorer worktree from main (f121e24 or later): `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/pc32-tables-1 -b pc32-tables-1 main`. Build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/pc32-tables-1` in every cargo and xtask call (never a target/ on D); scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/pc32-tables-1/`. Work only in your worktree, with absolute paths; never push; never write into the client folders.

The explorer's `AGENTS.md` is binding (Architecture, Rust, Writing, Tests, Coverage, Evidence, Never). Its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build, `cargo test --release --locked -p ddon-cli --test conformance`). After CRATES-1 the domain crate is `ddon-client` (`crates/ddon-client/src/`), containers are `ddon_client::container`, the DTI table is `ddon_client::dti`, the file system is `ddon-client-fs`; conformance is `crates/ddon-cli/tests/conformance/*.rs` (one module per family, `families!` in `main.rs`).

How a class is added: a `#[resource(...)]` version enum over binrw records with `#[derive(FieldTable)]` (`core.rs`: `Magic`, `Version16`, `Version32`, `Word`, `Zeros`, `Bits`, `bit_field`, `RelOffset`, `Rest`, `Align`), one line in `catalog.rs`'s `resources!` table, its module line in `lib.rs`, its PS4 route (`Ps4Route::Same` when the layouts do not differ, `ViaPc(&Crossing)` through `pc32` when they do), and its conformance family. Examples to copy the shape from: `stage_adjoin.rs` (a small versioned class), `montage.rs` with `pc32/montage.rs` (a PC image crossed to the PS4), `gui_message.rs` (a pooled GUI format), `tests/conformance/stage.rs` (a family).

Facts come from the reconstruction sources' `load` and `save` (`D:/ddon-data-s2/recompilation/src`, read only), the class pages (`D:/ddon-data-s2/docs/reference/resource-classes/<category>/<class>.md`, read only) and the DWARF layouts in `C:/ddon-dwarf-reconstructor-rust/output_2026-12-01_024_merge900/` (`rg PAT output_2026-12-01_024_merge900`; a class only forward-declared there has its definition in the recompilation headers). The reconstructor harness's PC readers (`C:/ddon-dwarf-reconstructor-rust/crates/reconstructor-harness/src/pc32/`) are facts to copy, never a code dependency. A comment cites the header or function that defines a layout (`rGUIFont::load`), never the source project, a task id or a count. A part with no source stays bytes and is named; a width is never guessed from a sample. A version is data: each class's season 2 word is a variant, plus `Unknown`.

Registry lines (`lib.rs`, `catalog.rs`, `conformance/main.rs`) are append-only one-liners that other reader packages also add; the coordinator resolves those at merge. Keep every other edit inside your package's files.

## Do

1. **Measure first:** the files per class below; 0 read today.
2. *(Moved, the coordinator, 2026-12-02: rDDOModelMontageEm (`.dme`) is ENEMY-MONTAGE-1's (037 B74, draft `research/prep5-enemy-motion/brief-draft-enemy-montage-1.md`), and rEquipPartsInfo and rPlPartsInfo (`epi`, `psi`) are PARTS-DISPLAY-1's `parts_info.rs` (B104): leave all three out of this package.)*
3. **The table images** (`crates/ddon-client/src/table_image.rs` or one module per class; `pc32/tables.rs`), from the harness's `tables.rs` table, each record cited to its header: rArchiveListArray (`ala` 256, `cArchiveListTag` 0x18 PC / 0x20 PS4, load 0x642d00), rRigidBody (`rbd` 83, `RIGID_BODY` 0xb0/0xb8, `GEOMETRY` 0x10/0x18, 0x1206dd0), rCameraList (`lcm` 37, 256 slots, `CAMERA_INFO` 0xac/0xd8, the rest at the next multiple of 16, 0x11c2240), rSoundDirectionalSet (`sdsr` 1, `List` 12/16, `DirectionalCurve` 20/24), rSoundCurveSet (`scsr` 1, the `Curve*` references 4/8). What follows the records is carried as bytes.
4. **Crossing:** each a `Crossing` that fails closed (a dropped byte must be zero, every offset lands on a record or in the rest), as `pc32/montage.rs` does.
5. **Tests:** rstest tables per shape: zero records, one, many; an offset outside the image; an empty offset (0 or -1, per the harness's `Empty`); a PS4 image with a non-zero high half.

## Files

New modules for the table images and `pc32/tables.rs`, `pc32.rs` (module lines), new tests under `crates/ddon-client/tests/`; registry lines; conformance family lines.

## Never

- No change outside your worktree; no push; no write into `D:/DDON_02030004` or `D:/ddon-data-s2`.
- No Python or script in the explorer: a generator is an xtask command with `--check`.
- No guessed width, no name heuristic, no `unwrap`, no `#[cfg(test)]` in `src/`, no committed game file (tests write synthetic files).
- No claim that every client file round-trips: `verify` counts the classes the schema reads; say how many classes with files are still unread beside it.
- No model call.

## Done

- `verify`: each class N of N (717 files) on the PC, crossed to the PS4 and back.
- `cargo xtask check` green; conformance before and after (release): every earlier count identical or higher, and each new class N of N read and written back byte for byte (PC), crossed PC to PS4 to PC where its route says so.
- `export` and `import` cover each new class (the whole-folder check does it once the class is registered).
- A handoff in your final message: the counts per class, what stays bytes with its reason, crates added (version, licence), the tip. Hand back the tip; the coordinator reviews and merges.
