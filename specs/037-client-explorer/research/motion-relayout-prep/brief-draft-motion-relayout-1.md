Slots: none.

# Brief: plan-MOTION-RELAYOUT-1: an edited motion written back when its layout changes: keys added or moved, gaps split, constant tracks, D_MOTION sharing (037 B1944)

Role: implementer, plan-MOTION-RELAYOUT-1. Time box: 5 hours. At 4.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: the user asked whether animations are fully supported. `motion import` writes an edited track only when its key count and key frames stay as they were. Every other edit comes back `not-applied`. MOTION-RELAYOUT-PREP (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/motion-relayout-prep/report.md`) measured the game's layout over all 1,818 PC `.lmt` files and wrote the disproof table below. Leo (n0005) comes first: the user wants Leo correct.

## Where you work

A new explorer worktree from main (1b85930 or later): `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/motion-relayout-1 -b motion-relayout-1 main`. Set `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/motion-relayout-1` in every cargo and xtask call. Keep scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/motion-relayout-1/`. Never push, and never write into the client folders.

The explorer's `AGENTS.md` is binding:
- The domain takes bytes and reads no file.
- A layout cites `rMotionList::load` or `nMotion.h`.
- Comments state what the code is now.
- Tests live in `tests/`, drive public entries (`motion import`, the domain's writer) and are rstest tables.
- No Python.

The gate is `cargo xtask check`, then conformance (release): `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`.

## The rule (measured over 1,818 PC files; `research/motion-relayout-prep/scripts/lmt_layout_all.txt`)

**How the game lays a file out:**
1. The header and `pmotion` table come first.
2. Then every MOTION_INFO, each at a multiple of 16 (35,392 of 35,392).
3. Then, motion by motion:
   1. its MOTION_PARAM block, straight after the previous block (at least 4-aligned);
   2. its MOTION_PARAM_EX records, the first at the next multiple of 16 and the rest contiguous, all at 16 (1,046,175 of 1,046,175), in track order;
   3. its key blocks, contiguous, each starting at the next multiple of 4, in track order;
   4. its SEQUENCE_INFOs (4 of 0x48 bytes) and their data;
   5. its KEYFRAME_INFOs and keys.
4. The data after the last block is carried as it is.

**Frames:** in every keyed track (1,065,271 of 1,065,271), the frames of all keys but the last sum to `frame_num − 1`.
- 909,553 keys hold 15 frames in a 4-bit field and 1,297 hold 255 in a u8 field: the game's exporter split long gaps.
- No u16 or u32 field reaches its maximum.

**Sharing:** the only sharing in the files is `D_MOTION`.
- 7,451 motions in 976 files share an earlier motion's MOTION_PARAM block: 4,670 blocks, 7,451 extra users. 892 of the 976 files are under `EM/`.
- None of Leo's 12 lists has a D_MOTION motion.
- No `D_SEQUENCE` or `D_KEYFRAME` bit is set in any file.
- No key block or EX record is shared between tracks.

**How to write an edit (append):** each edited track is laid out again at the end of the file, and every byte of the original file stays as it was except the records the edit names:
- **The track:** its new keys go after the file's last byte, at the next multiple of 4. Its new MOTION_PARAM_EX, when its type is quantised, goes at the next multiple of 16. The track's MOTION_PARAM record takes the new `param_size`, `pparam` and `pparamex`. The old keys stay as unreferenced bytes.
- **A constant track with a new constant value:** write `value` (record + 0x10) in place, with no relayout.
- **A constant track that becomes animated:** change the record's type to a keyed type and append its keys and EX. Use the codec of the motion's other tracks with the same usage, or LINEARKEY_16 for a vector and QUATKEY_48 for a rotation, and report the choice.
- **Key count and frames:**
  - Frames come from the document's key times. A time off the 1/30 s grid (`FRAMES_PER_SECOND`) is refused by name.
  - A gap longer than the frames field holds (15 for a 4-bit field, 255 for u8) is split into keys at the interpolated value: lerp for a vector, nlerp for a rotation, as `calcMotionKey` samples.
  - The last key ends at `frame_num − 1`. When the document's last key moves past it, the motion's `frame_num` changes, and that is reported.
- **D_MOTION:** `rMotionList::load` moves the pointers inside a MOTION_PARAM block once, for the motion whose `duplicate` has no `D_MOTION` bit.
  - **Editing a sharer:** append a copy of the block with the edits, point the sharer's `param` at it, and clear its `D_MOTION` bit.
  - **Editing the owner:** the owner moves to an appended copy, and the lowest-index sharer becomes the old block's owner by having its `D_MOTION` bit cleared. Every other sharer is unchanged.
  - The load must still move each block exactly once: test that on the written file through the reader.

## Do

1. **Measure first** (a conformance print): today's `not-applied` count per cause over the disproof table's documents.
2. **The writer** (`crates/ddon-client/src/motion_list/relayout.rs`, new): `MotionList::with_edits(&self, edits) -> Result<Vec<u8>, Error>`. Each edit is (motion, track, new keys as frames and values, or a new constant). The writer applies the rule, encodes through `codec::encode` with the range and bottom fitted as `import.rs` does, and refuses by name a field it cannot hold (u16 and u32 frames stay within their maximum; a quantised component outside its field).
3. **`motion import`** (`crates/ddon-cli/src/motion/import.rs`): route every `not-applied` cause the rule covers to the writer and report `relaid` with what moved. Keep `not-applied` only for what stays out of scope: `D_SEQUENCE` and `D_KEYFRAME` (in no file), and sequences and key-frame infos (carried).
4. **The PS4 crossing:** a relaid PC file must still cross through `pc32/motion.rs`. An appended block after carried bytes keeps the PS4 alignment rule, or the crossing refuses it by name; test both outcomes.

## The disproof table, as tests (canaries named; each row checks the written bytes and the decoded values)

| Row | Canary | Edit | Expected after the package |
|---|---|---|---|
| 1 | Leo `npc_co_full/…/np400000_co.lmt` motion 6 (frame_num 31, 35 tracks: 8 constant, 9 with u8 frames, 1 4-bit track with a 15-frame key) | one key added to a keyed rotation track | applied: that track's MOTION_PARAM (`param_size`, `pparam`, `pparamex`) and appended keys and EX; every other byte identical; frames sum to 30 |
| 2 | the same motion, its 4-bit track | a key moved so that one gap is 20 frames | applied: the gap split as 15 + 5 at the nlerp value; the bytes as row 1 |
| 3 | Leo `np400000_co.lmt` motion 27 (frame_num 261; a u8 track with a 255-frame key) | a key moved so that a u8 gap is 300 | applied: split as 255 + 45 |
| 4a | motion 6, a constant translation track | a new constant value | applied in place: 16 bytes at record + 0x10 |
| 4b | motion 6, a constant rotation track | animated (two keys) | applied: type changed, keys and EX appended, the codec choice reported |
| 5a | `EM/EM030105/obj/em/em030105/motion/em030105_co/em030105_co.lmt` (2,120 bytes; motions 5, 6 and 25 share motion 0's block) | motion 5 edited | applied: a block appended for motion 5, its `param` changed and `D_MOTION` cleared; motions 0, 6 and 25 byte-identical and decoding as before |
| 5b | the same | motion 0 edited | applied: motion 0 appended; motion 5's `D_MOTION` cleared (the new owner); 6 and 25 unchanged |
| 6 | Leo motion 6 in Blender | key times moved on the frame grid, and one moved off it | on the grid: applied as row 1; off it: refused by name |

Every row also reads the written file back through `MotionList::read` and samples every track at every frame. Unedited tracks must equal the original bit for bit, and edited tracks must equal the document within one codec step.

## Blender headless check (Leo)

1. Export Leo's `np400000_co` with `model export` and `motion export` (the model `n0005`).
2. In Blender headless (`C:/Tools/blender-5.3`, `-b`, a bpy script under the scratch folder), on motion 6:
   - add a key to the right forearm's rotation;
   - move a key of the spine by 3 frames;
   - change a constant track.
   Then export the glTF.
3. `motion import` it, export the result again, and import that in Blender.
4. Render frames 0, 15 and 30 with EEVEE. Those frames must equal Blender's edit within one codec step per joint, compared by the sampled values, not the images.

Write the renders to `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/motion-relayout-1/`.

## Files

- `crates/ddon-client/src/motion_list/relayout.rs` (new) and `motion_list.rs` (the module line, `with_edits`);
- `crates/ddon-cli/src/motion/import.rs` and `motion.rs` (the report's `relaid` outcome);
- tests: `crates/ddon-client/tests/motion_relayout.rs` (synthetic lists: the table's shapes) and `crates/ddon-cli/tests/motion.rs` (the table through `motion import`; game files only in conformance);
- a conformance row: every Leo list relaid with no edit gives the original bytes, and the table's rows on the game files.

## Never

- No change outside your worktree; no push; no write into `D:/DDON_02030004` or `D:/ddon-data-s2`.
- No guessed width, no name heuristic, no `unwrap`, no `#[cfg(test)]` in `src/`, no committed game file.
- No rewrite of a byte the edit does not name.
- No model call.

## Done

- Every table row is a test, and passes as its Expected column says.
- `motion import` reports `relaid` for rows 1 to 5, and for row 6's on-grid moves.
- Leo's Blender round trip is checked as above.
- `cargo xtask check` green; conformance before and after (release), every earlier count identical or higher; all 1,818 `.lmt` still byte for byte unedited.
- A handoff: the counts, each `not-applied` cause that is left, and the tip.
