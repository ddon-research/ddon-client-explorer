
Summary:
1. `game_solve_rows.json` holds 48 rows: motions 0, 2, 161 and 193, chains 6, 10, 14 and 18, at the first, middle (F // 2) and last frame of each motion. All 16 motion-and-chain pairs exist, so no row is missing, and every row is reachable.
2. In the same run, the extended script prints statistics byte-identical to `compare_ik.out` (checked with `cmp`). No row's value goes over its chain's maximum in `compare_ik.out`.
3. All 192 quaternions in the rows have unit length to within 2.2e-16, well inside the 1e-6 the brief asks for.
4. Running `game_solve` again from each row's inputs alone gives the stored outputs exactly: a position difference of 0.0 and a quaternion component difference of 0.0. A Rust test needs only the JSON file.
5. Units are the glTF's own: cm in model space (the model at the origin, no root motion), quaternions as (x, y, z, w) Hamilton. The cm unit is inferred from bone lengths, not proven (see the unverified list).

# IK-ROWS-1: the game's IK solve as reference rows (037 B117)

## Files
- Rows: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/ik-rows-1/game_solve_rows.json` (86,939 bytes, 48 rows).
- Script: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/ik-rows-1/ik_rows.py`. It is a copy of `motion-ik-evidence-1/compare_ik.py` with one extra optional argument, `<rows.json>`. `game_solve`, `research_solve` and the statistics are unchanged.
- Its statistics output: `.../scripts/ik-rows-1/ik_rows.out`.
- Checks: `.../scripts/ik-rows-1/check_rows.py` and its output `.../scripts/ik-rows-1/check_rows.out`.

## Commands and inputs
- `python -X utf8 -I ik_rows.py <gltf> <lmt> 0,2,161,193 <...>/game_solve_rows.json > ik_rows.out`
  - Takes 1.7 s.
  - The model is `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0005/n0005_00_combined_game_tinted.gltf`, SHA-256 `8cb76fa62211d94329fcf394587346f30ef69c7d94c7e71907a5fc068556c808`.
  - The motions are `D:/DDON_02030004/nativePC/rom/npc/npc_co_full/obj/np/np400000/motion/np400000_co/np400000_co.lmt`, SHA-256 `ee305e44aeabb049b8b466c0f65f86ae91f62dc870a6ca7200585fcfac713f4d`.
  - These are the same inputs MOTION-IK-EVIDENCE-1 §0 names.
- `cmp ik_rows.out ../motion-ik-evidence-1/compare_ik.out` reports them **identical**.
- `python -X utf8 -I check_rows.py game_solve_rows.json ../motion-ik-evidence-1/compare_ik.out <gltf>` writes `check_rows.out`.

## Rows
There are 48 rows: 4 motions × 4 chains × 3 frames. No motion lacks a chain. The frames are:

| Motion | Frames | First | Middle | Last |
|---|---|---|---|---|
| 0 | 86 | 0 | 43 | 85 |
| 2 | 127 | 0 | 63 | 126 |
| 161 | 120 | 0 | 60 | 119 |
| 193 | 422 | 0 | 211 | 421 |

The chains:
- **6:** type 24, joints 6, 7, 8, l1 26 and l2 27.
- **10:** type 24, joints 10, 11, 12, l1 26 and l2 27.
- **14:** type 23, joints 14, 15, 16, l1 44 and l2 44.
- **18:** type 23, joints 18, 19, 20, l1 44 and l2 44.

Every row is reachable. Motion 2's chain 10 has 3 unreachable frames, but none of them is a sampled frame, so no row covers the out-of-reach branch.

## Check against `compare_ik.out`
- **Statistics:** the copy computes them in the same run as the rows, and the output is byte-identical for all 4 motions × 4 chains.
- **Row values:** for each row, the end error, research end error, knee distance, root rotation difference and mid local difference were compared with the chain's maximum, after rounding to 4 decimals as `compare_ik.out` does. 0 rows go over.
- **Maxima are not hit at the sampled frames.** `compare_ik.out` keeps a maximum over every frame, and 3 sampled frames cannot hit it except where the maximum rounds to 0. A rounded row value equals the chain's maximum for:
  - end error: 48 of 48 rows;
  - mid local difference: 48 of 48 rows;
  - knee distance: 15 of 48 rows;
  - root rotation difference: 0 of 48 rows.
- **Largest row values:**
  - game end error 1.04e-13 cm;
  - knee distance from the research solve 3.79e-5 cm;
  - root rotation difference from the research solve 0.000375°;
  - mid local difference 3.4e-6°.
- **Re-solve from the row inputs alone:** the largest position difference is 0.0 and the largest quaternion component difference is 0.0. `qangle` reports 3.4e-6°, but that is its `acos` precision floor, not a real difference.
- **Unit length:** the largest deviation of |q| from 1, over 192 quaternions (4 per row), is 2.22e-16. That passes the 1e-6 limit.

## Format
The file is one JSON object.
- **Top level:** `source`, `model_file`, `lmt_file` (full paths), `units`, and `rows`, which is sorted by motion, then frame, then chain.
- **Each row identifies itself:**
  - `motion`, `chain` (the root's joint number N), `frame` (an integer, 0-based) and `frames` (the motion's frame count);
  - `frame_role`: first, middle or last;
  - `model_file` and `lmt_file`: base names;
  - `jnt_type` (23 or 24), and `joint_numbers`, which is [N, N+1, N+2].
- **`inputs`, everything `game_solve` takes:**
  - `parent_world_rot` and `parent_world_pos`: N's parent in model space, built from the animated locals;
  - `root_local_rot`: the root's animated local rotation;
  - `root_offset`, `mid_offset` and `end_offset`: the rest offsets (mOffset, the glTF node translations);
  - `target`: the end joint's translation track at that frame, in model space.
- **`outputs`:**
  - `reach` and `p0`;
  - `hinge_local`: norm(up × normalize(mid.offset));
  - `root_world_rot` (W0) and `mid_world_rot` (W1);
  - `mid_pos`: the mid joint's model-space position;
  - `end_pos`.
- **`checks`:** that frame's errors against the research solve.

**Units and frames:**
- Positions are in the glTF's units as written. No node above the skin's root joints carries a matrix or scale. These are MT units, cm, judged from the bone lengths of 26, 27 and 44.
- Everything is in model space with the model at the origin and identity rotation. Root motion (joint 255) is not applied, which is `compare_ik.py`'s choice: the IK does not change when the whole model moves rigidly.
- Quaternions are (x, y, z, w), Hamilton product in column-vector form: v' = q v q*, and world = parent ⊗ local, as in `motion_to_gltf.py`'s `qmul` and `qrot`.
- Frames are integer keys sampled by `lmt.sample`: translations linear, rotations nlerp.
- To check a solve, call it with `inputs` and compare against `outputs`: `mid_pos` to 0.001 cm, and `root_world_rot` and `mid_world_rot` to 0.01°.

## Unverified
- **The cm unit** rests on the bone lengths and on MT's convention. It is not proven from the file format.
- **The glTF's timestamp** (2026-12-02 01:28 local) is later than the MOTION-IK-EVIDENCE-1 run. The byte-identical statistics show the joint data that run used is the same, but I did not compare the files any further.
- **No row covers the out-of-reach branch** (A = 0, B = π). Motion 2's chain 10 has 3 unreachable frames; adding one of them as a row would cover it. I did not find which frames they are.
- **These rows pin `game_solve`, the Python column-form reading of `calcIk`.** That is what MOTION-POSE-1's acceptance names, but the rows are not a capture from the game.

Nothing outside `research/scripts/ik-rows-1/` was written, and I ran no git command.
