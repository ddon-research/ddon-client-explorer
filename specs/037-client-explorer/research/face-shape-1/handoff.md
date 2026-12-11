# plan-FACE-SHAPE-1 (037 B2131): handoff

Implementer (IDA variant), 2026-12-04, 10:08 to 11:25 (WEST, by `date`). Lane `D:/ddon-client-explorer-wt/model-vertex-1`, branch `face-shape-1`: `80b5518` (the change, signed), `1158f4b` (main 6b1b94b merged in, signed) `247365b` (the face rows named for the wide-tuple lint, signed) and `bf2185d` (the npc rows' fake client in its own test module `tests/npc_client`, for the 800-line pin; signed). Nothing pushed.

## Result

- **Leo's face is posed.** `npc export 5` reads the normal face and Leo's eye preset 3, nose preset 1 and mouth preset 5, applies his 53 non-zero face sliders, and poses 64 of the body's 65 face joints in `n0005_00.gltf` (`face	n0005_00	eye preset 3, nose preset 1, mouth preset 5: 64 face joints posed`).
- **The count: 11 of 24 before; 12 of 24 if the coordinator rules the remaining line out of the cell.** The edit node's face-shape line is gone. In its place is a narrower line for the **body edit's** share of the face pose, which this package does not apply:
  - `adjustFacial` multiplies every face joint's scale by `mHeadScale`. `calcBodyEdit` sets it from `mHeadSize` (1.070 for Leo) and the height rate.
  - Joint 106 also takes the body constraint `mpCnsEdit[31]`: its `y` comes from `mFat` (`calcBodyEdit`, `mpEditParam[515]`) and its scale from `getMuscle(0x15)`.
  - The rest of the body edit is not applied anywhere in the export either (`mHeight` 189, `mNeckOffset`, `mFat`, …), and the export does not name it. Applying it is a package of its own (`calcBodyEdit`, `adjustBody`, `getMuscle` and `rCharacterEditMuscle`).
- **Renders (EEVEE, the head, bind pose), in the agent worktree's scratch:**
  - before: `C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/agent-a0501480a16e67d41/target/scratch/face-shape-1/face-before-front.png` and `-left.png`;
  - after: `…/face-shape-1/face-after-front.png` and `-left.png`.
  - After the change, the brows are lower and turned in, the eyes narrower, the nose longer, and the mouth and jaw narrower. No mesh tears, and the import is `FINISHED` both times (`blender-before.txt`, `blender-after.txt`).

## 1. The rule (IDA 9.5, a private copy, read only)

- **Which constraint drives which joint.** `cpCharacterEdit::createConstraint` (0x45a980) gives joint `FacialJntNo[n]` (0x24fc570, u32[65]: 80 to 120 and 200 to 223) the constraint `mpCnsEdit[69+n]`, with `cpCharacterEdit::adjustFacial` (0x45cc00) as its adjust delegate.
- **`cpCharacterEdit::calcFacialEdit`** (0x45f630) sets each constraint in this order:
  - **The normal face.** From record `n` of the normal face (`RES_ID_FACIAL_NORMAL_JOINT_FEDT_JNTPRESET` in `character_edit_common`), it sets `mOrgTrans`, `mOrgScl` and `mOrgQuat`. `mOrgQuat` is `nDDOMath::calcQuaternionFromRotationXYZ` (0x5b2d70) of `mRot`·0.017453294, which is `qz·qy·qx`. It then sets `mTrans = mOrgTrans`, `mScl = (1,1,1)`, `mQuat = identity` and the preset members to zero. The 0x25fe2e0/2f0/500 constants are not loaded in the database. They are read as zero, one and identity, because `uModel::initJointLocalMatrix` initialises a joint from them (an inference, marked as one).
  - **The presets.** For record `i` of the eye, nose and mouth presets, it takes the constraint `EyePresetJntTbl[i].mCnsNo` (0x24fc680, 18 records), `NosePresetJntTbl` (0x24fc710, 7) or `MouthPresetJntTbl` (0x24fc750, 16). It sets `mPresetTrans = trans − mOrgTrans`, `mPresetScl = scale − mOrgScl` and `mPresetQuat = mOrgQuat⁻¹ · preset` (conjugate over the squared length; Hamilton product, checked lane by lane).
  - **The sliders.** First the inline ones (`mSokutoubu`, `mHitai`), then `calcMemoto`, `calcHoho` and `calcMe`, the inline `mMayukaiten`, `calcMimi`, the inline `mMikentakasa` and `mMikenhaba`, then `calcUehoho`, `calcShitahoho`, `calcHana` and `calcKuchi`. They give:
    - **306 terms** of the form `member.axis += slider · factor`;
    - **19 turns** of the form `mQuat = mQuat · rot(axis, slider·degrees)`: X in `calcHana`, Z in `calcMe`, and the ears in `calcMimi` about stru_25FE320, taken as +Y. That constant is unloaded too, and is passed as `UpY` at its other call sites (an inference).
    - **One derived input:** `calcMemoto` reads `mMabisasijyouge` as `−v/2` at or under 0 and `−v` above.
  - **The eyelids.** The pairs (78,82), (79,81), (85,89) and (86,88) each take `mEyeAnimScaleY = (upper.mTrans.y − lower.mTrans.y) / (normal upper.y − normal lower.y)`, or 0 at a distance of at most ε.
- **`adjustFacial`** poses the joint's local `(t, r, s)`:
  - translation `(t − mOrgTrans)` (its `y` times `mEyeAnimScaleY`) `+ mTrans + mPresetTrans`;
  - rotation `mPresetQuat · mQuat · mOrgQuat⁻¹ · r`;
  - scale `(s − mOrgScl + mScl + mPresetScl) · mHeadScale`.
  - For joint 106 (byte 0x6a of the joint) it also multiplies the scale by `mpCnsEdit[31]`'s scale and adds its translation, with `y` replaced by the body constraint's `y`.
- **How the tables were read.** `face_rule.py` walks the Hex-Rays ctree of the 9 functions and writes `face_rule.json`. Each factor's value comes from the decompiler's number node, and the script finds that value in the rodata operands of the function's own instructions, recording its address (300 of 300 non-unit factors found). The tables of joint numbers were read from the ELF by address with `ida_bytes`. `face_terms_gen.py` writes the explorer's `character_edit/face/terms.rs` from the JSON, with each row's statement address beside it. No factor was typed by hand.
- **Checked against the data.** The normal face's 65 records have `jnt_no` equal to `FacialJntNo`, and all their rotations are 0, so `mOrgQuat` is the identity in practice. eye3's record 0 is joint 87 (`EYE_CONSTRAINTS[0]` = 76 → `FacialJntNo[7]` = 87).

## 2. The explorer change

- **The domain:** `ddon_client::character_edit::face` (`FaceEdit::new(&EditValues, &FacePresets)`, `FaceEdit::pose(joint, Mat4)`, `NECK_JOINT`) and `face/terms.rs`. It takes the records and computes; it reads no file.
- **The CLI:**
  - `npc/face.rs` fetches `obj\pl\pl000000\edit\preset\face\{facial_normal_joint, eye<n>, nose<n>, mouth<n>}` under the new edge `face preset <part>`, and refuses a missing one by its path.
  - `scene::assemble` takes a `Pose` and applies it to the skeleton's joint nodes after every part is joined, so the joined parts' check against the skeleton's bind matrices is unchanged.
  - The edit node's line is now the body edit's.
- **Completeness:** 125 resolved → 129 (the four presets); 10 not applied before and after (`npc-export-5-before.txt`, `npc-export-5-after.txt`).

## Gates (seconds)

| Gate | Result | Seconds |
|---|---|---|
| Rows `cargo test -p ddon-cli -p ddon-client --test npc --test model_edit --test face_edit` | npc 12, model_edit 27, face_edit 15 pass (`gates/001-…log`) | under 1 each (build aside) |
| Plant: the slider's factor skipped (`+= value`) | 6 of the 15 face_edit rows fail; restored | |
| clippy `-p ddon-client -p ddon-cli --all-targets -D warnings` | clean | |
| `xtask check` on bf2185d (schemas, lint, deny, coverage) | exit 0; coverage workspace 87.9%, ddon-cli 84.8%, ddon-client 90.4% (`xtask-check.txt`). Two earlier runs failed in lint: the wide tuples in `face_edit.rs` (fixed at 247365b) and `tests/npc.rs` at 854 lines (split at bf2185d) | 280 (332 and about 30 for the failed runs) |
| `npc export 5`, before (leo-look-1's release binary) | exit 0, 125 resolved | 146 (beside a cold release build) |
| `npc export 5`, after | exit 0, 129 resolved, the face line | 24 |
| Blender 5.3, import and 2 head renders, each | `FINISHED`, 46 meshes, 132-joint armature | 14 |
| `conformance` | not run: no conformance row changed | |

`git merge-tree --write-tree main HEAD` on the lane gives `f2c5424734b2abdd908d17a4cc3b7197567318e6` with no conflict (main c796c54, lane tip bf2185d; main 6b1b94b was merged in at 1158f4b).

- The after export ran on the tree before a clippy-only refactor: `FaceEdit::new` was split into four functions and the `face` line moved into `npc/face.rs`. The output is the same.
- The release build in the lane was cold. The brief said not to set `CARGO_TARGET_DIR`, so the warm build under `C:/…/target/explorer/model-vertex-1` was not used: 13 min.

## Left

- **The body edit (not permanent):** `mHeadScale`, joint 106's neck constraint, and the whole body's shape (`calcBodyEdit`, `adjustBody`, `getMuscle` with `rCharacterEditMuscle`). Proposal: it moves character step 2's last named face line and the body's shape. A package of its own (M).
- **Still limits:** the eyes' `fAlbedoColor` and the view-space albedo blends (permanent, as LEO-LOOK-1 named them), and the idle motion (the pose is the bind pose).
