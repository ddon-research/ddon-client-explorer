# Handoff: plan-REGIONS-MATERIAL-1 (037 B2094, plan-P6, rMaterial's data region)

2026-12-04, 10:25 to about 13:00 WEST (by `date`), inside the 3-hour box. State: **done**.
rMaterial's data region is fields: each material's state block and its animation list. plan-P6's
count, **classes framed, moves down by one** (3 → 2 on the branch's base `592b9fa`; 2 → 1 on
the tip, main `91f202c` merged). The lead number (classes read and written back) moves by 0.

## The tip

- Lane `D:/ddon-client-explorer-wt/verify-unread-1`, branch `regions-material-1`: `988a671`
  (the change), `4ba7e69` (main `91f202c` merged, clean), `60b66b3` (an import the merged
  rows no longer use); all signed (`%G?` = `G`). Nothing pushed.
- The tip holds main: `git merge-tree --write-tree main HEAD` =
  `5c8fb6f07c57e99ef1c38a822ad9da899ff4c90d`, the tip's own tree, clean.

## The measurement (Rust, `scripts/mrl_layout.rs`, an example run in the lane and not committed there)

Over every loose `.mrl` under `D:/DDON_02030004/nativePC/rom` (14,122 by extension;
`verify` counts 14,123 by its own walk), read with main's reader (`scripts/mrl_layout.out.txt`):

| What | Files or blocks |
|---|---|
| Every block where one rule puts it, every gap zero | **14,122 of 14,122 files** |
| Order: every state block (materials' order), then every animation list (materials' order) | **14,122 of 14,122** (13,777 of them also read as state-then-list per material; 345 only as states first) |
| A state block at the next 16-byte boundary of the file | 49,436 of 49,436 blocks |
| An animation list straight after the block before it (and its fill), at a 4-byte boundary | 1,256 of 1,256 lists, in 596 files |
| The file's end: the 16-byte boundary after a last state block, straight after a last list | 14,122 of 14,122 |
| A state block's STATEs, zeros to the block's 16-byte boundary, the first constant buffer there | 49,436 of 49,436 |
| A material whose `states` is null | 0 of 50,270 |
| A state block of no bytes (`state_bufsize` 0, `state_num` 0), its pointer where the next block would start | 834 materials |
| An animation list's objects in list order: `ANIMATION_LIST`, then per `ANIMATION` its record, its constant-buffer handles, its PARAMs | 1,256 of 1,256 |
| The objects ending at `animation_bufsize` | 1,243 of 1,256; 13 run 16 bytes past, into 0xcd fill after the list (13 files) |
| A gap before a PARAM | 14 lists (13 `PARAM_LEGACY` 16 bytes longer than their keys give, one type-7 PARAM of no known size): a PARAM's keys are kept to the next object |
| Files with no block (data 0, 4, 8 or 12 bytes of padding) | 323 |

No overlap anywhere; the blocks cover the region to the file's end.

## The fields

- `MaterialInfo` is the model: the record's fields without `state_bufsize`, `state_num`,
  `animation_bufsize`, `states` and `animation_list`, plus `states: StateBlock` and
  `animation: Option<AnimationList>`. The file's record is the private `MaterialRecord`
  (`material/region.rs`, the field table unchanged).
- `StateBlock { states: Vec<State>, constants: Vec<u8> }` (`material/state.rs`): the STATEs
  and the constant buffers from the block's 16-byte boundary, a payload the load copies whole.
- `AnimationList { animations, fill }`, `Animation { length, repeat, run, crc, cbuffers,
  params }`, `Param { handle, kind, interpolate, key_num, keys }` (`material/animation.rs`,
  bit fields as `nDrawMaterial.h` declares them).
- The writer computes every offset in the list and `state_bufsize`, `state_num`,
  `animation_bufsize` and both offsets. A file whose stored values name another layout is
  refused by name: `STATE_BUFSIZE`, `ANIMATION_OFFSET`, `ANIMATION_LIST`,
  `Unexpected { what: "MATERIAL_INFO::states" | "MATERIAL_INFO::animation_list" }`, a non-zero
  padding byte, trailing bytes. A model the format cannot hold is not written: `STATE_TYPE`,
  `FILL`, the bit fields' overflows.
- `Materials::data: Rest` is gone and rMaterial has no `region`. `states()` and `named()` read
  the fields and return what they did; `named()`'s refusal `BLOCK_PAST_THE_DATA` and
  `states()`'s `STATES_PAST_THE_DATA` are gone (no model holds such a block now).
  `StateKind` gained `From<u8>`.
- The PS4 layout is unchanged: `crate::pc32::material`'s crossing over the PC image the fields
  write.

## Rows

- `crates/ddon-client/tests/material.rs`: round trips (empty, states, an animation list, many
  with fills and empty blocks); the layout of a file with states and two lists; the bit
  fields; refusals of a file whose `state_bufsize` disagrees with its STATEs
  (`a_state_bufsize_short_of_its_states`, `…_of_its_constants`), a misplaced block or list,
  each animation offset off its place, padding bytes, trailing bytes; the models not written;
  the PS4 crossing with two animation lists.
- `material_state.rs`, `material_named.rs`: the readers on the fields.
- Conformance `material::an_armour_s_state_blocks_and_animation_list_are_fields_and_write_back`
  over `armor/lt280000/obj/lt/lt280000/model/lt280000.mrl`: 1 material, 53 STATEs, one list of
  one animation (one constant buffer, one `PARAM_VECTOR`); written back byte for byte, its PS4
  image read to the same model and written back to the same bytes.
- Hooks in other lanes' test files (the fixtures building a `MaterialInfo`): `model_edit.rs`,
  `models.rs`, `model_skin.rs`, `resolve.rs`, `model_materials.rs`, `material_view.rs`,
  `deps.rs`. In them a constant buffer's offset moved to the 16-byte boundary after the STATEs.

## Gates

| Gate | Result | Seconds |
|---|---|---|
| Measurement example, release | 14,122 files, the table above | 28 (its first build 1,465) |
| Round trip of every `.mrl`, release (`scripts/mrl_roundtrip.rs`, `roundtrip.out.txt`) | 14,122 of 14,122 identical, PS4 crossing back to the same model | under 30 (build 605) |
| Rows `cargo test -p ddon-client --test material --test material_state --test material_named --test deps` | 50, 14, 17, 29 pass | under 0.1 each |
| Rows `-p ddon-cli --test model_materials --test model_edit --test models --test material_view --test model_skin --test resolve` | all pass | under 0.3 each |
| `cargo xtask check` on `60b66b3` | exit 0; coverage workspace 88.6%, ddon-client 91.8%, ddon-cli 84.8% | 556 (beside a release build). The run before on `4ba7e69` failed in lint: two imports the merged `model_materials.rs` no longer uses (fixed at `60b66b3`) |
| `cargo xtask conformance montage_color material material_blend` | 3 passed, 2 milestone rows left | 27 (`model_materials` is no family: its rows are the CLI test above) |
| release `verify <rom>` on `988a671` (base `592b9fa`) | exit 0; `rMaterial 14123 14123 14123 load-deep`; lead `classes framed 2` (main `592b9fa`: 3) | 156 |
| release `verify <rom>` on the merged tip | exit 0; `rMaterial … load-deep`; lead `classes read 295 of 295; classes writing back 295; files carried 0; classes framed 1` | 346 (beside `check`) |
| `npc export 5`, after (merged tip) | exit 0, 129 resolved | 208 (beside `check`) |
| `npc export 5`, before (main `91f202c`, its release build 630) | exit 0, 129 resolved; the 298 files of the two exports identical byte for byte (`diff -rq`), `n0005_00.gltf` SHA-256 `1eae27fa…71e2` in both; the logs differ only in the output folder | 62 |

The unfiltered `conformance` was not run.

## What is left

On the merged tip the one framed class is rMotionList (1,818 files, 380,848,240 region bytes).
No proposal beyond plan-P6's next package.
