# Handoff: plan-REGIONS-MOTION-1 (037 B2094, plan-P6, rMotionList)

2026-12-04, about 10:47 to 13:10 local (about 2 h 25 of the 3 h box). State: **done**.
rMotionList's motions are now fields. The lead number moves by 0, as briefed; plan-P6's count,
**classes framed, moves 2 → 1** (rMaterial is the one left).

## The tip

- Lane `D:/ddon-client-explorer-wt/font-read-1`, branch `regions-motion-1`, made from main
  `6b1b94b`. Tip `7d2f833`, signed commits (`%G?` = `G`):

| Commit | What |
|---|---|
| `c5a65d1` | rMotionList's motions as fields, the tests, the conformance rows, the schema |
| `607a662` | main (`91f202c`, face-shape-1) merged in, no conflict |
| `12aadce` | the conformance rows pass clippy's `panic` and `unwrap_in_result` lints |
| `6078295` | the blocks' writer moved to `motion_list/region/write.rs` (region.rs was 812 lines) |
| `7d2f833` | main (`c032f5d`, body-edit-1) merged in, no conflict, no motion file touched |

- `git merge-tree --write-tree main HEAD` = `befb43535e154f46918605d6173579e1888dfa95` (main
  `c032f5d`), no conflict.

## The layout, measured (step 1)

`scripts/lmt_layout.rs` (standalone Rust, `rustc -O --edition 2024`; output
`scripts/lmt_layout.out.txt`) follows every pointer of every `.lmt` under
`D:/DDON_02030004/nativePC/rom` and sorts the blocks it reaches by offset.

- **1,818 of 1,818 files follow one rule:** the blocks the pointers reach, in file order, each
  start at the next multiple of their alignment after the block before (16 for `MOTION_INFO` and
  `MOTION_PARAM_EX`, 4 for the rest), with zeros between, no overlap and nothing after the last.
- **Shared blocks:** a block several records point to (the `MOTION_PARAM`s of a `D_MOTION`
  duplicate, keys, `MOTION_PARAM_EX` records) has one length in every file.
- 1,577 files have a null `pmotion` entry. Every motion has `seq_info`.
- A `KEYFRAME_INFO` whose `key_num` is 0 points to where its keys would start: the end of the
  block before, an empty block.
- The `seq` entries are 8 bytes each (the first pass took them as 4 and saw gaps; with 8 none is
  left).

## The fields

`crates/ddon-client/src/motion_list/region.rs` and `region/write.rs` (new), `motion_list.rs`:

- `Motions { blocks: Vec<MotionBlock>, motions: Vec<Option<u32>> }`: the blocks in file order,
  and each table entry as the number of its `MOTION_INFO` block. `motion_num` and `pmotion` are
  computed by the writer.
- `MotionBlock`: `Motion(MotionInfo)`, `Params(Vec<MotionParam>)`, `ParamEx(ParamEx)`,
  `Keys(Payload)`, `Sequences(Vec<SequenceInfo>)`, `Sequence(Payload)`,
  `Keyframes(Vec<KeyframeInfo>)`, `KeyframeKeys(Payload)`, `Unreferenced(Payload)`. Every offset
  in a record is a block number (`Option<u32>`, `None` for 0); every count (`param_num`,
  `kf_num`, `param_size`, `seq_num`, `key_num`) is the length of the block it names, so the
  writer computes them. A block several records name is one block.
- The keys of a track and the `KEYINFO_U32`s stay named payloads: the load uses them as they are.
- `Unreferenced` holds bytes no pointer reaches. No game file has any; a relaid list (an edit
  appends new keys and leaves the old ones) does.
- **Refused at read, by the pointer's name:** an offset outside the motions (`it points outside
  the motions`), an offset of 0 with a count that is not, a `pparamex` for a type the load does
  not follow it for, two records giving a block two lengths, a block overlapping the one before,
  a block off its alignment.
- **Refused at write, by name:** a number naming no block of its kind, a `seq_info` block of
  other than four `SEQUENCE_INFO`s, a payload that is not a whole number of entries, a count or
  bit field past its width.
- `track` and `param` read the fields: `Motion::read`, `tracks()`, `Track`'s keys
  (`KeySource::Block`), `param_offset()` and the new `info_offset()` give what they gave. `curve`
  is used only by rCameraList, which keeps its image. `ExRule` is gone: rMotionList's rule is in
  the read refusals, and rCameraList's is the one `Track::read` keeps.
- The PS4 crossing (`Ps4Route::ViaPc`, `pc32/motion.rs`) and `PS4_AMBIGUOUS` are unchanged.

## The rows

- `crates/ddon-client/tests/motion_list.rs` (40 rows): a model with every kind of block written
  with its offsets and counts and read back, through the PS4 layout too; the read refusals above
  by name (an offset outside the motions for each pointer); unreferenced bytes kept; the write
  refusals by name; `PS4_AMBIGUOUS`; a malformed PS4 file.
- `motion_codec.rs`'s keys-outside rows are now read refusals; `motion_relayout.rs`'s motion off
  16 row is gone (the writer places every `MOTION_INFO` at a multiple of 16, so a one-entry table
  crosses too); the test builders lay their lists out as the game does.
- Conformance (`tests/conformance/motion.rs`), on
  `EM/EM010100/obj/em/em010100/motion/em010100_at/em010100_at.lmt`:
  - its fields: 43 slots, 11 motions; 11 `MOTION_INFO`, 9 `MOTION_PARAM` blocks (two `D_MOTION`
    duplicates share theirs), 216 `MOTION_PARAM_EX`, 216 keys, 11 `SEQUENCE_INFO` blocks, 44
    `seq`; the first motion's `frame_num`, `loop_frame`, `attr`, `seq_num`, `duplicate`; every
    table entry where the writer places its block; written back byte for byte.
  - its PS4 crossing: written to the PS4 layout, read back to the same fields, and written back
    to the PC bytes.
  - Leo's common motions (`np400000_co.lmt`) is refused by the crossing (`PS4_AMBIGUOUS`), as
    before: 1,273 of 1,818 lists cross and back (a probe, not committed).
- `verify_levels.rs` and `verify_entries.rs` now use rMaterial.

## Gates

| Gate | Result | Seconds |
|---|---|---|
| `cargo test -p ddon-client` | all pass | about 60 |
| `cargo test --workspace --no-fail-fast` | all pass | about 180 |
| `cargo clippy --workspace --all-targets -D warnings` | clean | (with `cargo xtask schemas`, about 280) |
| `cargo xtask conformance motion pose` (`DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`) | 54 passed, 4 milestone rows ignored | 26.3 |
| release build | ok | 742 (build lock shared with other lanes) |
| release `verify D:/DDON_02030004/nativePC/rom` | rMotionList 1,818 / 1,818 / 1,818 `load-deep`; `lead: classes read 293 of 295; classes writing back 293; files carried 0; classes framed 1` | 379 |
| `cargo xtask check` (on `6078295`, main `91f202c` merged) | ok; coverage ddon-client 90.7%, ddon-cli 84.8%, workspace 88.0% | 717 (two earlier runs stopped at lint: the `panic` lint in a conformance row, then region.rs over 800 lines; both fixed) |
| after main `c032f5d` merged: `cargo clippy --workspace --all-targets`, `motion_list` and `body_edit` tests | clean, all pass | 241 |

`scripts/verify.out.txt` holds verify's header, rMaterial, rMotionList, total and lead lines.

## Left

- rMaterial is the last framed class (REGIONS-MATERIAL-1).
- The PS4 crossing refuses 545 of 1,818 lists as `PS4_AMBIGUOUS` (carried zeros before a record
  the PS4 layout pads to): unchanged by this package. With the fields, the PS4 writer could lay
  the blocks out itself instead of narrowing the PC image, which would cross those too; not
  measured here.
