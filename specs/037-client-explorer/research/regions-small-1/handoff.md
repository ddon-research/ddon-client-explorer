# Handoff: plan-REGIONS-SMALL-1 (037 B2094, plan-P6, the small classes first)

2026-12-04, 06:08Z to 07:55Z (1 h 47 of the 3-hour box). State: **cut short: rDDOModelMontage
(the sixth class) is left**, with its layout measured below. Five of the six classes are no
longer framed. The lead number moves by 0, as briefed; plan-P6's count, **classes framed,
moves 8 → 3**.

## The tip

- Lane `D:/ddon-client-explorer-wt/font-read-1`, branch `regions-small-1`, tip `e4accad`,
  four signed commits (`%G?` = `G`) on main `80b83c7`. Main has not moved since the branch
  was made, so the tip holds it: `git merge-tree --write-tree main HEAD` =
  `e48bdb35bea5cebfb5ae5090324f72061ba44a87`, clean.

| Commit | Class | What |
|---|---|---|
| `ff0dc6c` | rSoundDirectionalSet, rSoundCurveSet | elements and curves are fields |
| `3d51400` | rRigidBody | each geometry's parameters are fields |
| `47ed435` | rDDOModelMontageEm | PARTS, mindex, MONTAGE and cindex are fields |
| `e4accad` | rArchiveListArray | the paths and node arrays are fields |

## Per class: the fields, `verify` N of N, the level

`verify` from the release CLI on the tip, `D:/DDON_02030004/nativePC/rom`:

| Class | Files | verify (read, round trip) | Level before → after | Region bytes before |
|---|---|---|---|---|
| rSoundDirectionalSet | 1 | 1 of 1, 1 of 1 | framed → load-deep | 72 |
| rSoundCurveSet | 1 | 1 of 1, 1 of 1 | framed → load-deep | 7,464 |
| rRigidBody | 83 | 83 of 83, 83 of 83 | framed → load-deep | 32,688 |
| rDDOModelMontageEm | 336 | 336 of 336, 336 of 336 | framed → load-deep | 520,128 |
| rArchiveListArray | 256 | 256 of 256, 256 of 256 | framed → load-deep | 2,311,436 |
| rDDOModelMontage | 2,038 | unchanged | framed | 7,593,120 |

Carried files stay 0 for every class.

- **rSoundDirectionalSet** (`rSoundDirectionalSet::save` writes, per curve with elements,
  `mElementNum` `Element`s): `elements: Vec<DirectionalElement>` (`mAngle`, `mValue`), as many
  as the sum of `mElementNum` over the curves with an `mpElementData`; `mpElementData` stays
  an offset from the first element. A model whose element count is not that sum is not
  written (`ELEMENT_COUNT`); a file with an element short is `Truncated`, one over `Trailing`.
- **rSoundCurveSet** (`rSoundCurveSet::save`): `curves: Vec<Curve>`, `CurveNum` of them, each
  `mElementNum` (computed), `mMaxDistance`, `mZeroDistValue`, `mMaxDistValue` and its
  `Element`s (`mDistance`, `mValue`); the `Curve*` references stay offsets from the first
  curve. Curves of another number than the references are not written (`CURVE_COUNT`).
- **rRigidBody** (`rRigidBody::loadCore` hands the parameters out by `Type`):
  `parameters: Vec<GeometryParameters>`, one per geometry: 4 `f32`s for type 5, 7 for 6 and
  9, 15 for 8, and for 10 three `f32`s and a path to its NUL padded to a whole `f32`; none for
  another type. `NumParameter` is computed; a file whose `NumParameter` is not the
  geometries' sum is refused (`NUM_PARAMETER`), a model whose parameters do not match their
  geometry's type is not written (`PARAMETER_SHAPE`), a non-zero byte after a path's NUL is
  refused. The 83 files hold types 8 (532), 9 (19), 5 (6) and 6 (5), no type 10, and every
  file's parameters are exactly the geometries' (`scripts/rbd.py`, `rbd.out.txt`).
- **rDDOModelMontageEm**: `parts: Vec<Part>`, `mindex: Vec<Option<u32>>` (the number of the
  `MONTAGE` an entry points to), `montages: Vec<MontageRecord>`, `cindex: Vec<ColorInfo>`;
  the counts and the four offsets are computed. The layout is the files' own: `PARTS` at the
  16-byte boundary after the header, `mindex` and the `MONTAGE`s straight after, `cindex` at
  the next 16-byte boundary, zeros between. All 336 files follow it (`scripts/dme2.py`:
  `rule 11111 336`, `gap zero 336`). A file whose offsets name another layout is refused
  (`Unexpected`, by the offset's name), as are a `mindex` entry that points to no `MONTAGE`
  (`NO_MONTAGE`), a non-zero padding byte, and `cindex` records of another number than
  `color_num * material_num` (`COLOR_COUNT` on write). The accessors `parts()`, `montages()`,
  `mindex()` became fields; `colors()` and `color_set()` now return slices; `MindexEntry` is
  gone (an entry outside the montages no longer reads). `montage::parts::Part` gained its
  binary form.
- **rArchiveListArray**: `data: Vec<ListBlock>`, the blocks in file order, each a
  `Path(Text)` (to its NUL) or `Nodes(Vec<ArchiveListNode>)` (`mSearchId`, `mTagId`,
  `mResId`, `mpDbgResData`, 0x18 bytes); the tags keep their offsets. The files lay the
  blocks out two ways (122 files path then nodes per tag, 134 every node array first) and
  half of them out of their tags' order (`scripts/ala.py`), so the blocks keep the file's
  order. The blocks the tags point to cover the data with no gap or overlap in all 256
  files; a file whose do not is refused (`BLOCKS`), and a model whose blocks the tags do not
  point to in order is not written. `ArchiveList::arc_path` now returns `Option<&Text>`, and
  `ArchiveList::nodes` is new. The verify ledger's tests (`verify_levels.rs`,
  `verify_entries.rs`) took rArchiveListArray as their framed class; they take rMotionList
  now.

Rows: each class has unit rows for its fields, its round trip in both layouts and each
refusal named above (`crates/ddon-client/tests/{sound_set,rigid_body,montage_em,
archive_list}.rs`), and a conformance row over named files that reads the fields and writes
back: `tables::the_sound_curve_sets_give_their_elements_and_write_back`,
`tables::a_rigid_body_file_gives_each_geometry_s_parameters_and_writes_back`
(`om513000.rbd`), `tables::an_object_s_archive_is_named_by_its_archive_list` (now also its
nodes and the write-back) and the enemy rows over `em010160.dme` and `em010161.dme` (now also
the write-back).

## The lead line

- Before (main `80b83c7`): `lead: classes read 285 of 291; classes writing back 285; files
  carried 0; classes framed 8`.
- After (tip `e4accad`): `lead: classes read 285 of 291; classes writing back 285; files
  carried 0; classes framed 3`.

## Gates

| Gate | Result | Seconds |
|---|---|---|
| `cargo xtask check` | exit 0 (coverage: workspace 87.9%, ddon-client 90.5%) | 386 wall (coverage 359) |
| `cargo xtask conformance tables enemy montage_color parts` | 13 passed, 3 milestone rows left | 44.6 wall (tests 0.03; 41.7 with the debug build) |
| release `verify <rom>` | exit 0 | 132 (a loaded machine) |
| release build after the `ddon-client` changes | exit 0 | 578 and 576 |
| rows, per class (`cargo test -p ddon-client --test …`) | 36, 28, 57 and 30 passed | under 0.2 each |

The unfiltered `conformance` was not run. Earlier on the branch: `verify` on main 66 s,
after four classes 97 s (lead `classes framed 4`).

## What is left: rDDOModelMontage

Past the time box. Its layout, measured over the 2,038 files (`scripts/dmt.py`,
`dmt.out.txt`), is the same kind as rDDOModelMontageEm's: `parts` at the 16-byte boundary
after the 0x44-byte header (12 bytes of zeros), `mindex` (`montage_max` words) and the
`MONTAGE`s straight after, `color` (`color_num * material_num` `COLOR_INFO`s of 0x60 bytes) at
the next 16-byte boundary, then `hide` (`montage_max` words), `se`, `body` and `expression`
(`montage_max` bytes each) straight after, to the file's end; no non-zero gap byte. 2,037
files hold that order; one holds `body` and `expression` before `hide` and `se`, which is
what sorting gives tables of no bytes at one offset (check it before modelling). The model
can follow `montage_em.rs`: the `Placed` offsets, `Align<16>` and the same `mindex` reader.
What makes it larger than rDDOModelMontageEm: `montage/parts.rs` (`Tables`, `hide`,
`montage_at`) and `montage/color.rs` read the bytes, and the CLI's `src/model/colors.rs`
(glTF colours) and its conformance rows call `colors()`, `color_set()` and `hide()`. An
estimate: 1.5 to 2 hours. It moves classes framed 3 → 2.

No proposal beyond that one; the count it moves is named above.
