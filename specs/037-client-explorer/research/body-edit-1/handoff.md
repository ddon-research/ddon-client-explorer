# plan-BODY-EDIT-1 (037 B2135): handoff

Implementer (IDA variant), 2026-12-04, 11:26 to 13:05 (WEST, by `date`). Lane `D:/ddon-client-explorer-wt/model-vertex-1`, branch `body-edit-1` from main 91f202c: `5db99e4` (signed). Builds went to `CARGO_TARGET_DIR` on C (`.claude/worktrees/agent-a0501480a16e67d41/target/explorer-target`). Nothing pushed.

## Result

- **Leo's body edit is applied.** `npc export 5` reads the male preset edit and muscle table, applies Leo's height (189), build, fat and muscle, and poses 69 body joints. The head scale is 1.125 on every face joint, and joint 106 takes the neck constraint. The output line is `body	n0005_00	human_m_preset and human_m_muscle: 69 body joints posed, head scale 1.125`.
- **The edit node's not-applied line is gone.** Completeness went from 129 resolved and 10 not applied to 132 resolved and 9 not applied (`npc-export-5-before.txt`, `npc-export-5-after.txt`). The nine left are the view-space albedo blends and the eye colours, which LEO-LOOK-1 already named.
- **The count: character step 2, 11 → 12 of 24.** Both the face and the body edit are applied; nothing of the edit is named as not applied.
- **Renders (EEVEE, the whole figure at the bind pose), in the agent worktree's scratch `C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/agent-a0501480a16e67d41/target/scratch/body-edit-1/`:**
  - before: `body-before-front.png` and `body-before-left.png`;
  - after: `body-after-front.png` and `body-after-left.png`.
  - Leo is taller after the change: his top goes from 182.5 to 193.2, the feet stay on the floor, the head is larger and the belly fuller. Nothing tears. The import is `FINISHED` both times, with 46 meshes and a 132-joint armature (`blender-before.txt`, `blender-after.txt`).
- **Joint checks on Leo** (local matrices in the scene):
  - joint 0 is at y 111 → 115.487, which is `111 · 1.05 · (−1.013 + 111) / 111`;
  - joint 2 is at y 15 → 16.013, which is `15 − mKoshiOffset`;
  - joint 106 is at y −5.682 → −4.62, which is `−5 − mFat`, for an `mFat` of −0.380.

## 1. The rule (IDA 9.5, a private copy, read only)

- **`cpCharacterEdit::createConstraint`** (0x45a980) sets up the constraints and the function that adjusts each one:
  - Body joint `BodyJntNo[k]` (0x24fc4d0, u32[37]) gets `mpCnsEdit[k]`. Joint 0 is adjusted by `adjustCOG` (0x45b390), joint 152 by `adjustWeaponNull` (0x45b4b0), and every other joint by `adjustBody` (0x45bf70).
  - The fingers, joints 22 to 53, get `mpCnsEdit[37..68]`, adjusted by `adjustBody`.
  - The twelve `uCnsScaleFix` (joints at 0x1bef010, constraints at 0x1bef040) each name the constraint of their own joint, so after `adjustBody` they change nothing.
- **When the constraints run:** `uModel::updateJointWorldMatrix` (0xf478e0) works through the joints with each parent before its children. For each joint it computes the world matrix, the parent's world matrix times the local one, and then runs the joint's constraint.
- **`cpCharacterEdit::updateBody`** (0x45d850) prepares the values:
  - First `cEditParam::copyConstValue` (0x98010, copying at 0x98080) loads `RES_ID_HUMAN_{M,F}_PRESET_EDT` from `character_edit_common`. It copies every member's range, and the values of 17 members, into the edit.
  - Then it loads `RES_ID_HUMAN_{M,F}_MUSCLE_EDT_MUSCLE`.
  - The `M` files are used for body type 0, the `F` files otherwise. They are `obj\pl\pl000000\edit\preset\body\human_{m,f}_{preset,muscle}`.
- **`cpCharacterEdit::calcBodyEdit`** (0x45dd30) sets each constraint:
  - **The height rate** is `h = mHeight / 180`.
  - **The arm, leg and body rates** are `(h − 1) · rate + 1`, where rate is `…RateP` over 180 and `…RateM` at or under it.
  - **The head scale** is `mHeadScale = mHeadSize + (h − 1) · mHeadRate{P,M}`.
  - **The hip and thigh scales:** `mKoshiScale` and `mThighScale` are rewritten from `mKoshiSize` between their ranges.
  - **Each scale** is a rate times the record's shape plus its own term. The shape is the record's `fat − 1 + muscle − 1`, from `getMuscle(i)` (0x461150). It reads record `i` of the muscle table through `rTbl2::getData` (0x1a7df10), which returns none past the last record. The fat is `v·mFatP + (1−v)` above 0 and `(v+1) − v·mFatM` at or under 0. The muscle is `m·mMuscle + (1−m)`.
  - **The translations:** joint 2's y is `15 − mKoshiOffset` and joint 3's y is `mNeckOffset + 26`. The thighs, joints 14 and 18, have x `mKoshiScale · (∓9 / (shape.x + mKoshiScale))`. Joint 0's multiplier is `h · (mKoshiOffset + 111) / 111`. Joint 106's y is `−5 − v` at or under 0, and `−6v − 6.5` above.
  - **The constants:** each one is read from the function's constant pool by address, 15 in all (0x1f1bdb0 to 0x1f1bdf0). `body_rule.py` dumps the pools, `BodyJntNo`, the scale-fix tables and the `uCnsEdit` member offsets into `body_rule.json`. `body_consts_check.py` checks every constant `body.rs` cites against the pool at its address, and `BodyJntNo` against the table. It reports 15 constants checked, 37 joints and 0 failed.
- **How each adjust works:**
  - **`adjustBody`:** each axis keeps its direction and takes the constraint's scale. The position is the parent's world matrix times the local translation, with the components `mTransFlag` names replaced by the constraint's.
  - **`adjustCOG`:** the position is the local translation times the constraint's, in the model's space.
  - **`adjustWeaponNull`:** the axes keep their directions, unscaled. The position is the parent's position plus the parent's axes, unscaled, times the local translation times `h`.
  - **`adjustFacial`:** the face joints take an absolute world scale, the posed scale times `mHeadScale`. Their axes are the parent's times the posed rotation. For joint 106 the scale is also multiplied by `mpCnsEdit[31]`'s, the x and z of the translation add its translation, and y is its y.
- **Inferences** (each marked in the code):
  - Joint 106 has both a body and a face constraint, and the face's is the one its pose shows. `adjustFacial` folds the neck constraint into its own pose, which it would not need to do if `adjustBody` ran after it.
  - The fat adjust is zero at the bind pose. That is `mFatAdjust` and `mFatAdjustTrans`, which `cpCharacterEdit::updateFatAdjust` (0x460820) moves frame by frame toward the motion's `rFatAdjust` values.

## 2. The explorer change

- **The domain:**
  - `character_edit::body`: `BodyEdit::new(&EditValues, &[CCharacterEditMuscle])`, `copy_constants`, and `BodyConstraint` with its `Adjust` of `Cog`, `Body` or `WeaponNull`.
  - `character_edit::pose`: `CharacterPose { body, face }.pose(&[SkeletonJoint]) -> Vec<Mat4>`. It walks the skeleton in world space and returns each joint's new local matrix.
  - `face.rs` gains `FaceConstraint::transform`. `FaceEdit::pose` stays as it was.
  - The domain reads no file.
- **The CLI:**
  - `npc/body.rs` fetches the preset edit and the muscle table under the new edge `body preset <edit|muscle>`.
  - `scene::Pose` now takes the whole skeleton. Its parents come from the glTF nodes' children, sorted by depth.
  - `npc.rs` drops the edit node's line.

## Gates (seconds)

| Gate | Result | Seconds |
|---|---|---|
| Rows: `cargo test -p ddon-client -p ddon-cli --test body_edit --test face_edit --test npc --test model_edit` | body_edit 15, face_edit 15, npc 14, model_edit 27 pass (`gates/001-…log`) | under 1 each (build aside) |
| Plant: shape as `fat + muscle − 1` | 6 of the 15 body_edit rows fail; restored | |
| clippy `-p ddon-client -p ddon-cli --all-targets -D warnings` | clean | |
| `xtask check` on 5db99e4 (C target) | exit 0: schemas, lint, deny, coverage (workspace 88.0%, ddon-cli 84.8%, ddon-client 90.6%; `xtask-check.txt`) | 753 (cold C target) |
| `npc export 5`, before (main 91f202c) | exit 0, 129 resolved, the edit line | 31 |
| `npc export 5`, after | exit 0, 132 resolved, 9 not applied, the body line | 84 (cold page cache beside the build) |
| Blender 5.3, import and two renders, each | `FINISHED`, 46 meshes, 132-joint armature | 10 and 7 |
| `body_consts_check.py` | 15 constants, `BodyJntNo`, 0 failed | under 1 |
| `conformance` | not run: no conformance row changed | |

`git merge-tree --write-tree main HEAD` on the lane gives `6998bab0ae10b4ba16c430de4428f012deb14769`, with no conflict. Main is 91f202c, which is the branch's base.

## Left

- **The weapons on scaled joints.** Leo's sword hangs at joint 13 (`mpCnsEdit[21]`), and in the scene it inherits that joint's posed scale. `uCnsWeapon::adjust` (0x8c6930) renormalises the joint's axes and scales them by `mFatRate` times the joint's local scale, and the export does not model that yet. The difference is a few percent of the weapon's size for Leo. This moves no count; the proposal is a small package.
- **The fat adjust under a motion** (`updateFatAdjust`, `rFatAdjust`) is a run-time part, like the idle motion. At the bind pose it is zero.
