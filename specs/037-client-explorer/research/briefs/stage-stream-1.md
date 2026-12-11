Slots: none.

# Brief: plan-STAGE-STREAM-1: the stage and map classes read byte for byte (13 classes, 735 files), in two packages (037 B99, B21)

Role: implementer, plan-STAGE-STREAM-1 (section 1) or plan-STAGE-STREAM-2 (section 2). Backlog B99. Time box: 3 hours each. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: the user, 2026-12-02, wants every season 2 client file read (B21: 197 of 290 classes read, 93 unread) and the stage 200 (White Dragon Temple) export (B81). These 13 classes are stage and map data the scene export meets beside STAGE-READERS-1's hub classes (B79). Each load is an `MtDataReader` sequence with a magic, a version and nested counted loops or conditional blocks. On explorer main 1b85930, none of the 13 has a line in `catalog.rs`, `tbl2/classes.rs` or `xfs/classes.rs`; each has its line in `dti_table.rs` (measured: `research/reader-briefs-refresh/b/b_unread.out.txt`).

## Where you work

A new explorer worktree from main (1b85930 or later): `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/stage-stream-1 -b stage-stream-1 main` (section 2: `-b stage-stream-2`, the same worktree after section 1 merges, from its root `git switch -c stage-stream-2 main`). `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/stage-stream-1` in every cargo and xtask call (never a target/ on D). Scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/stage-stream-1/`. Work only in your worktree, with absolute paths; never push; never write into `D:/DDON_02030004` or `D:/ddon-data-s2`.

The explorer's `AGENTS.md` is binding: the domain takes bytes and reads no file; a layout cites its source by header or function (`rLocationData::load`); comments state what the code is now (no reconstructor, task id, count or provenance); tests live in `tests/`, drive public entries and are rstest tables; no Python; no `unwrap`; no `#[cfg(test)]` in `src/`; no committed game file. Gate: `cargo xtask check` (with `DDON_CLIENT_DIR` unset until CHECK-CLIENT-RELEASE-1, B119, lands), then conformance: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked -p ddon-cli --test conformance -- --nocapture 2>&1 | rg '^conformance:'`.

How a class is added (main 1b85930): a `#[resource(class = "...", ext = "...", magic = ..., ps4 = Ps4Route::..., season2 = V..)]` version enum over binrw records with `#[derive(FieldTable)]` (the attribute as `stage_adjoin.rs` writes it; the record helpers `ddon_client::core::{Magic, Version16, Version32, Word, SignedWord, Zeros, Ps4Zeros, Bits, bit_field, count, RelOffset, Rest, Align}`), one `Variant(crate::module::Type);` line in `crates/ddon-client/src/catalog.rs`'s `resources!` table, a module line in `lib.rs`, its `Ps4Route` (`Same`, `Direct`, `ViaPc(&Crossing)` or `Refused { what, why }`), and its lines in the `stage` conformance family (`crates/ddon-cli/tests/conformance/stage.rs`; `families!` in `main.rs` already lists `stage`). Shapes to copy: `stage_adjoin.rs` (a small versioned class), `stage_layout.rs` with `stage_layout/set_info.rs` (records of several kinds), `tests/conformance/stage.rs`.

Facts: the loads and saves in `D:/ddon-data-s2/recompilation/src/DD_ONLINE/prog/<class>.cpp` (read only), the class pages `D:/ddon-data-s2/docs/reference/resource-classes/stage-and-map/<class>.md`, and the DWARF layouts in `C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge974/` (all 13 classes are defined there: `shared/<class>.h` or `<class>/<class>.h`). **Five classes have a load and no save** (rStageConnect, rLocationData, rMapSpotData, rStageJoint, rMapSpotStageList): the writer mirrors the load's reads, and the handoff says so. A part with no source stays bytes and is named; a width is never guessed from a sample. A version is data: the season 2 word is a variant, plus `Unknown`.

Registry lines (`lib.rs`, `catalog.rs`, `conformance/main.rs`) are append-only one-liners other reader packages also add; the coordinator resolves them at merge. **The unread ratchet:** VERIFY-UNREAD-1 (B93, running) adds a constant in `crates/ddon-cli/tests/conformance/main.rs` that holds the unread classes at most N; once it has merged, rebase and lower it by your class count; if it has not, give the count in the handoff.

## The classes (measured on the PC rom: `research/reader-briefs-refresh/b/b_headers.out.txt`; every file of a class has the same magic and version)

| Class | Ext | Files | Bytes | Magic | Version | load (save) |
|---|---|---:|---:|---|---:|---|
| rGUIMapSetting | gmp | 232 | 94,604 | `GMP\0` | 6 | `rGUIMapSetting.cpp:83` (109) |
| rStageCustom | sca | 159 | 14,977 | `sca\0` | 9 | `rStageCustom.cpp:51` (84) |
| rStageCustomPartsEx | scpx | 154 | 1,546,874 | `scpx` | 5 | `rStageCustomPartsEx.cpp:83` (169) |
| rFieldMapData | fmd | 77 | 33,601 | `fmd\0` | 18 | `rFieldMapData.cpp:43` |
| rStageConnect | scc | 46 | 120,548 | `scc\0` | 1 | `rStageConnect.cpp:71` (no save) |
| rLocationData | lcd | 33 | 6,600 | `lcd\0` | 16 | `rLocationData.cpp:44` (no save) |
| rMapSpotData | msd | 13 | 1,031 | `msd\0` | 0 | `rMapSpotData.cpp:47` (no save) |
| rStageJoint | sja | 8 | 118,872 | `sja\0` | 19 | `rStageJoint.cpp:36` (no save) |
| rFieldAreaAdjoinList | faa | 5 | 55,767 | `FAA\0` | 2 | `rFieldAreaAdjoinList.cpp:93` (118) |
| rStageCustomParts | scp | 5 | 6,535 | `scp\0` | 17 | `rStageCustomParts.cpp:73` (108) |
| rEditStageParam | esp | 1 | 1,171 | `esp\0` | 12 | `rEditStageParam.cpp:52` (89) |
| rFieldAreaList | fal | 1 | 204 | `FAl\0` | 2 | `rFieldAreaList.cpp:309` (335) |
| rMapSpotStageList | msl | 1 | 64 | `msl\0` | 0 | `rMapSpotStageList.cpp:42` (no save) |

rFieldMapData's save is not in the sources either (census: load only).

# Section 1: plan-STAGE-STREAM-1: the stage's own classes (5 classes, 352 files)

rLocationData (stage 200's `stage/st0200/st0200/scr/st0200/etc/st0200.lcd`, B99's Done), the stage-custom family sharing `cStageCustomParts` (rStageCustom, rStageCustomParts, rStageCustomPartsEx), and rEditStageParam.

## Do

1. **Measure first** (a conformance print): the files per class under the PC rom (lcd 33, sca 159, scp 5, scpx 154, esp 1), 0 read today.
2. **rLocationData** (`ddon_client::location`): from its load (no save: the writer mirrors the reads); stage 200's `st0200.lcd` named in conformance with its record count.
3. **The stage-custom family** (`ddon_client::stage_custom`, one module with `stage_custom/parts.rs` if it passes 800 lines): `cStageCustomParts` defined once and shared by `.sca`, `.scp` and `.scpx`; rStageCustomPartsEx's load is the longest (lines 83-169): its conditional blocks as `Option` fields keyed by the version or flag the load tests.
4. **rEditStageParam** (`ddon_client::edit_stage`).
5. **PS4:** each record's widths in DWARF (`merge974`); `Same` when none changes, a `pc32` crossing when one does, `Refused` with its reason only where no rule is measured.
6. **Tests** (`crates/ddon-client/tests/{location,stage_custom,edit_stage}.rs`): an rstest table per class: an empty array, one, many; each conditional block absent and present; an unknown version kept as `Unknown`; a truncated file refused by name.

## Done

- `.lcd` 33 of 33, `.sca` 159 of 159, `.scp` 5 of 5, `.scpx` 154 of 154, `.esp` 1 of 1 byte for byte, crossed PC → PS4 → PC where the route says so; `st0200.lcd` named in conformance.
- The unread ratchet lowered by 5 (or the count in the handoff).
- `cargo xtask check` green; conformance before and after: every earlier count identical or higher.
- The handoff: counts per class, what stays bytes with its reason, the tip.

# Section 2: plan-STAGE-STREAM-2: the map and area classes (8 classes, 383 files)

rGUIMapSetting, rFieldMapData, rMapSpotData, rMapSpotStageList (the map spot records defined once), rStageConnect, rStageJoint, rFieldAreaAdjoinList, rFieldAreaList. After section 1 merges (both add `stage` family lines and registry lines).

## Do

1. **Measure first:** gmp 232, fmd 77, msd 13, msl 1, scc 46, sja 8, faa 5, fal 1.
2. **The map classes** (`ddon_client::map`, with `map/spot.rs` for the spot records rMapSpotData and rMapSpotStageList share): rGUIMapSetting, rFieldMapData, rMapSpotData, rMapSpotStageList.
3. **The area classes** (`ddon_client::field_area` for `.faa` and `.fal`, `ddon_client::stage_connect` for `.scc` and `.sja`); rFieldAreaList's load is at line 309 after its records' own loads: read those first.
4. PS4 and tests as section 1.

## Done

- Each of the 8 classes N of N byte for byte (383 files), crossed where its route says so.
- The ratchet lowered by 8; `cargo xtask check` green; conformance before and after; the handoff.

## Files (both sections)

New modules under `crates/ddon-client/src/` (named above), their `pc32/` crossings if any, new tests under `crates/ddon-client/tests/`, registry lines in `lib.rs` and `catalog.rs`, the `stage` family's lines in `crates/ddon-cli/tests/conformance/stage.rs`, the ratchet constant in `conformance/main.rs`.

## Never

- No change outside your worktree; no push; no write into `D:/DDON_02030004` or `D:/ddon-data-s2`.
- No edit to `stage_info.rs`, `om_param.rs`, `stage_list.rs`, `scheduler/` (STAGE-READERS-1's, B79) or `xtask/src/tbl2/**` (FRAMED-1's and TABLES-REST-1's).
- No guessed width, no name heuristic, no Python.
- No claim that every client file round-trips: say how many classes with files are still unread beside the count.

Hand back the tip; the coordinator reviews and merges.
