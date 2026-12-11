Slots: none.

# Brief: plan-ENEMY-MONTAGE-1: rDDOModelMontageEm (`.dme`) read byte for byte, and the parts an enemy's montages draw by the ELF's rule (037 B74)

Role: implementer, plan-ENEMY-MONTAGE-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

The rule is settled: ENEMY-EVIDENCE-1 (B118, done; report `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enemy-evidence-1/report.md` Part 2) read `rDDOModelMontageEm::applyCore` in the ELF; nothing here waits on evidence.

Usage: the user wants enemies exported as the game draws them (B75 ENEMY-EXPORT-1 follows this package). ENEMY-RENDER-RESEARCH-1 (`research/enemy-render-research-1/report.md` §1, §3, §5) showed that an infected enemy's growths are model parts chosen by its `.dme` montages. On explorer main 1b85930 nothing reads `.dme`: `dti_table.rs:73` names it (`0x1f789eec`, `dme`, `rDDOModelMontageEm`) and it has no line in `catalog.rs` (measured: `research/reader-briefs-refresh/b/b_unread.out.txt`). `.dme` is this package's alone (PC32-TABLES-1 no longer names it, B96).

## Where you work

The explorer's kept worktree `D:/ddon-client-explorer-wt/montage-1`, after EDIT-DATA-1 (B105, running there now on `edit-data-1`; EDIT-DATA-1's ruling places this package next in montage-1, and ITEMLIST-1, B106, also follows EDIT-DATA-1 there: the coordinator orders the two), on a new branch from main: `git switch -c enemy-montage-1 main` from the worktree's root. `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/montage-1`. Scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/enemy-montage-1/`. Never push; never write into `D:/DDON_02030004` or `D:/ddon-data-s2`.

The explorer's `AGENTS.md` is binding (domain on bytes; a layout cites its source by header or function: `rDDOModelMontageEm.h`, `rDDOModelMontageEm::load`, `rDDOModelMontageEm::applyCore`; comments as the code is now; tests in `tests/`, rstest tables; no Python; no `unwrap`; no `#[cfg(test)]` in `src/`). Gate: `cargo xtask check` (with `DDON_CLIENT_DIR` unset until CHECK-CLIENT-RELEASE-1, B119, lands), then conformance: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked -p ddon-cli --test conformance -- --nocapture 2>&1 | rg '^conformance:'`. **The unread ratchet:** once VERIFY-UNREAD-1 (B93, running) has merged its constant in `crates/ddon-cli/tests/conformance/main.rs`, lower it by 1; if not, say so in the handoff.

## What exists on main 1b85930

- `crates/ddon-client/src/montage.rs` (rDDOModelMontage, `.dmt`, `#[resource(...)]` enum `ModelMontage`, struct `Montage`) and `crates/ddon-client/src/pc32/montage.rs`: a private `Format` (magic, version, the leading u32s, the pointers, the u32s that count PARTS, MONTAGE and `mindex`), the `DMT` constant, `CROSSING` with `to_ps4`/`to_pc`, refusing another magic or version by name. DME's format goes beside DMT's.
- `crates/ddon-client/src/montage/parts.rs`: `Part { no: u16, part_type: u16, group: u32, flg: u32 }` (PARTS, 12 bytes), `PartBits(pub BTreeMap<u16, bool>)` with `get` and `drawn`, `hide_mask`, and `Montage::{parts, montage(model_parts), hide(model_parts), visible(model_parts)}` with the `.dmt` rule (a `kind` byte of 255 hides; else drawn iff bit `k & 31` of `group` is set).
- The erosion tables and the bit table are read through tbl2 (schemas `rErosionSmallInfoRes`, `rErosionSuperInfoRes`, `rErosionInfoRes`, `rErosionRegion`, `rErosionRegionScaleChange`, `rErosionShakeConvert`, `rBitTable` under `crates/ddon-cli/schemas/`; `rBitTable` is `#[resource(class = "rBitTable", ext = "btb", ...)]` with `CBitTable { mBitData, mCommandType }` in `tbl2/classes.rs`). B74's "readers for the erosion tables" is a conformance count here, not a reader.

## The facts

- **The layout** (`C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge974/rDDOModelMontageEm/rDDOModelMontageEm.h`; the class page `D:/ddon-data-s2/docs/reference/resource-classes/model-and-mesh/rDDOModelMontageEm.md`; the PC widths from the reconstructor harness's `C:/ddon-dwarf-reconstructor-rust/crates/reconstructor-harness/src/pc32/montage.rs` with its `em010607.dme` fixture, facts to copy, never a dependency): magic `DME\0`, `DATA_VERSION` 2. `HEADER`: `magic`, `version`, `parts_num`, `montage_num`, `montage_max`, `color_num`, `material_num`, then the offsets `parts`, `mindex`, `montage`, `cindex`: PC 7 u32 + 4 u32 offsets from +0x1c (0x2c); PS4 7 u32, padding, 4 pointers from +0x20 (0x40). `PARTS` as `.dmt`'s (12 bytes). `MONTAGE` 0x28: `kind` u32[8], `id` u32, `modelColor` s8, `dummy` s8[3]. `COLOR_INFO` 0x30: `specular` MtVector3, `albedo` MtVector3, `index` u32, `padding` u32[3]. No hide, sound or body tables. `rDDOModelMontageEm::load` (0x65f730, `merge974/rDDOModelMontageEm/rDDOModelMontageEm.cpp:88`; source `D:/ddon-data-s2/recompilation/src/DD_ONLINE/prog/rDDOModelMontageEm.cpp:33`, a load and no save: the writer mirrors it) adds the buffer's address to the four offsets and to each non-zero `mindex` entry.
- **Measured on the PC rom** (`research/reader-briefs-refresh/b/b_headers.out.txt`): 336 files, 534,912 bytes, all `DME\0` version 2.
- **The rule (ENEMY-EVIDENCE-1 Part 2)**, `applyCore` 0x65f210 runs the `.dmt` rule: a part shows when bit `(kind byte number p.type) & 31` of `p.group` is set (0x65f44c-0x65f458; the OFF loop's `bt` at 0x65f368); the research's "group = byte + 1" is refuted.
  1. One montage m: 512 zero bits and `done[512]`; `k = m % montage_max`, `mindex[k]` null → `mindex[0]`, that null too → nothing. For each PARTS entry in file order: skip when `done[p.no]` or `p.type == 0` (type 0 never takes part); `b = kind_bytes[p.type]` (the 32 kind bytes little-endian; refuse a type of 32 or more); `b == 0xff` → skip (with PARTS_SET: clear the bit and mark `done`); else bit `b & 31` of `group` set → visible. PARTS_ON keeps earlier bits and never clears; a later entry with the same `no` overwrites an earlier one.
  2. Several montages (`cpStatusChange::applyMontagePartsDisp` 0x53ba50, every frame from `uEnemy::after` 0x8f59f7): clear all 512 bits, then the union over each set bit i of the 64-bit montage bit data, plus montage 70 only with the eyelids flag (enemyFlag 0x400: run-time; not applied, a warning).
  3. Colour from the first-set montage only: `0 <= modelColor < color_num` → `cindex[modelColor * material_num + j]` for each j < `material_num`, specular to cbuffer `0x7B2C216E` floats [40..42], albedo to [1..3] of material `entry.index`; the game's skip test compares pointer distances (unread): apply every entry, with a warning.
  4. 0x010161's montage is its own `EM/EM010161/obj/em/em010161/model/em010161.dme` (the archive list's `RES_ID_MONTAGE`), not `em010160.dme`; its model is `em010160.mod`. Naming the montage file is ENEMY-EXPORT-1's, through the `.ala` route, never by digits.

## Do

1. **Measure first** (a conformance print): `.dme` files and versions (336, all 2); `montage_num`, `montage_max`, `color_num` histograms; over the 336, the parts with a multi-bit `group`, the kind bytes of 2 or more, the type-0 parts; the erosion and bit-table files per class, each N of N already round-tripped.
2. **The reader** in a new `crates/ddon-client/src/montage_em.rs`: `#[resource(class = "rDDOModelMontageEm", ext = "dme", magic = 0x0045_4d44_u32, ps4 = Ps4Route::ViaPc(&...), season2 = V2)]` over the PC image, the data after the header kept as bytes as `Montage` keeps it; the DME `Format` and its `Crossing` in `pc32/montage.rs` beside DMT's, failing closed as DMT's does. Accessors: `parts() -> Result<Vec<Part>, Error>` (parts.rs's `Part`), `montages()` (each `{ id, kind: [u8; 32], model_color }` in file order), `montage(no) -> Option<&[u8; 32]>` by `mindex` with `no % montage_max` and the fallback to `mindex[0]`, `colors()`. Registry lines in `catalog.rs` and `lib.rs`.
3. **The rule:** move the per-part test out of `Montage::visible` in `montage/parts.rs` into one function both classes call (no copy), with the `type == 0` skip and the refusal of a type of 32 or more that the ELF shows; `MontageEm::visible(&self, montages: MontageBits) -> Result<PartBits, Error>` starting from all parts off, each montage applied with PARTS_ON; `MontageBits::of(&BitTable, index, command)` as `cBitCtrl::doBitCommand(index, commandSet)` (0x33520) reads it: the record `getData(index)` (rBitTable vtable slot 17, guarded by slot 19's count), its `mBitData` u64 (@0x8), the command `commandSet` unless that is −1 or 4, then the record's `mCommandType` (@0x10) (report lines 84-86); which index and command a spawned enemy passes is ENEMY-EXPORT-1's, so the canary below takes them as arguments. Check that `.dmt`'s 2,038 files give the same visible parts after the move (the `parts` family's counts unchanged).
4. **Data checks reported as warnings** (each a `conformance:` line with its count): a `mindex` entry outside `montage`; a kind byte naming no PARTS row of its type; a montage id over 63 (outside the bit data); a `cindex` record whose `index` reaches past the model's materials (when the `.dme` lies beside a `.mod`).
5. **Tests** (`crates/ddon-client/tests/montage_em.rs`, synthetic `.dme` files with the schema): rstest rows: no montage; one; a null `mindex` entry with and without `mindex[0]`; a kind byte 255; a type-0 part; a type of 32 refused; a group with one bit and with several; a montage set of none, one and two montages; montage 70; an unknown version kept as `Unknown`; a truncated file refused by name; PC to PS4 and back.

## Files

New `crates/ddon-client/src/montage_em.rs` (and `montage_em/` if it passes 800 lines), `crates/ddon-client/src/pc32/montage.rs` (the DME format), `crates/ddon-client/src/montage/parts.rs` (only to move the shared per-part test down), `crates/ddon-client/src/{lib,catalog}.rs` (registry lines), new `crates/ddon-client/tests/montage_em.rs`, a new `crates/ddon-cli/tests/conformance/enemy.rs` and its line in `conformance/main.rs`'s `families!`, the ratchet constant there. Not `crates/ddon-cli/src/model*`, not `crates/ddon-client/src/montage/color.rs`, not EDIT-DATA-1's or ITEMLIST-1's modules.

## Never

- A part chosen by a mesh or material name (`OBJ_EM_High`, `attach`): only the files' numbers.
- "group = byte + 1" (refuted by ENEMY-EVIDENCE-1).
- A default montage: which montage a spawned enemy shows is ENEMY-EXPORT-1's, marked inferred there.
- No Python, no guessed width.

## Done

- `.dme` **336 of 336 byte for byte** (PC), crossed PC → PS4 → PC; the ratchet lowered by 1.
- Steps 1 and 4's counts, with the multi-bit groups, bytes of 2 or more and type-0 parts per file.
- On named files: `EM/EM010160/obj/em/em010160/model/em010160.dme` with the bit data of `EM/EM010160/obj/em/em010160/params/montageBit.btb` (bits {0}) and `EM/EM010161/obj/em/em010161/model/em010161.dme` with `EM/EM010161/obj/em/em010161/params/montageBit.btb` (bits {0, 10}, 1024 = 1 << 10) each give their parts list; ENEMY-RENDER-RESEARCH-1 §3's lists (montage 0: [0, 1, 4, 5, 6, 7, 9, 10, 16, 21, 22, 25, 26, 29, 30, 31, 32]; montage 10: [100]) came from the refuted reading: a difference is reported with the rule that decides it, never fitted. (All four files exist on the PC rom, checked 2026-12-02.)
- `.dmt`'s visible parts unchanged after the move (the `parts` and `montage_color` families' counts identical).
- `cargo xtask check` green, and the handoff (the API ENEMY-EXPORT-1 will call; the colour step's unread skip test).

Hand back the tip; the coordinator reviews and merges.
