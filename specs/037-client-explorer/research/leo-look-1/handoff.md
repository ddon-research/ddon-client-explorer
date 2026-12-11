# plan-LEO-LOOK-1 (037 B2130): handoff

Implementer, 2026-12-04, 08:54 to about 10:15 (WEST, by `date`). Lane `D:/ddon-client-explorer-wt/model-vertex-1`, branch `leo-look-1`, tip `ab3fc13` (1 signed commit on main 143ed91). Nothing pushed.

## Result

- **The cell (character, step 2): still limit, 11 of 24.** The weapons and 10 of the 12 look lines are applied, and the eyes' 2 lines are a permanent limit. The face shape is not: Leo's edit sets eye preset 3, nose preset 1, mouth preset 5 and 53 sliders that are not 0, so look 00's face differs from the bind face. Its rule is far past one hour to read (below), so the cell does not move.
- **Render (EEVEE, look 00, bind pose):** `C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/agent-a5e9f638c61c090a4/target/scratch/leo-look-1/n0005_00-front.png`, `-back.png` and `-left.png` (`blender_npc.py` here renders three views). The sword hangs at the left hip, hilt forward, blade down and back. The shield sits on the left upper arm (joint 11), not on the back: `primary` row 2 names joint 11 for its normal, hold and damage poses alike (below).

## 1. The weapon transform (ELF, IDA 9.5 on a private copy, read only)

- **Row selection.** `cpEquip::setEquip` makes two models for each weapon item: `uWeapon::createWeaponModel(WepCategory, …, MODEL_TYPE_PRIMARY)` and the same with `MODEL_TYPE_SECONDARY`. For a bow (7) the second uses `QUIVER` (10) with parts 0 and colour -1. `uWeapon::createWeaponModelCore` (0xd58e40) takes model `mpModelRes`, or `mpModelRes2` for the secondary. It takes the offsets `RES_ID_PRIMARY_WPN_OFS` / `RES_ID_SECONDARY_WPN_OFS` of the archive `Human` by model type, and row `index` = the weapon category. It copies the 4 poses, converting `mRot` by 0.017453292.
  - The old export took `secondary` for the sub weapon. Leo's shield is the primary model of a category-2 item, so it now takes `primary` row 2. Swords have no `mpModelRes2` (0 in all their rows).
- **Pose.** `uWeapon::updateOffset` (0xd5a4a0): a human out of battle is `WPN_MODE_NORMAL`, which gives `mOffsetNo` 0, the first pose.
- **Matrix.** `uWeapon::callbackUpdateMatrix` (0xd59a00), read at its offsets 0x2580 to 0x25d8, writes the MT row-vector matrix `m[0] = (cy·cz, cy·sz, −sy)`, `m[1] = (sx·sy·cz − cx·sz, sx·sy·sz + cx·cz, sx·cy)`, `m[2] = (sx·sz + cx·sy·cz, cx·sy·sz − sx·cz, cx·cy)` = `Rx·Ry·Rz` (row vectors). That is X first, then Y, then Z; as a column matrix it is `Rz·Ry·Rx`.
  - `uCnsWeapon::adjust` (0x8c69ca), `mConstType` 0: the weapon's world is `R · T(ofs) · J`, with `J` the owner's joint `mJointTable[mJntNo]` (by joint number), its rows normalised. So the glTF attachment is `T(mOfs) · Rz · Ry · Rx` under joint `mJntNo`.
  - `mConstType` 1 copies the owner's joint matrices: joined. `mFat` scales the offset only where a joint's row is longer than 1.
- **Leo's numbers** (`npc-export-5.log`, `weapon` lines):
  - `primary` row 1 (sword): joint 13 (waist, world (0, 111, 0)), rot (0, 122, −77), ofs (22, −4.3, 5.4).
  - `primary` row 2 (shield): joint 11 (left upper arm, (43, 149, −4); `joint_world.out.txt`), rot (0, −30, −10), ofs (13, 0, 0).
  - The weapons' own root joints are the identity.
- **Row:** `tests/npc.rs` `a_weapon_turned_about_x_then_z_and_a_shield_by_the_primary_offsets`. It turns the sword 90° about X, then 90° about Z, so X goes to Y, Y to Z and Z to X, plus the shield at `primary` row 2. Mutation: the old order (`Rx·Ry·Rz`) fails this row; restored.

## 2. The 12 look lines

- **`fDetailNormalPower`, 10 skin materials: applied.** Program 2185 l.72-85 (`shader_evidence.txt`): `n.xy = 2·(N.wy − 127/255) + 2·p·(D.wy − 127/255)`, D read at `uv · fDetailNormalUVScale`, and `z = sqrt(max(1 − x² − y², 0))`. `$Globals` offsets 8 and 9 are the power and the scale.
  - New `model/detail_normal.rs` bakes the detail map into the normal texture for every `FBumpDetailNormalMap` material at a power other than 0. Leo's 6 body materials (0.2866) share `pl000000_body_NM_HQ.detail.png`. The 4 face materials are at 0, where the normal map alone is what the program draws.
  - The edit's `fDetailNormalPower` lines are gone. Rows: `the_detail_normal_map_is_baked_into_the_normal_map_at_its_power` (3), `a_normal_texel_takes_the_detail_texel_at_its_power` (4).
- **`fAlbedoColor`, 2 eyes: a permanent limit, named.** The `FAlbedoMapAdd` programs (6 of them: 1858, 1867, 1949, 2510, 2886, 3016, one formula) write `a.rgb²·fAlbedoColor + b.rgb²·C.rgb·C.w·b.a`, with `a` the albedo map at the view-space normal. The eye colour therefore tints a view-dependent read, which glTF has no texture coordinate for. The line now says so.

## 3. The face shape: not applied; what the code does

- `cpCharacterEdit::setupEyePreset` / `Nose` / `Mouth` load `eye<n>_fedt_jntpreset` (`RES_ID_FEDT_JNTPRESET`, rFacialEditJointPreset) by `mRequestedNo`.
- `cpCharacterEdit::calcFacialEdit` (0x45f630, 735 lines decompiled) does the rest:
  - It sets 65 face constraints `uCnsEdit[69+n]` from the normal face's preset (`RES_ID_FACIAL_NORMAL_JOINT_FEDT_JNTPRESET`): translation, scale, and an XYZ-degree quaternion.
  - Per `EyePresetJntTbl`, `NosePresetJntTbl` and `MouthPresetJntTbl` it stores the preset's difference from that face.
  - It adds the sliders: inline (`mSokutoubu`, `mHitai`, `mMayukaiten`, `mMikentakasa`, `mMikenhaba`), then through `calcMemoto`, `calcHoho`, `calcMe`, `calcMimi`, `calcUehoho`, `calcShitahoho`, `calcHana` and `calcKuchi` (each its own table of factors per joint).
- Applying it means those 9 functions, the three joint tables and `uCnsEdit`'s update, which is well past the hour. The edit node's not-applied line now names this.

## Gates (seconds)

| Gate | Result | Seconds |
|---|---|---|
| Rows `cargo test -p ddon-cli --test npc --test model_materials --test model_edit` | 8, 45 and 27 pass | under 1 |
| clippy `-p ddon-cli -p ddon-client --all-targets -D warnings` | clean | |
| `xtask check` on ab3fc13 | exit 0; coverage ddon-cli 84.7%, workspace 87.8% (`xtask-check-ab3fc13.log`) | 836 (coverage 575, beside the export) |
| `npc export 5` | exit 0; `completeness 125 resolved, 6 missing (6 run-time only), 10 not applied` (126 before: the `secondary` table is no longer read) | 230 (beside the xtask check) |
| Blender 5.3 import and 3 renders | exit 0; 46 mesh objects, 132-joint armature, 43 skinned (`blender-import.log`) | 39 |
| `conformance` | not run: no conformance row changed | |

`git merge-tree --write-tree main HEAD` on the lane gives `b1ca1d415ce004f425a6dc07f4b844706d47993f` with no conflict (main ae3773e).

## Left as limits

- **Permanent:**
  - the eyes' `fAlbedoColor` and the equipment's `tAlbedoBlendMap` read at the view-space normal (16 lines): glTF has no view-space coordinates;
  - `tEnvMap` `scr\sky\DDCube0_CM` (6): a render target drawn at run time.
- **Not permanent:**
  - the face shape (above);
  - the pose is the bind pose; the idle motion is not part of the look.

## For the coordinator

- Proposal, moves character step 2 (11 → 12 of 24): the face shape. Read `calcFacialEdit`, the 8 `calc*` slider functions and `uCnsEdit`'s update, then apply them as joint transforms on the body's face joints. A package of its own (M to L); the recompilation source has these as stubs.
