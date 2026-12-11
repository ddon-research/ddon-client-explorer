# MOTION-IMPORT-NODES-1 handoff (037 B2075)

Tip: explorer branch `motion-import-nodes-1` in the lane `D:/ddon-client-explorer-wt/stage-readers-1`
(signed, not pushed), 6 commits on main 7d65663 with main 130723b merged in once:

| Commit | What |
|---|---|
| 023d2b1 | nodes found by name; a limb's tracks written together |
| 5205b7b | a limb's first joints are held by their own keys |
| 5224289 | the test rows; the builders in `tests/motion_lists/` |
| 49c0e5c | the conformance row |
| 28958f4 | merge of main 130723b |
| 3be203c | `asked_of` split out (clippy's 85 lines); the README line |

The gates' results and the merge-tree are in "Gates" below.

## What is done

- **Channels by node name.** The sidecar holds each driven node's name (`JointMap::name`,
  `NumberNode::name`; `root_motion` is the constant `gltf_io::ROOT_MOTION`). The import
  (`crates/ddon-cli/src/motion/nodes.rs`, `by_export_node`) finds each in the document by its
  name and keys the channels by the export's node indices. Refused by name, as a whole import:
  - a driven node's name the document lacks ("it has no node named `joint_1`: a node renamed
    or removed is refused");
  - a name held more than once ("it has 2 nodes named `joint_1`…");
  - a channel of an exported animation on a node the export drives none of ("animation x_000
    moves `extra`, which the export has no joint for").

  A node with no channel that the export did not drive is ignored (Blender adds none here, but
  an editor may). The export refuses a skin node with no name and a model document that holds
  a driven name twice (`nodes::held_once`). **The sidecar's format changed:** a sidecar written
  before this package has no `name` fields and no longer parses; export again.
- **A limb together** (`motion/limbs.rs`, `import.rs` `limbs_together`). A limb's tracks are the
  joint tracks (usage 0 to 2) on its three joint numbers (the sidecar's `chains`). Where one is
  `not-applied` and another was written, the motion is written again from the image as it was
  with the limb's other edits held back, each reported `not-applied` with "the limb of joints
  10, 11 and 12 is written together, and its track 31 was not applied: <that track's reason>".
- **The rotation step check.** Neither of the two fixes the brief names is what was wrong; see
  "The rotation check" below. Built: for the rotation track of a limb's first or middle joint
  (`frames::solved`), the check after a relayout compares what the track's own keys give, as
  `nMotion::calcMotionKey` interpolates them (unit length), with the document's values, within
  one step. Every other track, the limb's end targets among them, stays checked on the posed
  frames as before.
- `import.rs` was 749 lines: what the document asks of a motion's tracks moved to
  `motion/asked.rs` (no change in behaviour).

## Measured first: the Blender document read with no remapping script

Leo's `np400000_co` motion 6 (35 tracks) on `pl000000_00`, Blender 5.3 headless at 30 fps, the
three edits, exported with Blender's default settings: 152 nodes in another order (index 0 is
`joint_4`), 398 channels on 133 nodes (every joint and `root_motion`; translation, rotation
and scale), 27 samplers of 31 keys and 371 of 2 keys, the animation's name kept.

| Outcome and cause | Before (main 7d65663) | Names only (023d2b1) | After (5205b7b on) |
|---|---|---|---|
| kept | 2 | 30 | 30 |
| re-encoded: another joint's values written | 16 | 0 | 0 |
| relaid: another joint's values written (3 constants in place, 7 with keys appended) | 10 | 0 | 0 |
| not-applied: "the track laid out again does not give the document's values within one step" | 7 (other joints' values) | 1 (track 31, the arm) | 0 |
| not-applied: the limb held back with track 31 | - | 2 (tracks 13, 14) | 0 |
| relaid: the edits (5 constant in place; 13: 22 QUATKEY_40; 14: 11 LINEARKEY_8; 26: 13 POLAR3KEY_32; 31: 31 QUATKEY_40) | 0 | 2 (5, 26) | 5 |
| exit | 1 | 1 | 0 |

- Before, there is one cause: the channels are read by node index. 33 of 35 tracks took
  another joint's values, 26 of them written into the list with no warning. The same document
  with no edit at all gave the same 33.
- The unedited Blender round trip now imports `identical` with every track `kept`.
- At 24 fps: before, 33 `not-applied` (off the grid, by index); now the 27 tracks Blender's
  sampling changed are `not-applied` "a key time lies off the 1/30 s frame grid, which is not
  rounded", the list is `identical`, exit 1.

## The check again, with the importer alone

`scripts/run_check.sh <exe> <work> [samples]` runs all of it. The re-export of the imported
list against the edited document, nodes matched by name (`scripts/compare.py`), in degrees:

| Joint (node) | f0 | f10 | f12 | f13 | f15 | f30 | largest, any frame |
|---|---|---|---|---|---|---|---|
| 3, the spine (`joint_12`) | 0.0002 | 0.0335 | 0.0111 | 0.0003 | 0.0005 | 0.0001 | 0.0447 |
| 153, the constant (`joint_130`) | 0.0000 | 0.0000 | 0.0000 | 0.0000 | 0.0000 | 0.0000 | 0.0000 |
| 10, the arm's first joint (`joint_103`) | 0.0106 | 0.0262 | 0.0154 | 0.0337 | 0.0284 | 0.0374 | 0.0633 (f21) |
| 11, solved, no track (`joint_104`) | 0.0153 | 0.0580 | 0.0003 | 0.0652 | 0.0270 | 0.0824 | 0.1422 (f3) |
| 12, the limb's end (`joint_106`) | 0.0104 | 0.0481 | 0.0069 | 0.0429 | 0.0334 | 0.0550 | 0.0985 |

Over every node both animations drive: rotation at most 0.1422 degrees, translation 0.0000.
MOTION-RELAYOUT-1 had joint 10 and joint 12 19.6 degrees off at frame 12.

The edits here (`scripts/blender_edit.py`): node `joint_103` turned 20 degrees about the bone's
z at frame 12; `joint_12`'s key at 10 moved to 13 (the keys at 11 to 13 go); `joint_130` turned
15 degrees about z at every key. The first agent's axes are not recorded, so the numbers are
not the same edit as its 1.1 steps.

## The rotation check: which of the two is true

Neither. Measured on the arm's QUATKEY_40 keys with temporary prints (not committed):

- Over the 210 QUATKEY_40 keys the import wrote for tracks 13 and 31 (every pass), each key at
  unit length lies at most **0.764 steps** from the document's value with the encoder as it is
  (each component rounded), and at most 0.477 steps with a trial encoder that took, of each
  component's nearest stored value and its two neighbours, the key nearest at unit length. So
  the keys hold the edit within one step either way: the encoder is not what refused it.
- The check that refused track 31 compared the *posed* joint. Joint 10 is the limb's first
  joint (`jnt_type` 24): the pose solves it and joint 11 to joint 12's target (tracks 13 and
  14). With a key at every frame, the posed joint 10 lay **2.953 steps** of its own codec from
  the document at frame 21, component y (3.157 with the trial encoder), a frame no edit
  touches: the target's LINEARKEY_8 translation steps turn the solved joint by more than one
  QUATKEY_40 step.
- So the check now holds a limb's first and middle joint by their own keys as the game
  interpolates them, and the limb's end by the pose. The trial encoder was taken out again: it
  changes no verdict here and costs 81 encodes a key.
- Fail-closed: a track whose keys cannot hold the document within a step is still refused
  (`a_limb_s_tracks_are_written_together`, the `the_parent_past_a_step_of_its_codec` row: a
  `T_QAXISX_32` thigh turned about z is `not-applied`, and the limb is held back with it).

## Tests

- `crates/ddon-cli/tests/motion.rs` (33 tests, 9 rows new; its builders moved to
  `tests/motion_lists/mod.rs`, and `tests/motion_gltf/mod.rs` gained `edit_document` and
  `reordered`):
  - `a_document_s_nodes_are_found_by_name`: the same order, reversed, shuffled, an extra node,
    an extra node moved (refused), a missing node (refused), a duplicate name (refused);
  - `a_limb_s_tracks_are_written_together`: the parent applied (the exported pose of the
    imported list matches the document's), the parent past a step of its codec (the limb held
    back by name, the list byte for byte).
- `crates/ddon-cli/tests/conformance/motion_relayout.rs`,
  `leo_s_document_with_its_nodes_reordered_imports_by_node_name`: Leo's motion 6 with its
  nodes reversed and track 3 keyed again; it prints the per-cause counts read by index (each
  node renamed to the export's name at its index) and found by name, and asserts the second
  equals the in-order import and the first does not.

## Renders

`C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/motion-import-nodes-1/`, EEVEE, 800 by
1000, the camera fixed by the rest bounds (`scripts/blender_render.py`); each looked at, and
`scripts/png_diff.py` counts the pixels that differ:

| Frame | original | edited | relaid | Pixels that differ |
|---|---|---|---|---|
| 0 | Leo standing, weight on his right leg | the same | the same | 0 between any two |
| 12 | his left arm hangs at his side | his left arm lifted about 20 degrees away from the body | as edited | original to edited 9,199; edited to relaid 0 |
| 15 | the arm back at his side | the same | the same | 0 between any two |
| 30 | standing, feet together | the same | the same | edited to relaid 2 |

Only the arm's edit shows. The spine's moved key changes frames 10 to 13 by at most 0.67
degrees and none of the rendered frames by a pixel; joint 153 moves no rendered vertex.

## Gates

The gate run (`scripts/gates.sh`, logs in `target/scratch/motion-import-nodes-1/gates-a2/`) was
stopped at the coordinator's word on 2026-12-03 at 21:27Z, inside its fourth step. Nothing was
run again after the stop. All on tree 3be203c (main 130723b merged in) unless a row says
otherwise:

| Step | Result |
|---|---|
| `cargo xtask schemas` | ran on 28958f4 (the merge): 266 files written, no file changed. Not run on 3be203c, which changes `motion/import.rs` and `README.md` only. `--check`: no result |
| `cargo xtask lint` | passed, exit 0, 56 s (rustfmt, clippy `-D warnings` on every target, the ast-grep rules, the 800-line pin). The first run, on 28958f4, failed: `motion_outcomes` had 92 lines of clippy's 85; 3be203c is the fix |
| `cargo xtask deny` | passed, exit 0, 3 s |
| debug suite of ddon-client | passed, exit 0, 130 s: every test binary `ok`, 0 failed |
| debug suite of ddon-cli | **stopped, no result.** Its first 8 test binaries reported `ok` (29, 0, 10, 7, 28, 4, 19 and 19 tests, 0 failed). The ninth was the conformance binary, which `cargo test -p ddon-cli` runs whole in debug when `DDON_CLIENT_DIR` is set: 107 of its 142 tests had passed (run quiet, so unnamed) and 35 were still running after 35 minutes. The binaries after it never started, `motion` among them |
| `motion` test binary (the 9 new rows) | no result on 3be203c. It passed, 33 of 33, on 5224289's tree, before the merge of main and before `asked_of` was split out; clippy compiled it on 3be203c |
| conformance `motion_relayout`, the new row `leo_s_document_with_its_nodes_reordered_imports_by_node_name` included | **no result: never seen to pass, in debug or release.** Its per-cause counts were never printed |
| release conformance families (`motion`, `camera`, `model_gltf`, the unread ratchet, the loose-file test) | not started: no result |
| coverage | not run: no result |

The Blender check and the renders ran on the debug binary of 5205b7b, not on the tip; the
commits after it change tests, split one function with no change in behaviour, and merge main.

`git merge-tree --write-tree main HEAD` on 3be203c against main 4242782 (EDIT-COLOR-APPLY-2
merged after this branch's merge of main): clean, exit 0, tree f4f6902. That merged tree was
not built or tested here.

Mistake to avoid: `gates.sh` exports `DDON_CLIENT_DIR` before the debug suites, so
`cargo test -p ddon-cli` ran the whole-client conformance in debug. The debug suites want the
variable unset.

## Left

- A channel on a joint the motion has no track for (Blender writes rest channels for all 132
  joints) is still read past: an edit of such a bone is dropped without a report line. Refusing
  it by name needs each such channel compared with the joint's rest.
- The encoder still rounds each component. With very unequal ranges a rotation key at unit
  length can lie past one step of its narrowest component; the check then refuses it by name.
  The trial pick (each component's nearest stored value or a neighbour, nearest at unit
  length) brought 0.764 steps to 0.477 here and is the place to start if such a track turns up.
- The limb's solved joints follow the target's steps: joint 11 is 0.14 degrees from the
  document where the track's own step is far finer. A finer type for a relaid target track
  (LINEARKEY_16 for LINEARKEY_8) would narrow it.
- MOTION-RELAYOUT-2 (`D_MOTION` sharers, B2076) and the camera's curves are untouched.

## Next commands (a fresh agent)

```sh
git -C D:/ddon-client-explorer-wt/stage-readers-1 log --oneline main..motion-import-nodes-1
CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/stage-readers-1 cargo test --locked -q -p ddon-cli --test motion
bash specs/037-client-explorer/research/motion-import-nodes-1/scripts/run_check.sh \
  C:/ddon-dwarf-reconstructor-rust/target/explorer/stage-readers-1/release/ddon-client-explorer.exe \
  target/scratch/motion-import-nodes-1/work
```
