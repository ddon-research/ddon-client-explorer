# EFL-REACH-1: rEffectList's reach census, and P6–P8 re-cut (B2701)

Lead count: 0 by itself (LEAD-037-FINAL's P3). It sizes P6–P8, the packages that take 296 to 297.

## The census

- **Code:** the explorer's commit c8be24f on branch `efl-reach-1`, in `crates/ddon-client/tests/conformance/effect_list.rs` with `effect_list/{reach,table}.rs`. It is a milestone row (`#[ignore]`), so it runs only when the whole suite does.
- **Command:** `DDON_CLIENT_DIR='D:\DDON_02030004\nativePC' cargo test --release --locked -p ddon-client --test conformance -- --ignored every_effect_list_buffer --nocapture`. It takes 127 s.
- **The struct table** (`table.rs`, 73 `EFL_*` structs) holds each struct's DWARF size and the offsets it holds. It was read once from `rEffectList.h`'s DWARF member offsets by `scripts/efl-reach-1/efl_table.py`. The sizes agree with the earlier census's most common record gaps: GENERATOR 0xc0, BILLBOARD 0x1a0, MODEL 0x140, POLYGON 0x1f0, MOVE_ADD/MUL 0x50, MOVE_PATH_CHAIN 0x110, PRIM_MODEL 0x260, LIFE_FRAME 0x10 and others.
- **What the walk follows:**
  - the index (`EFL_INDEX[ListNum]`) and the joint index after it;
  - the four head offsets;
  - each record at its size, by its kind's type code (`GENERATOR_TYPE`, `PARTICLE_TYPE`, `LIFE_TYPE`, `MOVE_TYPE`);
  - every offset a record holds, counted from the record's start: the offset members named by a getter's return type, and 3 (`Keyframe…ParamOffset` in `EFL_PARAM_LEVEL_CORRECTION` and `EFL_PARAM_TEX_SCROLL`) by their member name alone;
  - the keyframe blocks. A block's key width is not stated by any record. The census counts which of `nEffect`'s widths (8, 12, 20, 28) fill the span up to the next reached byte.
- **Input:** all 17,181 loose files and all 17,181 archive entries. The two sets give the same line for line on every count. Every file reads.

| Measure (each set) | Count |
|---|---|
| Buffer bytes | 111,196,592 |
| Typed (index, joint index, records, paths, keyframe index words) | 108,950,354 (97.98 %) |
| Keyframe keys (a width fills the span) | 994,328 (0.89 %) |
| **Unreached** | **1,251,910 (1.13 %)** |
| Distinct records typed | 50 kind and struct pairs; no type code left untyped |
| Files with a record two references share | 14,717 |
| Offsets where two references give two structs | 30 |
| Records whose bytes recur at a second offset | CULLING 6,425, LEVEL_CORRECTION 4,687, TEX_SCROLL 3,694, TEX_SCROLL_BASE 2,399, PAT_ANIM 758, others under 300 each |

**Shared records are written once.** A record that two index entries name lies once in the buffer: 26,244 generators, 21,315 life frames and 10,576 move-commons are shared. The writer does not always share, though: thousands of sub-records repeat a record's bytes at another offset. So sharing is the file's choice, and it cannot be derived. The offsets stay typed integers checked against record positions, as LEAD-037-FINAL said, and the writer keeps the read layout.

## Finding: the bytes "after the index" are a joint index

The 16, 32 or 48 bytes after the index, in every file, are `EFL_JOINT_INDEX[ListNum]`: one `u32` `JointParamOffset` for each entry, counted from the buffer's start, which names an `EFL_JOINT` (0x70). An example is `effect_common/effect/efl/cm/cm000/l_cm000_04.efl`: the word 0x320 names a joint with Scale 1/1/1, ParentNo −1 and identity quaternions.

- What is left after that table is zeros padding it to the 16-byte line: 7,427 files, 58,256 bytes (4, 8 or 12 bytes each).
- `UnitJointParamOffset` names one `EFL_JOINT` directly, not a table.
- With these two read, the unreached bytes fell from 14,799,236 (first run, logged in `census.log`'s first section) to 1,251,910. The earlier unreached bytes after the moves (11.6 MB) were the joints.

**Open on the joints:** 27,599 joint-index words lie past their buffer, so not every word is an offset. The walk types the in-range words as joints anyway. That gives the overlaps it counts (8,691 generators, 1,891 joints, 872 life frames, 573 move-muls) and the joint keyframe offsets with no fitting width (Angle 1,532, Scale 1,533, Ofs 1,296). The 97.98 % typed is therefore an upper bound until the joint table is read from its reader: `rEffectList::getJointParam(EFL_INDEX*)`, and how `EFL_INDEX::JointIndex` selects the word.

## The unreached bytes by place, and a ruling for each

| Place | Regions | Bytes | Shape measured | Ruling proposed |
|---|---|---|---|---|
| After `EFL_PARTICLE_POLYLINE`, by `LineType` | 9,842 | 894,877 | 1 FIX: 144 (1,565); 2 FIX_END: 16 (761, zeros); 3 CHAIN: 144 = 0x90 (121); 4 LENGTH: 80 = 0x50 (6,971); 5 CLOTH: 192 = 0xc0 (27); 6 ZIGZAG: 176 = 0xb0 (231) | **Typed from its reader**: the `getParam()` struct the `LineType` (and `ClothType`) selects, placed after the record. FIX is `EFL_PARAM_LINE_FIX` (0x70) plus `getLineOfs()`'s vectors. |
| After `EFL_PARTICLE_LINE` | 11 | 1,584 | LineType 1: 144 | Typed from its reader, as above. |
| After `EFL_PARTICLE_FILTER`, by `FilterType` | 718 | 88,128 | 0: +128 (RADIAL_BLUR 0xe0); 1: +48 (COLOR_CORRECT 0x90); 2: +80 (GOD_RAYS 0xb0); 3: +32 (BLOOM 0x80) | **Typed from its reader**: the subclass the `FilterType` selects (each size checks exactly). |
| After `EFL_PARTICLE_LENS_FLARE`, by `LensFlareNum` | 81 | 80,640 | N × 32 (57 → 1,824, 20 → 640, 1 → 32) | **Typed from its reader**: `getLensFlareIndex()`, `LensFlareNum` `EFL_PARAM_LENS_FLARE`s after the record. |
| After `EFL_PARAM_TEX_SCROLL_BASE` | 2,629 | 126,192 | 48 bytes each | **Typed from its reader**: `EFL_PARTICLE_MODEL::getSubTexScrollParam` (it is 48 more, so not a plain BASE). If no reader reads the 48 bytes, as read (R13). |
| After the joint index | 7,427 | 58,256 | zeros, to the line | **Fill (R2)**, derived from `ListNum`. |
| After `EFL_PARAM_LEVEL_CORRECTION` | 36 | 1,248 | its `KeyframeRangeParamOffset` keys | **Typed from its reader** (its keyframe evaluator). |
| After `EFL_PARAM_TEX_SCROLL` | 12 | 384 | keys of `KeyframeTexScrollU/V` | Typed from its reader. |
| After a keyframe index (no width fits) | 5 | 203 | — | Typed from its reader. |
| After `EFL_JOINT` and `EFL_PARAM_ANGLE_RANGE` | 4 | 398 | — | Joint table first (above), then re-measure. |

**Keyframe key widths:**
- One width alone fills the span in 16,445 blocks: Intensity 12 (8,238), Color 12 (3,915), Scale 12 (1,410), ModelScale 28 (592) and Rot 28 (432).
- Two widths fit in 2,393 blocks: 8 or 12 (Color 1,252, Intensity 702, PatNo 300).
- None fit in about 4,400 blocks, almost all of them the joint's.

Each member's evaluator (`calcKeyframeU32`, `F32`, `Color`, `Vector2`, `Vector3`) comes from its caller, one read per member. The census's widths are leads, never the type.

## P6–P8 re-cut

All three share `effect_buffer.rs` with rEffect2D, so they run as one lane. Each one's gate is the explorer's `cargo xtask check` with `conformance effect`, plus this census, rerun as the row that proves its new types: every file reads and writes back.

| Package | Content | +count | Files | Budget |
|---|---|---|---|---|
| **P6 EFL-EDIT-1** | The buffer's skeleton. The index, the joint index (with one IDA read: `getJointParam` and `JointIndex`) and the head records. Records kept as typed offsets checked against record positions, sharing kept as read. Typed records: `EFL_GENERATOR`, `EFL_LIFE_*` (4), `EFL_MOVE_*` (8), `EFL_UNIT`, `EFL_JOINT`, and the sub-records `BOUNDARY`, `CULLING`, `LEVEL_CORRECTION`, `COLL`, `SUB_EFFECT`, `ANGLE_RANGE` and `RPATH`. The particles stay bytes per record. | 0 | `ddon-schema/src/effect_list.rs` and `effect_list/{index,records}.rs`, `effect_buffer.rs` (a buffer-relative placement beside `place`), a conformance row | 2 h 30 |
| **P7 EFL-EDIT-2** | The particles: 22 structs (BILLBOARD to TRAIL) at their sizes. The selected tails: `LineType`/`ClothType` → CHAIN, LINE_FIX (+ LineOfs), FIX_END, LENGTH, ZIGZAG, CLOTH_CHAIN/CURVE/ZIGZAG/STRAIGHT; `FilterType` → the four filters; `LensFlareNum` × LENS_FLARE. Also `TEX_SCROLL(_BASE)`, `PAT_ANIM` and `SHADE_LIGHT`. | 0 | `effect_list/particle.rs`, `effect_list/line.rs` | 2 h 30 |
| **P8 EFL-EDIT-3** | The keyframe blocks typed by their evaluators: one IDA place, one caller read per member, about 25 members. The R2 fill of the joint index, the TEX_SCROLL_BASE tail and the R13 residue with its census in the doc. `params` stops being opaque. | **+1 (297)** | `effect_list/keys.rs`, the class's doc, the census row's asserts | 2 h 30 |

P6 and P8 each need an IDA read, so both go to an IDA place; P7 needs none. If P6's joint read shows the table holds non-offsets by design, P6 keeps those words as read (R13), with a census.

## Evidence

- Census log, cut to its lines: `../scripts/efl-reach-1/census.log`. The first section is the run before the joint index was read; the second is the committed walk.
- Table script: `../scripts/efl-reach-1/efl_table.py`, run as `python -X utf8 -I efl_table.py rEffectList.h table.json table.rs`.
- Headers: `D:/ddon-data-s2/recompilation/src/XFramework/rEffectList.h` and `nEffect.h`, and `MT/MtEaseCurve.h`.
