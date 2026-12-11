
All four brief drafts are written: MODEL-1a, MODEL-1b, STAGE-1 and B21's redo. Everything below rests on reading the explorer's main at 20e7ab2 (`git show`), the four running worktrees' `git status`, VERSIONS-1, MOD-WRITE-RESEARCH-1 and one script. I built nothing, ran no conformance and changed no git state.

**Summary**
1. **Parallel work:**
   - MODEL-1a and MODEL-1b can both run now, beside the four running branches.
   - STAGE-1's rLayout and rStageAdjoinList need nothing from XFS-1, so they can start now; only rZone waits for XFS-1 to merge.
   - B21's redo runs after STAGE-1 and never beside CRATES-1.
2. **Derived fields:**
   - Computed now: every count that sizes a list the model holds. The one change from today is rCollision's `NodeNum`, which is copied and checked today.
   - Kept as copied fields until MOD-REFS-1:
     - rModel: `vertex_num`, `polygon_num`, `texture_num`, the bounding volumes and the primitives' vertex and index ranges.
     - rCollision: the BVH `LeafNum`, the parts' ranges and all box geometry.
     - rMaterial: `state_bufsize`, `animation_bufsize`, `state_num` and the offsets into its carried data.
     - rZone's `mContentsListNum` and rLayout's `mSetInfoNeedNums`.
3. **Helper gaps:**
   - No core type for a fixed NUL-padded name. rModel's 128-byte `MATERIAL_NAME` needs one; make it module-local, since rMaterial's `rpath` keeps its fill bytes and is a different thing.
   - No `FieldType` for `Option<T>` (rModel's optional joints). This is the same gap TEXTURE-1 has.
   - No fallback when an embedded version is unknown but the file's top version is known. This hits rCollision's BVH header, rObjCollision's three tables and rZone's XFS. No file is affected today.
4. **B21:** the 37 extensions that need their own module (4,308 files) cut into four batches:

   | Batch | Classes | Files |
   |---|---|---|
   | 1 | 3 | 1,681 |
   | 2 | 5 | 1,581 |
   | 3 | 12 | 1,018 |
   | 4 | 17 (all tiny) | 28 |

   Before those batches comes a first package with 7,316 files: the 19 generated "framed" tables (5,262 files, `sal` removed) plus rLayoutGroupParamList (2,054).
5. **Not verified:** the conformance baselines come from earlier receipts and the VERSIONS-1 census, and were not measured on 20e7ab2.

---

# EXPLORER-NEXT-2: MODEL-1a, MODEL-1b, STAGE-1 and B21's redo (037 B29, B21)

## Version variants (VERSIONS-1)

Every class has exactly one version word in the client except rStageAdjoinList.

| Class | Magic | Version (as the module reads it) | Files | Citation |
|---|---|---|---|---|
| rModel | `MOD` | u16 210 | 14,048 | 0x11d7b1a compares magic and version as one 48-bit word |
| rCollision | `SBC` + 1 unchecked byte | u32 2,011,120,600 | 3,350 | `cmp eax, 77DF43D8h` at 0x1b95a0a |
| rMaterial | `MRL` | 34 (u32 today) | 14,122 | 0x11d3a2f |
| rObjCollision | `COL` | u16 110, plus rCollNode's embedded 110 | 1,383 | 0x6b1104 |
| rLayout | `lot` | u32 117 | 13,648 | 0x693ed0 |
| rZone | `zon` | u32 2,016,020,100 | 3,141 | 0x1220099 |
| rStageAdjoinList | `SAL` | V4 (season 2) and V3 (`Other(3)`) | 289 + 8 | V4 at 0x6f15aa; V3 from build 02000004's load at 0x6A7C80, a lead |

Each class gets its season 2 variant plus `Unknown`; rStageAdjoinList gets both V4 and V3.

Two current checks look like refusals but are not version refusals:
- rCollision's "Version less its last two digits" check, and its grid (type 2) refusal: no file has a grid, and no layout is cited.
- rLayout's refusal of a set-info kind past the table's 27: there is no layout for such a kind.

rMaterial's `shader_version` is not refused today, and the draft keeps it that way.

## Helpers missing (findings)

- **MODEL-1a:**
  - No fixed-size NUL-padded text type for `MATERIAL_NAME` (128 bytes); make it module-local, by the rule of two.
  - No `Option<T>` `FieldType`, shared with TEXTURE-1. Use TEXTURE-1's once it merges, otherwise add it.
  - The `record.rs` interpreter is replaced by seven typed records. `NodeBinaryOptimize` keeps its 11 trailing bytes as the file holds them, not as `Zeros`.
- **MODEL-1b:**
  - None. `RelOffset` with `RelBounds` replaces `image.rs`, and `TEXTURE_INFO`'s union is chosen by `dti`.
  - An embedded rTbl2 `Unknown` would read to the end of the file, so an embedded table of another version stays refused and named.
- **STAGE-1:**
  - None in core.
  - rLayout's 27 classes become nested records (`#[field(record)]`) with an enum keyed by kind.
  - It is the last user of `tbl2::{Field, Kind, Value, read_record, write_record}` and `tbl2/value.rs`, so STAGE-1 removes them.
  - `Xfs::read_from`/`write_to` go once rZone reads XFS-1's binrw graph.

## Conformance counts to keep

- rModel: 14,048 round trips and crossings.
- rCollision: 3,350 (`Direct` route).
- rMaterial: 14,122 round trips and crossings.
- rObjCollision: 1,383.
- rLayout: 13,648.
- rZone: 3,141 (PS4 stays `Refused`).
- rStageAdjoinList: 297, new.
- Each class joins `VERSIONED`.

## Allowlist entries that go

- **MODEL-1a:** `model.rs`, `collision.rs` and `record.rs` from test-module (`record.rs` is deleted).
- **MODEL-1b:** `material.rs` and `obj_collision.rs` from test-module; `pc32/material.rs` and `pc32/material/animation.rs` from provenance.
- **STAGE-1:** `stage_layout.rs` and `zone.rs` from test-module.

## Shared files and running branches

- XFS-1 (`core-1`) has uncommitted changes in `catalog.rs`, `document.rs`, `docs_check.rs`, `conformance.rs`, `tests/catalog.rs` and the XFS files.
- SNGW-1 has changes in `catalog.rs`, `lib.rs`, `Cargo.toml` and the lockfile.
- MOTION-1 has started on `montage.rs` and `scheduler.rs`.
- TEXTURE-1 has no changes yet.

The new packages touch those shared files only additively: one registry line each, a `VERSIONED` entry, the allowlists, and `lib.rs`'s module list.

Two ordering points:
- MODEL-1b deletes `image.rs` only after MOTION-1 merges, because montage and scheduler still use it on main.
- STAGE-1's rZone step waits for XFS-1 to merge.

## B21 batches

The input is `b21_batches.txt` (census joined to the list); the class tables are in the B21 redo draft.

Notes on the batches:
- Four classes in batches 3 and 4 carry a `TBL` magic and a `getDataVersion` (rEmEffectTable, rShopGoods, rActorLight, rOmParam, 152 files). Try the rTbl2 generator on them first.
- rSky's version word is unmeasured; rStarCatalog, rSoundCurveSet and rSoundDirectionalSet have weak citations.
- rMagicCommandList and rAIPawnAutoMotionTbl check no version, so they are struct resources without a `season2` variant.
- rDDOModelMontageEm probably needs a PC-to-PS4 crossing, like rDDOModelMontage.

Left after B21: the 34 extensions where the generator stops (1,621 files), and 6 extensions with no class in the DTI table (159 files), two of which VERSIONS-1 does name.

## Least sure of

- Whether rLayout's 27 typed classes fit beside rZone and rStageAdjoinList in one 3-hour package. Splitting STAGE-1 into rLayout plus `sal` now, and rZone after XFS-1, is the fallback the draft already allows.
- rStageAdjoinList's `Same` PS4 route: inferred from its stream reader having no pointers, not compared on a PS4 file.
- Whether the derived `FieldTable` rows for rLayout's nested records match docs-check's page orders.

Files are in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/`:
- explorer-next-2/brief-draft-model-1a.md
- explorer-next-2/brief-draft-model-1b.md
- explorer-next-2/brief-draft-stage-1.md
- explorer-next-2/brief-draft-e3g-redo.md
- scripts/explorer-next-2/b21_batches.py
- scripts/explorer-next-2/b21_batches.txt — run as `python -X utf8 -I b21_batches.py <unread_classes.txt> <versions-1 report.md>`; the input list `unread_classes.txt` is in PREP-EXPLORER-NEXT's script folder.
