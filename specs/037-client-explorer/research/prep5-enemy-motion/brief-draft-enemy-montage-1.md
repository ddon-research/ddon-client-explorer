Slots: none.

# Brief: plan-ENEMY-MONTAGE-1: rDDOModelMontageEm (`.dme`) read byte for byte, and the parts an enemy's montages draw (037 B74)

Role: implementer, plan-ENEMY-MONTAGE-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none for you. The apply rule (step 4) waits for ENEMY-MONTAGE-EVIDENCE-1 (PREP5-ENEMY-MOTION gap G2, an `-ida` researcher, report `research/enemy-montage-evidence-1/report.md`); steps 1–3 and 5 do not. If G2 has not reported when you reach step 4, end with steps 1–3 and the handoff.

Usage: the user wants enemies exported as the game draws them (B75). ENEMY-RENDER-RESEARCH-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enemy-render-research-1/report.md` §1, §3, §5) showed that an infected enemy's growths are model parts chosen by its `.dme` montages, and the explorer has no `.dme` reader ("no class the schema reads").

## Where you work

A new explorer worktree, disjoint from the core lane (MODEL-EFFECT-PATH-1 in `core-1`) and the motion lane (`motion-1`), branched from main **after PARTS-DISPLAY-1 has merged** (its `montage::parts::{Part, PartBits}` are this package's types): `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/enemy-1 -b enemy-montage-1 main`. If PARTS-DISPLAY-1 has not merged, start from main for steps 1–3 and rebase onto main once it has, before step 4. `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/enemy-1`. Scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/enemy-montage-1/`. ENEMY-EXPORT-1 follows you in this worktree. Never push; never write into `D:/DDON_02030004` or `D:/ddon-data-s2`.

The explorer's `AGENTS.md` is binding (domain on bytes; a layout cites its source by header or function: `rDDOModelMontageEm.h`, `rDDOModelMontageEm::load`, `rDDOModelMontageEm::applyCore`; comments as the code is now; tests in `tests/`, rstest tables; no Python; no `unwrap`). Gate: `cargo xtask check`, then conformance (release, `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`).

**Ownership:** PC32-TABLES-1's draft (`research/prep4-readers/brief-draft-pc32-tables-1.md` item 2) also names `.dme`. This package takes it; the coordinator removes item 2 from that draft before it is briefed.

## What exists

- `crates/ddon-client/src/montage.rs` (rDDOModelMontage, `.dmt`) and `crates/ddon-client/src/pc32/montage.rs`, whose `Format` (magic, version, leading u32s, pointers, the u32s that count PARTS, MONTAGE and `mindex`) is built for a second format.
- After PARTS-DISPLAY-1: `crates/ddon-client/src/montage/parts.rs`: `Part { no, part_type, group, flg }` (PARTS, 12 bytes), `PartBits`, `Montage::{parts, montage, hide, visible}`, the `.dmt` rule of `rDDOModelMontage::applyCoreParts`: skip `type == 0` and a `no` this pass hid; `k = ((u8*)kind)[type]`; 255 hides; else drawn iff `(group >> (k & 31)) & 1` (EQUIP-DISPLAY-EVIDENCE-1 §1).
- The erosion tables are read already (rTbl2, `crates/ddon-client/src/tbl2/classes.rs`): `rErosionSmallInfoRes` (`.eroSmall_info`, V4), `rErosionSuperInfoRes` (`.eroSuper_info`, V4), `rErosionInfoRes` (`.reg_info`, V2), `rErosionRegion` (`.reg_ersion`, V6); and `rBitTable` (`.btb`, V2: `cBitTable { mBitData: u64, mCommandType: u32 }`), which holds `montageBit.btb` and `collisionBit.btb`. B74's "readers for the erosion tables" is therefore a conformance count here, not a reader.

## The facts

- **The layout** (`rDDOModelMontageEm.h`, the class page `D:/ddon-data-s2/docs/reference/resource-classes/model-and-mesh/rDDOModelMontageEm.md`; the PC widths from the reconstructor harness's `C:/ddon-dwarf-reconstructor-rust/crates/reconstructor-harness/src/pc32/montage.rs`, facts to copy, never a dependency): magic `DME\0` (0x454d44), `DATA_VERSION` 2. `HEADER`: `magic`, `version`, `parts_num`, `montage_num`, `montage_max`, `color_num`, `material_num`, then the offsets `parts`, `mindex`, `montage`, `cindex`: PC 7 u32 + 4 u32 offsets from +0x1c (0x2c); PS4 7 u32, padding, 4 pointers from +0x20 (0x40). `PARTS` as `.dmt`'s (12 bytes). `MONTAGE` 0x28: `kind` u32[8], `id` u32, `modelColor` s8, `dummy` s8[3]. `COLOR_INFO` 0x30: `specular` MtVector3, `albedo` MtVector3, `index` u32, `padding` u32[3]. No hide, sound or body tables. `rDDOModelMontageEm::load` (0x65f730) adds the buffer's address to the four offsets and to each non-zero `mindex` entry. 336 loose files (the class page, Files row).
- **What the game applies** (leads from the bundle `C:/ddon-dwarf-reconstructor-rust/output_2026-12-01_024_merge900/shared/cpStatusChange.cpp`, approximate bodies: G2 confirms them):
  - `cpStatusChange::applyMontagePartsDisp` (0x53ba50): clears eight u64 at the owner's +0x144..+0x17c (inferred: the 512 part bits), then for each `idx` 0..63 whose bit is set in `mMontageBitCtrl.getBitData()` calls `applyMontage(owner, idx, PARTS_ON, false)`, and montage 70 when `mFlgEyelidsMontage`.
  - `cpStatusChange::applyMontageFirstSet(montage)` (0x53bc70): `applyMontageFirstSet(owner, montage)`, then ORs `1 << (montage & 63)` into the bit data.
  - `cpStatusChange::setEmMotageBit(rBitTable*)` (0x53c040, proven): `mMontageBitCtrl.setResource`.
  - `rDDOModelMontageEm::applyCore` (0x65f210–0x65f671), `applyMontage` (0x65f1b0) and `applyMontageFirstSet` (0x65f680) are stubs in the bundle: G2 reads them.
- **The research's reading** (ENEMY-RENDER-RESEARCH-1 §3, §6, inferred on 3 files): one kind byte per part type; "group = byte + 1". The `.dmt` rule (bit `k & 31` of `group`) gives the same answer only where each group is a single bit; step 2 measures which rule the data supports, and G2 decides.

## Do

1. **Measure first** (a conformance print): `.dme` files (336 expected), their versions; `montage_num`, `montage_max`, `color_num` histograms; the kind bytes other than 255 and 0; the erosion and bit-table files per class (the research counted 14 + 8 + 8 + 3 (measured: ENEMY-RENDER-RESEARCH-1 §5, row 2); name which class each is), each N of N already round-tripped.
2. **The data test of the two readings:** over every `.dme`, for each montage and each kind byte k ≠ 255: whether some PARTS row of that type has `group == k + 1`, and whether some row has bit `k & 31` of `group` set; and the PARTS rows whose `group` has more than one bit. Print each count.
3. **The reader** in a new `crates/ddon-client/src/montage_em.rs`: `#[resource(class = "rDDOModelMontageEm", ext = "dme", magic = 0x0045_4d44_u32, ps4 = Ps4Route::ViaPc(&…), season2 = V2)]` over the PC image, the data after the header kept as bytes as `Montage` keeps it; the DME `Format` and its `Crossing` in `pc32/montage.rs` beside DMT's, failing closed as DMT's does. Accessors: `parts() -> Result<Vec<Part>, Error>` (PARTS-DISPLAY-1's `Part`), `montages()` (each `{ id, kind: [u8; 32], model_color }` in file order), `montage(no) -> Option<&[u8; 32]>` by `mindex` (G2 says whether `no % montage_max` and the fallback to `mindex[0]` apply as in `.dmt`), `colors()`. Registry lines in `catalog.rs` and `lib.rs`.
4. **The rule (after G2):** `visible(&self, montages: MontageBits) -> Result<PartBits, Error>` where `MontageBits` is the u64 of montage indices `applyMontagePartsDisp` walks (plus 70 when asked), starting from all parts off, each montage applied with G2's `PARTS_ON` rule. If G2 shows `applyCore`'s per-part test is `applyCoreParts`'s, move that test from `montage/parts.rs` into one function both call (no copy); otherwise write the Em rule with its function cited. `montage_bits(&BitTable) -> MontageBits`: which `cBitTable` record `cBitCtrl` reads comes from G2; until then the accessor is not written.
5. **Data checks reported as warnings** (each a `conformance:` line with its count): a `mindex` entry outside `montage`; a kind byte naming no PARTS row of its type under the rule step 4 uses; a montage id over 63 (outside the bit data); a `cindex` record whose `index` reaches past the model's materials (when the `.dme` lies beside a `.mod`).
6. **Tests** (`crates/ddon-client/tests/montage_em.rs`, synthetic `.dme` files with the schema): rstest rows: no montage; one; a null `mindex` entry; a kind byte 255; each kind byte class step 2 found; a group with one bit and with several; a montage set of none, one and two montages; montage 70; an unknown version kept as `Unknown`; a truncated file refused by name; PC to PS4 and back.

## Files

New `crates/ddon-client/src/montage_em.rs` (and `montage_em/` if it passes 800 lines), `crates/ddon-client/src/pc32/montage.rs` (the DME format), `crates/ddon-client/src/montage/parts.rs` (only to move the shared per-part test down, after G2), `crates/ddon-client/src/{lib,catalog}.rs` (registry lines), new `crates/ddon-client/tests/montage_em.rs`, a new `crates/ddon-cli/tests/conformance/enemy.rs` and its line in `conformance/main.rs`'s `families!`. Not `crates/ddon-cli/src/model*`, not `crates/ddon-client/src/montage/color.rs` (MONTAGE-COLOR-1's).

## Never

- A part chosen by a mesh or material name (`OBJ_EM_High`, `attach`): only the files' numbers.
- The research's "group = byte + 1" as the rule before G2 or step 2's data supports it.
- A default montage: which montage a spawned enemy shows is ENEMY-EXPORT-1's, marked inferred there.

## Done

- `.dme` **336 of 336 byte for byte** (PC), crossed PC → PS4 → PC.
- Steps 1, 2 and 5's counts.
- After G2, on named files: `EM/EM010160/obj/em/em010160/model/em010160.dme`'s montage 0 draws parts **[0, 1, 4, 5, 6, 7, 9, 10, 16, 21, 22, 25, 26, 29, 30, 31, 32]** and montage 10 draws **[100]** (measured: ENEMY-RENDER-RESEARCH-1 §3, from the inferred reading: a difference under the ELF's rule is reported with the rule that decides it, never fitted); its `montageBit.btb` gives the bit data 0 and the Fighter's (`EM/EM010161/obj/em/em010161/params/montageBit.btb`, beside its own `model/em010161.dme`; its archive's model is `em010160.mod`) 1024 = 1 << 10 (measured: §1, Parameters).
- `cargo xtask check` green, and the handoff (the API ENEMY-EXPORT-1 will call; what G2 left open).

Hand back the tip; the coordinator reviews and merges.

## The ELF's rule: ENEMY-EVIDENCE-1 (037 B118, done 2026-12-02; added by the coordinator, replaces the inferred rules above)

Report `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enemy-evidence-1/report.md` Part 2. `rDDOModelMontageEm::applyCore` 0x65f210 runs the `.dmt` rule: **a part shows when bit `(kind byte number p.type) & 31` of `p.group` is set** (0x65f44c-0x65f458, `shl r12d,cl; and r12d,[rax]`; the OFF loop `bt` at 0x65f368). "group = byte + 1" is refuted: it agrees only where every group is 1 or 2 and every byte 0 or 1, as on the 3 raw files. Drop the step that measures both rules and lets the evidence decide: implement this one, and report per file the parts with multi-bit groups, bytes 2 or more, and type 0.

1. One montage m: 512 zero bits and `done[512]`; `k = m % montage_max`, `mindex[k]` null → 0, that null too → nothing. For each PARTS entry in file order: skip when `done[p.no]` or **`p.type == 0` (type 0 never takes part)**; `b = kind_bytes[p.type]` (the 32 kind bytes little-endian; refuse a type of 32 or more); `b == 0xff` → skip (with PARTS_SET: clear the bit and mark `done`); else bit `b & 31` of `group` set → visible. PARTS_ON keeps earlier bits and never clears; later entries with the same `no` overwrite earlier ones.
2. Several montages (`cpStatusChange::applyMontagePartsDisp` 0x53ba50, every frame from `uEnemy::after` 0x8f59f7, confirmed): clear all 512 bits, then the union over each set bit i of the 64-bit montage bit data, plus montage 70 only with the eyelids flag (enemyFlag 0x400: 4 ids, run-time; not applied, a warning).
3. Colour from the first-set montage only: `0 <= modelColor < color_num` → `cindex[modelColor * material_num + j]` for each j < `material_num`, specular to cbuffer `0x7B2C216E` floats [40..42], albedo to [1..3] of material `entry.index` (not `48 * c`; the game's skip test compares pointer distances, unread: apply every entry, a warning).
4. **Correction:** 0x010161's montage is its own `obj\em\em010161\model\em010161.dme` (the archive list's `RES_ID_MONTAGE`), not `em010160.dme`; its model is `em010160.mod`. Name the montage file through the `.ala` route (ENEMY-EXPORT-1), never by digits.
5. Acceptance adds: over the 336 `.dme`, the counts of multi-bit groups, bytes 2 or more and type-0 parts, and the parts lists for em010160 and em010161 with N = 0 (bits {0} and {0, 10}).
