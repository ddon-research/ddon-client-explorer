Slots: none.

# Brief: plan-TABLES-REST-1: rTable (`TBL`) classes and the rTbl2 classes the generator stops on (13 classes, 183 files) (037 B21)

Role: implementer, plan-TABLES-REST-1. Time box: 4 hours. At 3.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: The rTbl2 generator reads 153 classes; these are its neighbours. rTable's `loadData` (`rEmEffectTable::loadData`, `DD_ONLINE/prog/rEmEffectTable.cpp` 66) reads `rTable::mMagic`, a u16 version, a u16, a u32 count, then each record's `loadData(in, pObj)`: the rTbl2 records' shape under another header.

**Starts after** FRAMED-1 (both change `xtask/src/tbl2/**`) has merged.

## Where you work

A new explorer worktree from main (f121e24 or later): `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/tables-rest-1 -b tables-rest-1 main`. Build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/tables-rest-1` in every cargo and xtask call (never a target/ on D); scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/tables-rest-1/`. Work only in your worktree, with absolute paths; never push; never write into the client folders.

The explorer's `AGENTS.md` is binding (Architecture, Rust, Writing, Tests, Coverage, Evidence, Never). Its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build, `cargo test --release --locked -p ddon-cli --test conformance`). After CRATES-1 the domain crate is `ddon-client` (`crates/ddon-client/src/`), containers are `ddon_client::container`, the DTI table is `ddon_client::dti`, the file system is `ddon-client-fs`; conformance is `crates/ddon-cli/tests/conformance/*.rs` (one module per family, `families!` in `main.rs`).

How a class is added: a `#[resource(...)]` version enum over binrw records with `#[derive(FieldTable)]` (`core.rs`: `Magic`, `Version16`, `Version32`, `Word`, `Zeros`, `Bits`, `bit_field`, `RelOffset`, `Rest`, `Align`), one line in `catalog.rs`'s `resources!` table, its module line in `lib.rs`, its PS4 route (`Ps4Route::Same` when the layouts do not differ, `ViaPc(&Crossing)` through `pc32` when they do), and its conformance family. Examples to copy the shape from: `stage_adjoin.rs` (a small versioned class), `montage.rs` with `pc32/montage.rs` (a PC image crossed to the PS4), `gui_message.rs` (a pooled GUI format), `tests/conformance/stage.rs` (a family).

Facts come from the reconstruction sources' `load` and `save` (`D:/ddon-data-s2/recompilation/src`, read only), the class pages (`D:/ddon-data-s2/docs/reference/resource-classes/<category>/<class>.md`, read only) and the DWARF layouts in `C:/ddon-dwarf-reconstructor-rust/output_2026-12-01_024_merge900/` (`rg PAT output_2026-12-01_024_merge900`; a class only forward-declared there has its definition in the recompilation headers). The reconstructor harness's PC readers (`C:/ddon-dwarf-reconstructor-rust/crates/reconstructor-harness/src/pc32/`) are facts to copy, never a code dependency. A comment cites the header or function that defines a layout (`rGUIFont::load`), never the source project, a task id or a count. A part with no source stays bytes and is named; a width is never guessed from a sample. A version is data: each class's season 2 word is a variant, plus `Unknown`.

Registry lines (`lib.rs`, `catalog.rs`, `conformance/main.rs`) are append-only one-liners that other reader packages also add; the coordinator resolves those at merge. Keep every other edit inside your package's files.

## Do

1. **Measure first:** the files per class; 0 read today.
2. **rTable in the generator:** rEmEffectTable (`eef` 141, version 258), rShopGoods (`spg_tbl` 7, 259), rActorLight (`ali` 2, 1; its record `loadData` is inline in `sLightExt.h` 230). rOmParam is STAGE-READERS-1's: if that package has not landed, add it here and tell the coordinator.
3. **Nested names:** rAcquirement::rCustomSkillData (`csd` 10), rNormalSkillData (`nsd` 10), rAbilityAddData (`aad` 3), rAbilityData (`abd` 1): rTbl2 classes whose `loadData` is `rAcquirement::rX::loadData` (`rAcquirement.cpp` 98-184); the generator's source lookup takes the nested name.
4. **The reads it does not recognise:** rPriorityThink (`ptk` 1, version 47) and rWeatherInfoTbl (`wta` 1, 16) through `nDDOIO::readMtArrayEx`; rPawnAIAction (`paa` 1, 68) has no `cPawnAIActInter::load` body in the sources: its records stay bytes, named, until a source exists. rMagicCommandList (`mgcc` 1: a u32 count and `importBinary` records, no version) and rFreeF32Tbl (`f2p` 2, version 2 at 0x67983d) are small own modules if the generator cannot take them.
5. **rLinkageEnemy** (`lae` 3): no load in the sources (VERSIONS-1 found none); read it only if its load is located, else list it as unread with that reason.
6. **Tests:** the generator's tests on each new source shape; an rstest row per class (no record, one, many; an unknown version).

## Files

`xtask/src/tbl2/**`, `crates/ddon-client/src/tbl2/classes.rs` (regenerated), small modules for any class outside the generator, registry lines, the `tbl2` conformance family's `least` count.

## Never

- No change outside your worktree; no push; no write into `D:/DDON_02030004` or `D:/ddon-data-s2`.
- No Python or script in the explorer: a generator is an xtask command with `--check`.
- No guessed width, no name heuristic, no `unwrap`, no `#[cfg(test)]` in `src/`, no committed game file (tests write synthetic files).
- No claim that every client file round-trips: `verify` counts the classes the schema reads; say how many classes with files are still unread beside it.
- No model call.

## Done

- `verify`: each class N of N (183 files, or each class left unread named with its reason); `cargo xtask tbl2 --source D:/ddon-data-s2 --check` clean.
- `cargo xtask check` green; conformance before and after (release): every earlier count identical or higher, and each new class N of N read and written back byte for byte (PC), crossed PC to PS4 to PC where its route says so.
- `export` and `import` cover each new class (the whole-folder check does it once the class is registered).
- A handoff in your final message: the counts per class, what stays bytes with its reason, crates added (version, licence), the tip. Hand back the tip; the coordinator reviews and merges.
