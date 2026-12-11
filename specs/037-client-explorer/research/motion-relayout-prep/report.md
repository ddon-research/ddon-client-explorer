
Summary:
- I measured the game's `.lmt` layout over all 1,818 PC files and it is regular. The writer should put each edited track's keys and EX at the end of the file. Then every byte the edit does not name stays as it was.
- Every keyed track's frames (all keys but the last) sum to `frame_num − 1`: 1,065,271 of 1,065,271 tracks. 909,553 keys sit at 15 frames and 1,297 at 255, so the game's own exporter splits long gaps. The new writer must do the same.
- D_MOTION is the only sharing in the files: 7,451 motions in 976 files, 892 of them under `EM/`. No file sets `D_SEQUENCE` or `D_KEYFRAME`, and no key block or EX record is shared between tracks. Leo's 12 lists have no D_MOTION motion at all.
- Writing past a shared block has one rule that matters. The load fixes a block's pointers only for the motion without the `D_MOTION` bit. So when the owner is edited, the lowest-index sharer must become the old block's owner.
- The disproof table has 8 rows (6 cases): Leo `np400000_co` motions 6 and 27, and `EM030105_co` for D_MOTION. The brief draft is `brief-draft-motion-relayout-1.md`: 5 h, the table as tests, and a Blender headless round trip of an edited Leo motion.

# MOTION-RELAYOUT-PREP: writing an edited motion back (037 B1944)

Sources:
- explorer main 1b85930, read only: `motion_list/track.rs`, `codec.rs`, `pc32/motion.rs`, and the module comment of `ddon-cli/src/motion/import.rs`;
- gate 974's `nMotion.h`;
- MOTION-CODEC-RESEARCH-1 §1 and §4;
- the 1,818 loose PC `.lmt` files under `D:/DDON_02030004/nativePC/rom`, read only.

Scripts and outputs are in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/motion-relayout-prep/scripts/`. Run each with `python -X utf8 -I <script> > <out>`:
- `lmt_layout.py` → `lmt_layout_all.txt` (all files, 27 s) and `lmt_layout_leo_co.txt` (`--only` Leo's co list);
- `leo_canary.py` → `leo_canary.txt`;
- `dmotion_files.py` → `dmotion_files.txt`.

## 1. The layout rules

The census: 1,818 files, 35,392 motions, 1,969,112 tracks (903,841 constant), 49,224,873 keys.

**The order in every file:**
1. The header and the `pmotion` table.
2. All the MOTION_INFOs, each at a multiple of 16 (35,392 of 35,392).
3. Then, for each motion in turn:
   - its MOTION_PARAM block, straight after the previous block;
   - its MOTION_PARAM_EX records, starting at the next multiple of 16 and then contiguous, all at 16 (1,046,175 of 1,046,175);
   - its key blocks, contiguous, each starting at the next multiple of 4;
   - its 4 SEQUENCE_INFOs and their data;
   - then any KEYFRAME_INFOs and their keys.
4. EX records and key blocks follow track order inside their motion: 27,180 and 27,185 motions in track order, none out of order.

**What a writer must lay out again, case by case:**
- **Keys added or moved:** the track's keys, and its EX when the type is quantised and the range is refitted. In the track's MOTION_PARAM record, `param_size`, `pparam` and `pparamex` change.
- **A gap past 15 (4-bit frame types) or 255 (u8 types):** split it into keys placed at the interpolated value (lerp for vectors, nlerp for rotations, as `calcMotionKey` samples). No u16 or u32 frame field reaches its maximum in any file.
- **A constant track:**
  - edited to a new constant: only `value` at record + 0x10 changes (16 bytes, in place);
  - edited to become animated: the record's type changes, and keys and EX are added.
- **Key times:** a time must sit on the 1/30 s frame grid; refuse one that does not, by name. The last key ends at `frame_num − 1`; if it moves past that, `frame_num` itself changes.
- **Where the new bytes go:** after the file's end (keys at the next multiple of 4, EX at the next multiple of 16). The old keys stay as orphan bytes the load never reads. This keeps the original bytes intact without having to know how long the sequence data is.

## 2. Sharing

- **D_MOTION:** 7,451 motions (21% of 35,392) in 976 files. They use 4,670 shared MOTION_PARAM blocks with 7,451 extra users. In every case the owner is an earlier motion.
- **D_SEQUENCE and D_KEYFRAME:** 0 motions.
- **Shared KEYS or EX blocks between tracks:** 0.
- **Leo's lists:** co, sp, ss, fc, ff, fw and cof all have 0 D_MOTION motions.

**Does unsharing keep the unchanged tracks' bytes?** Yes, when the copy is appended:
- **A sharer is edited:** it gets an appended copy of the block, its `param` is pointed at the copy, and its `D_MOTION` bit is cleared. Every other byte is unchanged.
- **The owner is edited:** the owner moves to the appended copy. The lowest-index sharer has its `D_MOTION` bit cleared, so that the load still fixes the old block's pointers exactly once.

## 3. The disproof table (expected outcome after the package)

| Row | Canary | Edit | Expected |
|---|---|---|---|
| 1 | Leo `npc_co_full/obj/np/np400000/motion/np400000_co/np400000_co.lmt` motion 6 (frame_num 31; 35 tracks: 8 constant, 9 with u8 frames, 1 4-bit track with a 15-frame key) | one key added | applied: one MOTION_PARAM (`param_size`, `pparam`, `pparamex`) plus appended keys and EX; every other byte the same; frames still sum to 30 |
| 2 | motion 6, its 4-bit track | a gap made 20 frames | applied: split 15 + 5 at the nlerp value |
| 3 | Leo `np400000_co` motion 27 (frame_num 261, a u8 track with a 255-frame key) | a u8 gap made 300 | applied: split 255 + 45 |
| 4a | motion 6, a constant translation track | a new constant | applied in place: 16 bytes |
| 4b | motion 6, a constant rotation track | made animated | applied: the type changes, keys and EX are appended, and the codec choice is reported |
| 5a | `EM/EM030105/obj/em/em030105/motion/em030105_co/em030105_co.lmt` (2,120 bytes; motions 5, 6 and 25 share motion 0's block) | motion 5 edited | applied: a block appended for motion 5, its `param` changed and `D_MOTION` cleared; motions 0, 6 and 25 byte-identical |
| 5b | the same file | motion 0 edited | applied: motion 0 appended; motion 5 becomes the old block's owner; 6 and 25 unchanged |
| 6 | Leo motion 6, edited in Blender | key times moved on the frame grid / off it | on the grid: applied as row 1; off it: refused by name |

Leo has no D_MOTION motion, so row 5 has to use an enemy list. If a Leo D_MOTION row is required, the 4 `Human/` files that hold D_MOTION are the nearest player-rig choice; I did not list their names.

## 4. The draft

`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/motion-relayout-prep/brief-draft-motion-relayout-1.md`, in stage-readers-1's shape. It covers:
- a new worktree `motion-relayout-1`;
- the rule above, implemented as `MotionList::with_edits` in a new `motion_list/relayout.rs`;
- `motion import` reporting a new outcome, `relaid`;
- the PS4 crossing kept: an appended block either keeps the PS4 alignment rule or is refused by name;
- the table as tests;
- the Blender headless check on Leo motion 6: add a forearm rotation key, move a spine key by 3 frames, change a constant; import, export again, then render frames 0, 15 and 30 with EEVEE, compared by sampled values within one codec step;
- the files list;
- the Done: every row passes, and all 1,818 files are still byte for byte when unedited.

## Not verified

- **How long a SEQUENCE_INFO's data is.** I modelled it as `seq_num` u32 values, and the gaps after it are not zero (106,176 of them between two SEQ blocks), so that size is wrong. I treat sequence data as carried bytes. This is also why 1,498 files have a non-zero tail after the last block I modelled. The append rule does not depend on this size.
- **Whether `motion export` exports D_MOTION sharers as animations of their own.** `export.rs:195` special-cases them; I did not read how.
- **That the load accepts data appended past the original end.** `rMotionList::load` reads the whole file and only relocates offsets, which suggests it does, but it is untested in game.
- **That the load relocates motions in index order,** which the owner hand-off in 5b relies on. The explorer's `pc32/motion.rs` assumes sharers point to earlier owners, and all 7,451 do.
- **That an off-grid Blender key time should be refused** rather than rounded. This is a design choice for the coordinator.
