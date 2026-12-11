# MOTION-RELAYOUT-1 handoff (037 B1944)

Tip: explorer branch `motion-relayout-1` at 58900e1 (3 commits on a07e8cc, signed, not pushed),
in the lane `D:/ddon-client-explorer-wt/model-vertex-1`. `git merge-tree --write-tree main
motion-relayout-1` against main 7050c64: clean, tree 9497f90.

## What is done

- **The writer** `crates/ddon-client/src/motion_list/relayout.rs`: `MotionList::with_edits(&self,
  &[TrackEdit]) -> Result<Relaid, Error>`. It returns the bytes plus one `RelaidTrack` per edit,
  rather than the brief's `Vec<u8>`, so the import can report what moved. A `TrackEdit` is a
  motion, a track and a `Change`, which is either `Constant` or `Keys` (frames and values).
  The writer follows the append rule:
  - keys go at the next 4 after the file's end, and the EX at the next 16;
  - the record's `param_size`, `pparam` and `pparamex` change, and its type changes only for a
    constant track that gets keys;
  - a constant's new value is written in place, at record + 0x10.

  Gaps are split at the field's limit using `param::sample`'s lerp or nlerp. `codec::frame_limit`
  is new and gives that limit: 4-bit 15, u8 255, u16 65535, u32 for LINEARKEY. A last key past
  `frame_num − 1` moves `frame_num`, and a last key before it is held to it. A constant track
  that gets keys takes the most common keyed type of the motion's same usage, with ties going to
  the lowest code; if there is none, it takes QUATKEY_48 or LINEARKEY_16. The range and bottom
  are fitted by `relayout::fit`, which moved down from `import.rs`.

  These are refused by name: `D_MOTION` (a sharer, or an owner whose `param` another motion points
  to), `D_SEQUENCE`/`D_KEYFRAME`, keys that are not rising from 0, a keyed track made constant,
  T_VECTOR3/T_QUATERNION4 (their one-frame keys cannot hold a last key), and values the codec does
  not hold within one step.
- **`motion import`**: a new outcome, `relaid`, with what moved. The import routes every
  not-applied cause the rule covers:
  - keys added, moved or removed;
  - a change between a track's keys;
  - a constant's new value or its new keys;
  - a re-encoded track whose keys do not give the document's values between its keys.

  A key time off the 1/30 s grid is refused by name and never rounded. On a model, the
  document's per-frame values become the fewest keys within half a step. The frames where a
  component is least or greatest are always kept as keys. The result is checked within one step
  on every frame. If the check fails, the track is retried with a key at every frame, and only
  then reported not-applied. `D_MOTION` motions stay not-applied, named by the writer.
- **PS4 crossing:** the appended blocks follow every record, so the crossing's alignment and
  ambiguity rules are untouched.
  - A synthetic list the PS4 layout holds crosses with its appended keys and comes back to the
    same PC bytes.
  - A list the crossing refuses ("a motion record off its alignment") is refused by the same
    name, edited or not.
  - In conformance, `np400000_co` itself is refused by the crossing ("carried zeros before a
    motion record…"), and each relaid row is refused with the same error.
- **Tests:**
  - `crates/ddon-client/tests/motion_relayout.rs`: 32 rstest rows (zero, one and many keys; each
    field width at its maximum and one past; the refusals; the crossing).
  - `crates/ddon-cli/tests/motion.rs`: the table through `motion import` (8 rows; the
    between-keys row moves from not-applied to relaid).
  - `crates/ddon-cli/tests/conformance/motion_relayout.rs`: the table on game files.

## Done counts (conformance, release, `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`)

| Row | Result |
|---|---|
| 1, a key added to motion 6's QUATKEY_40 track 3 | applied: 22 keys appended, 144 bytes; at most 0.000 steps from the edit |
| 2, track 9 (4-bit) with its last key moved to make a 20-frame gap | applied: split 15 + 5 (1 key split), `frame_num` 31 → 48; at most 0.375 steps |
| 3, motion 27 track 30 (u8) with its 255 gap made 300 | applied: split 255 + 45, `frame_num` 261 → 306; at most 0.030 steps |
| 4a, motion 6's constant translation track 6 | applied in place, 16 bytes, 0 appended |
| 4b, motion 6's constant rotation track 0 given keys | applied: chose POLAR3KEY_32 (reported), 3 keys (1 split); at most 0.516 steps |
| 5, `em030105_co` motion 5 | refused: "it shares its tracks with another motion (D_MOTION)" |
| 6, through a document (motion 6, track 3) | on the grid: relaid ("5 keys of QUATKEY_40 appended"), 34 others kept; one time off the grid: not-applied "a key time lies off the 1/30 s frame grid, which is not rounded" |

- Leo's lists relaid with no edit: 29 of 29 byte for byte (the conformance `LEO` list: 13 of
  his own and 16 event lists).
- In every row, each unedited track of the motion samples bit for bit at every frame, and every
  byte before the old end is kept except the record fields the edit names.
- `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo xtask check` on 58900e1 passed, exit 0:
  - schemas 0.4 s, lint 84.7 s, deny 9.5 s;
  - coverage 214 s: workspace 86.8%, ddon-cli 82.2%, ddon-client 90.1%;
  - conformance 3,928 s, 123 + 1 passed.

  The full release conformance ran past 45 minutes on the loaded machine, but it finished, so
  the whole gate ran.

## Next commands (a fresh agent)

Everything is committed, and the package is complete on 58900e1.

To check the branch:

```sh
git -C D:/ddon-client-explorer-wt/model-vertex-1 log --oneline main..motion-relayout-1
git -C D:/ddon-client-explorer-wt/model-vertex-1 merge-tree --write-tree main motion-relayout-1
```

The log lists e3d6fa5, d469e98 and 58900e1. The merge-tree is clean (9497f90 on main 7050c64).

To start MOTION-RELAYOUT-2, which begins at `refuse_shared` in
`crates/ddon-client/src/motion_list/relayout.rs`:

```sh
git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c motion-relayout-2 motion-relayout-1
CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/model-vertex-1 cargo test --locked -q -p ddon-client --test motion_relayout
DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/model-vertex-1 cargo test --locked -q --release -p ddon-cli --test conformance motion_relayout -- --nocapture
```

## Measured first: not-applied per cause, before and after

The document is Leo's `np400000_co` motion 6 on his body (`pl000000_00`), edited in Blender. The
"before" import is the core-1 lane's release binary, built before this package:

| Cause (before) | Count |
|---|---|
| "a constant track's value lives in its record, which is not rewritten" | 1 |
| "the track's keys at their frames do not give the document's values between them" | 2 |
| "the document changes the track between its keys" | 2 |

After: 4 tracks are relaid (the constant in place, plus 22 QUATKEY_40, 11 LINEARKEY_8 and
13 POLAR3KEY_32 keys) and 1 is not-applied: "the track laid out again does not give the
document's values within one step" (the forearm, see below).

## Blender headless check (Leo, receipt only)

The scripts are in `target/scratch/motion-relayout-1/` of this agent's worktree:
`blender_edit.py`, `remap.py`, `compare.py`, `blender_render.py`. The renders (original, edited,
relaid, at frames 0, 12, 15 and 30) are in
`C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/motion-relayout-1/`.

- The edits, on `np400000_co_006` with Blender 5.3 at 30 fps:
  - joint 10's (the forearm's) rotation turned 20° at frame 12;
  - joint 3's (the spine's) key at frame 10 moved to 13;
  - joint 153's constant rotation turned 15° about z.
- **Blender's export reorders the nodes** (152 nodes; index 0 is `joint_4` instead of
  `joint_0`). `motion import` maps channels by node index, so a Blender round trip needs its
  channels remapped by node name. `remap.py` did that for this check; the importer should match
  nodes by name (left, below).
- **At 24 fps** (Blender's factory default), every key time lies off the 1/30 grid. All 27
  changed tracks were refused by name, as the ruling asks.
- The comparison of the re-export of the imported list against the edited document:
  - the spine is within 0.0003° to 0.034° at frames 0, 10, 12, 13, 15 and 30;
  - the constant is within 0.0000° at every frame;
  - the forearm at frame 12 is 19.6° from the edit, because it is not-applied: its QUATKEY_40
    keys hold the spike only at 1.1 steps on one component once nlerp normalises, even with a
    key at every frame;
  - joint 12, the limb's end, whose model-space target tracks 13/14 were relaid, is 19.6° off
    in local rotation at frame 12, because its parent's edit was not applied.

## Left

- **MOTION-RELAYOUT-2** (`D_MOTION`, the 2026-12-02 brief's rows 5a and 5b):
  - 5a: a sharer edited, getting an appended copy of the block, its `param` moved and `D_MOTION`
    cleared;
  - 5b: the owner edited, the lowest-index sharer becoming the old block's owner.

  `with_edits` refuses both by name today (`refuse_shared`).
- The rotation one-step check after nlerp's normalisation: the forearm's QUATKEY_40 spike is
  refused at 1.1 steps. Two fixes are possible: a tolerance that counts normalisation, or an
  encoder that picks the quantised key nearest after normalising.
- A partially applied limb: the end's model-space targets are relaid while the parent's
  rotation is not. The import should apply or refuse a limb's tracks together.
- `motion import` maps channels by node index; a Blender re-export reorders the nodes.
  Matching by node name is left.
- Camera key-count edits: `with_edits` serves `MOTION_PARAM` tracks only. rCameraList's
  `CURVE_PARAM` curves would need the same append rule on `curve.rs`'s record. The append and
  split logic (`lay_out`, `append`) could take a curve with a small generalisation; that is not
  done.

## Hooks outside the motion files

`crates/ddon-cli/src/camera.rs`: its report loop uses `Outcome::label()`, since the shared
`Outcome` gained `Relaid` (−8/+4 lines). `README.md`: `motion import`'s line names `relaid` and
the frame grid.
