Slots: none.

# Brief: plan-STAGE-STREAM-1: the stage and map classes read field by field (13 classes, 735 files) (037 B21, B64)

Role: implementer, plan-STAGE-STREAM-1. Time box: 6 hours. At 5.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: The scene export (B64) needs the stage's own data beside STAGE-READERS-1's hub classes. Each load is an `MtDataReader` with a magic, a version and nested counted loops or conditional blocks that the old generator did not recognise; they are small hand modules.

## Where you work

A new explorer worktree from main (f121e24 or later): `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/stage-stream-1 -b stage-stream-1 main`. Build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/stage-stream-1` in every cargo and xtask call (never a target/ on D); scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/stage-stream-1/`. Work only in your worktree, with absolute paths; never push; never write into the client folders.

The explorer's `AGENTS.md` is binding (Architecture, Rust, Writing, Tests, Coverage, Evidence, Never). Its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build, `cargo test --release --locked -p ddon-cli --test conformance`). After CRATES-1 the domain crate is `ddon-client` (`crates/ddon-client/src/`), containers are `ddon_client::container`, the DTI table is `ddon_client::dti`, the file system is `ddon-client-fs`; conformance is `crates/ddon-cli/tests/conformance/*.rs` (one module per family, `families!` in `main.rs`).

How a class is added: a `#[resource(...)]` version enum over binrw records with `#[derive(FieldTable)]` (`core.rs`: `Magic`, `Version16`, `Version32`, `Word`, `Zeros`, `Bits`, `bit_field`, `RelOffset`, `Rest`, `Align`), one line in `catalog.rs`'s `resources!` table, its module line in `lib.rs`, its PS4 route (`Ps4Route::Same` when the layouts do not differ, `ViaPc(&Crossing)` through `pc32` when they do), and its conformance family. Examples to copy the shape from: `stage_adjoin.rs` (a small versioned class), `montage.rs` with `pc32/montage.rs` (a PC image crossed to the PS4), `gui_message.rs` (a pooled GUI format), `tests/conformance/stage.rs` (a family).

Facts come from the reconstruction sources' `load` and `save` (`D:/ddon-data-s2/recompilation/src`, read only), the class pages (`D:/ddon-data-s2/docs/reference/resource-classes/<category>/<class>.md`, read only) and the DWARF layouts in `C:/ddon-dwarf-reconstructor-rust/output_2026-12-01_024_merge900/` (`rg PAT output_2026-12-01_024_merge900`; a class only forward-declared there has its definition in the recompilation headers). The reconstructor harness's PC readers (`C:/ddon-dwarf-reconstructor-rust/crates/reconstructor-harness/src/pc32/`) are facts to copy, never a code dependency. A comment cites the header or function that defines a layout (`rGUIFont::load`), never the source project, a task id or a count. A part with no source stays bytes and is named; a width is never guessed from a sample. A version is data: each class's season 2 word is a variant, plus `Unknown`.

Registry lines (`lib.rs`, `catalog.rs`, `conformance/main.rs`) are append-only one-liners that other reader packages also add; the coordinator resolves those at merge. Keep every other edit inside your package's files.

## Do

1. **Measure first:** the files per class; 0 read today.
2. **The classes** (files, version, load in VERSIONS-1): rGUIMapSetting (`gmp` 232, 6, 0x67cb91), rStageCustom (`sca` 159, 9, 0x6f29b8), rStageCustomPartsEx (`scpx` 154, 5, 0x6c13e8), rFieldMapData (`fmd` 77, 18, 0x679028), rStageConnect (`scc` 46, 1, 0x6be488), rLocationData (`lcd` 33, 16, 0x69fd08), rMapSpotData (`msd` 13, 0), rStageJoint (`sja` 8, 19, 0x6f7868), rFieldAreaAdjoinList (`faa` 5, 2, 0x6756b2), rStageCustomParts (`scp` 5, 17, 0x6f4d78), rEditStageParam (`esp` 1, 12, 0x661938), rFieldAreaList (`fal` 1, 2, 0x676a92), rMapSpotStageList (`msl` 1, 0). Each from its load and save in `DD_ONLINE/prog/<class>.cpp`; the shared record types (`cStageCustomParts`, the map spot records) once.
3. If the box ends, land the classes done and hand off the rest by name.
4. **Tests:** an rstest table per class: an empty array, one, many; a conditional block absent and present; an unknown version.

## Files

New modules under `crates/ddon-client/src/` (`stage_custom.rs`, `field_map.rs`, `map_spot.rs`, `stage_connect.rs`, …), new tests, registry lines, the `stage` conformance family's lines.

## Never

- No change outside your worktree; no push; no write into `D:/DDON_02030004` or `D:/ddon-data-s2`.
- No Python or script in the explorer: a generator is an xtask command with `--check`.
- No guessed width, no name heuristic, no `unwrap`, no `#[cfg(test)]` in `src/`, no committed game file (tests write synthetic files).
- No claim that every client file round-trips: `verify` counts the classes the schema reads; say how many classes with files are still unread beside it.
- No model call.

## Done

- `verify`: each class N of N (735 files), or the classes left named.
- `cargo xtask check` green; conformance before and after (release): every earlier count identical or higher, and each new class N of N read and written back byte for byte (PC), crossed PC to PS4 to PC where its route says so.
- `export` and `import` cover each new class (the whole-folder check does it once the class is registered).
- A handoff in your final message: the counts per class, what stays bytes with its reason, crates added (version, licence), the tip. Hand back the tip; the coordinator reviews and merges.
