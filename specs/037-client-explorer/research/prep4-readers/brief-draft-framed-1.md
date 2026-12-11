Slots: none.

# Brief: plan-FRAMED-1: the framed tables: magic, version, then the class's record arrays, generated (19 classes, 3,779 files) (037 B21 (E3G-REDO-1's framed part))

Role: implementer, plan-FRAMED-1. Time box: 6 hours. At 5.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: Twenty-one unread classes share one load: `MtDataReader`, a u32 magic, a u32 version compared with the season 2 word, then fields and `nDDOIO::readMtArray` of records (`rQuestMarkerInfo::load` at `DD_ONLINE/prog/rQuestMarkerInfo.cpp` 62 is the pattern). The paused branch `e3g-classes` (3dc55a2) generated them before the redesign; its code is the source of facts, never merged (`git diff 621bce9 3dc55a2 -- xtask/src/tbl2 crates/ddon-schema/src/framed*`).

## Where you work

A new explorer worktree from main (f121e24 or later): `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/framed-1 -b framed-1 main`. Build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/framed-1` in every cargo and xtask call (never a target/ on D); scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/framed-1/`. Work only in your worktree, with absolute paths; never push; never write into the client folders.

The explorer's `AGENTS.md` is binding (Architecture, Rust, Writing, Tests, Coverage, Evidence, Never). Its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build, `cargo test --release --locked -p ddon-cli --test conformance`). After CRATES-1 the domain crate is `ddon-client` (`crates/ddon-client/src/`), containers are `ddon_client::container`, the DTI table is `ddon_client::dti`, the file system is `ddon-client-fs`; conformance is `crates/ddon-cli/tests/conformance/*.rs` (one module per family, `families!` in `main.rs`).

How a class is added: a `#[resource(...)]` version enum over binrw records with `#[derive(FieldTable)]` (`core.rs`: `Magic`, `Version16`, `Version32`, `Word`, `Zeros`, `Bits`, `bit_field`, `RelOffset`, `Rest`, `Align`), one line in `catalog.rs`'s `resources!` table, its module line in `lib.rs`, its PS4 route (`Ps4Route::Same` when the layouts do not differ, `ViaPc(&Crossing)` through `pc32` when they do), and its conformance family. Examples to copy the shape from: `stage_adjoin.rs` (a small versioned class), `montage.rs` with `pc32/montage.rs` (a PC image crossed to the PS4), `gui_message.rs` (a pooled GUI format), `tests/conformance/stage.rs` (a family).

Facts come from the reconstruction sources' `load` and `save` (`D:/ddon-data-s2/recompilation/src`, read only), the class pages (`D:/ddon-data-s2/docs/reference/resource-classes/<category>/<class>.md`, read only) and the DWARF layouts in `C:/ddon-dwarf-reconstructor-rust/output_2026-12-01_024_merge900/` (`rg PAT output_2026-12-01_024_merge900`; a class only forward-declared there has its definition in the recompilation headers). The reconstructor harness's PC readers (`C:/ddon-dwarf-reconstructor-rust/crates/reconstructor-harness/src/pc32/`) are facts to copy, never a code dependency. A comment cites the header or function that defines a layout (`rGUIFont::load`), never the source project, a task id or a count. A part with no source stays bytes and is named; a width is never guessed from a sample. A version is data: each class's season 2 word is a variant, plus `Unknown`.

Registry lines (`lib.rs`, `catalog.rs`, `conformance/main.rs`) are append-only one-liners that other reader packages also add; the coordinator resolves those at merge. Keep every other edit inside your package's files.

## Do

1. **Measure first:** the files per class below and `verify`'s count (0 each).
2. **The generator:** port the paused branch's framed generator (`xtask/src/tbl2/framed.rs`, `interpret/framed.rs`, `tests_framed.rs`) onto TABLE-1's typed emitter (`xtask/src/tbl2/emit.rs`): a magic, a version that is a variant (`#[brw(magic = ...)]` plus `Unknown`), the class's leading fields, then its typed record arrays; one registry line each; `cargo xtask tbl2 --source D:/ddon-data-s2 --check` keeps the output current.
3. **The classes** (files, magic, season 2 version, load): rQuestMarkerInfo (`qmi` 1,086, QMI 1, 0x6e26fa), rSoundAreaInfo (`sar` 596, 15, 0x6eb6b5), rSituationMsgCtrl (`smc` 577, SMC 2, 0x6bc2fa), rWeatherEffectParam (`wep` 412, 3, 0x713631), rAISensor (`sn2` 373, SNR2 1, 0x6410c1), rWeatherStageInfo (`wsi` 299, WSI_ 7, 0x715d73), rFieldAreaMarkerInfo (`fmi` 191, FMI 1, 0x677c8a), rTutorialDialogMessage (`tdm` 174, TDM 2, 0x70df4a), rPawnQuestTalk (`pqt` 58, PQT 1, 0x6b540a), rDungeonMarker (`dmi` 2, DMI 1, 0x65bada), rAreaInfo, rAreaInfoJointArea, rAreaInfoStage, rCycleQuestInfo, rLandInfo (1 file each, version 2), rTutorialList (`tlt` 1, 5), rJobTutorialQuestList (`jtq` 1), rTutorialQuestGroup (`tqg` 1), rWaypoint (`wpt` 1), rWaypoint2 (`wp2` 1), rAIPawnAutoMotionTbl (`pam` 1: two u32 it does not compare, then `readMtArray`; a struct `#[resource]` without a season 2 version). rWaypoint and rWaypoint2 stopped the old generator on `nDDOIO::readDataArray(r, mPointIdx, N)`: a fixed-count array, `N` from the header's constant.
4. **Left to other packages:** rNpcEditData and rCharacterEdit (EDIT-DATA-1, hand-written with slot accessors) and rStageInfo (STAGE-READERS-1): the generator lists them as skipped with that reason, so two readers never claim one class.
5. **Tests:** the generator's tests on source snippets (`tests_framed.rs`'s shape), and per shape an rstest row (no array, one, many; an unknown version).

## Files

`xtask/src/tbl2/**` (the framed port), a new `crates/ddon-client/src/framed.rs` and `framed/classes.rs` (generated), registry lines, `crates/ddon-client/tests/framed.rs`, a `framed` conformance family.

## Never

- No change outside your worktree; no push; no write into `D:/DDON_02030004` or `D:/ddon-data-s2`.
- No Python or script in the explorer: a generator is an xtask command with `--check`.
- No guessed width, no name heuristic, no `unwrap`, no `#[cfg(test)]` in `src/`, no committed game file (tests write synthetic files).
- No claim that every client file round-trips: `verify` counts the classes the schema reads; say how many classes with files are still unread beside it.
- No model call.

## Done

- `verify`: each of the 21 classes N of N (3,779 files); `cargo xtask tbl2 --source D:/ddon-data-s2 --check` clean.
- `cargo xtask check` green; conformance before and after (release): every earlier count identical or higher, and each new class N of N read and written back byte for byte (PC), crossed PC to PS4 to PC where its route says so.
- `export` and `import` cover each new class (the whole-folder check does it once the class is registered).
- A handoff in your final message: the counts per class, what stays bytes with its reason, crates added (version, licence), the tip. Hand back the tip; the coordinator reviews and merges.
