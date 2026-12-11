
Summary (five lines):
1. An NPC's attr comes from the NPC motion set table, not from the call site or the `.lmt`. `cHumanActSetNpcMotion::init`/`move` pass `9 * mTransOff` (0 or 9) for the table entry, and `.lmt` MOTION_INFO only adds bits 4, 0x4000 and 0x100000.
2. Attr bit 1 switches root motion off: `updateMotionNullParam` skips the motion's null delta. With attr 0, the seed is T and N at the start frame, not zero. This corrects the earlier report's §5.
3. Motions 0, 2, 161 and 193 have a root T.y of 0 on every frame, and their root rotation is absent or identity. No seed or mode changes any height: bake, seed-at-start and trans-off give identical numbers.
4. In motion 193 no joint goes below 0 (lowest 0.6 cm). The −15.6 cm is an armour-body coat flap skinned 100% to thigh joint 18, 21 cm in front of the bone, when Leo lies face down. The skin itself goes −3.1 cm. This is geometry, not placement.
5. One entry's motions share one attr, but the same motion is used with both values (71 bank/motion pairs). The export can't read a root-motion attr per motion; it reads only the loop bit (and 0x4000/0x100000) from the `.lmt`.

# MOTION-ATTR-EVIDENCE-1: the motion attributes an NPC plays with, and motion 193's 15 cm (037 B92, for B78)

## 0. Setup
- **IDA:** a private copy made by `bash tools/ida/private_copy.sh motion_attr_1`. Its path is `C:/ddon-dwarf-reconstructor-rust/target/ida/motion_attr_1/DDOORBIS.elf.i64`, instance `c6e107dffc6a`. `idc.get_idb_path()` confirms that path; the database is 64-bit metapc with image base 0x0. I only read it: no rename, retype, comment, patch or save.
- **Data:**
  - `D:/DDON_02030004/nativePC/rom/game_common/etc/npc/NPCMotSet.nms` (21,397 bytes, magic `nms`, version 14). This is PC data, not PS4 02020005. Its version matches the 14 that `rNPCMotionSet::load` checks, but the PS4 contents may differ.
  - `D:/DDON_02030004/nativePC/rom/npc/npc_co_full/obj/np/np400000/motion/np400000_co/np400000_co.lmt`
  - `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0005/n0005_00_combined_game_tinted.gltf`
- **Scripts and outputs:** all in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/motion-attr-evidence-1/`: `parse_nms.py`/`.out`, `talk.py`/`.out`, `placement.py`/`.out`, `joint_heights.py` with `joint_heights_193.out` and `joint_heights_000.out`, `skin_heights.py`/`skin_heights_193.out`, `low_vertices.py`/`low_vertices_193.out`. They reuse `motion-ik-evidence-1/compare_ik.py` (`game_solve`) and `motion-codec-research-1/lmt.py`.

## 1. Where an NPC's attr comes from
- **Call chain:** `uModel::setMotionEx` (0xf4ebd0) is virtual (slot 0x138, slot 0x130 is `setMotion`). Its only direct caller is `uDDOModel::setMotionEx` (0x8d9020). The NPC path goes through `uDDOModel::setDDOMotion(model, type, motNo, forcible, attr, hokan, frame, speed)` (0x8d90b0–0x8d92ba). That function calls vtable+0x138 with `attr` unchanged (it only replaces a negative hokan with 5.0). Of its 741 calling functions, 6 have Npc/NPC in their name:
  - **`cHumanActSetNpcMotion::init` (0x24dc00–0x24df17)**, the NPC idle/ambient path:
    - `sNpcManager::isTransOff(cat, no)` at 0x24de10, then `movzx r15d, al` (0x24de15);
    - `lea r8d, [r15+r15*8]` (attr) at 0x24de87;
    - `call uDDOModel__setDDOMotion` at 0x24deae with `esi=0` (type), `ecx=1` (forcible), `edx=r14d` (motNo), hokan = the entry's `mFrame` (8.0 if negative), frame = the entry's `mStartFrame` (random when `mRandomOn`), speed 1.0.
    - **Rule: attr = 9·mTransOff, so 0 or 9 (bits 1 | 8).** `cHumanActSetNpcMotion::move` (0x24df20) does the same.
  - **`sNpcManager::isTransOff` (0x7f1bf0)** returns byte +20 of `rNPCMotionSet::InfoBinary`. The DWARF type gives the members:
    - InfoBinary: `mpMotList` +8, `mMotListNum` +16, `mTransOff` +20, `mRandomOn` +21, `mTalkMot` +22, `mHeadCtrl` +24, `mTurnType` +26.
    - MotDataBinary: `mMotionNo` s16 +8, `mWait` +10, `mRandWait` +12, `mStartFrame` +14, `mBankNo` u8 +16, `mProbability` +17, `mNext` +18, `mFrame` +19, `mDispItem` +20, `mPlayMusic` +21, `mDisableCancel` +22.
    - The file is `.nms` (`rNPCMotionSet::getExt`), parsed by `rNPCMotionSet::load` (0x6aed10). It holds 8 categories of entries, each `{u8 transOff, u8 randomOn, s16 talkMot, s16 headCtrl, u8 turnType, u32 n, n × {u8 bank, s16 mot, s16 wait, s16 randWait, s16 start, u8 prob, s8 next, s8 frame, u8 disp, u8 music, u8 dcancel}}`.
    - `getMotionNo` returns `mot | bank << 8`.
  - **Other NPC callers:**
    - `nNpc::actTalkTurnInit` (0x6198a0) uses attr 1;
    - `cHumanActNpcTurn::move` (0x254de0) uses 0 or 1;
    - `cHumanActSetNpcMotMyRoom::init`/`move` use `9 * isTransOffEmoMyRoom`, and attr 0 for the type-3 layer.
- **Bits from the `.lmt` itself:** `uModel::setupMotionParam` (0xf4cd70–0xf4de38) ORs in:
  - 4 when `loop_frame < 0` (0xf4cfc2);
  - 0x4000 when `info & 1` (0xf4cfd2);
  - 0x100000 when `info & 2` (0xf4cfe2).
- **What bits 1 and 8 do:**
  - **Bit 1:** `updateMotionNullParam` loads `mAttr` and runs `test al, 1` at 0xf4f67e. When the bit is set, it jumps past the blend of that motion's null delta (decompile: `if (mAttr & 1) goto LABEL_45`). If no blended motion contributes, the flag stays 1, and the function sets `mDeltaPos` to zero and `mDeltaQuat` to identity and returns. `mPos` and `mQuat` are untouched, so **the model stays in place and keeps its orientation**.
  - **Bit 8:** `setupMotionParam` tests `al, 8` at 0xf4d5c7 and sets `mBaseTrans` to zero, so nothing carries over at a loop.
- **Seed with attr 0** (`setupMotionParam`'s final `else`, after the tests for 0x400, 2 and 0x10000): `mPrevTrans`/`mPrevQuat` = `calcMotionKey(T/N, mFrame)`, the value at the **start frame**. The earlier report's §5 says "seed zero/identity by default"; that holds only for attr 2 or the `setupMotion` reset. The NPC default is `pos = pos0 + R(q0 ⊗ N(start)⁻¹)·(T(f) − T(start))`, `quat = q0 ⊗ N(start)⁻¹ ⊗ N(f)`.
- **Which bank is np400000_co:** `uNpc::setup` (0xca5880) calls `setMotionList(this, np400000_co, 8)` (`mov edx, 8` at 0xca5c37). If the controller's flag is set it loads `np400000_fsm` instead, and `isUseLiteMotion` picks `_co_lite`. The other banks:
  - 5 = sp/fw/ff
  - 9 = sp_fsm
  - 10 = stage motion
  - 11 = fc
  - 12 = finger
  - 13 = private motion or ss

## 2. The four motions (np400000_co, bank 8)
`placement.out` (command: `placement.py <gltf> <lmt> 0,2,161,193`):

| motion | frames | loop_frame | attr bits from the `.lmt` | root T (joint 255, usage 4) | root N (usage 3) | NPCMotSet references (bank 8) |
|---|---|---|---|---|---|---|
| 0 | 86 | 0 | 0x4000 | all 0 | none | 22 entries with transOff 0, 16 with transOff 1 |
| 2 | 127 | 0 | 0x4000 | all 0 | none | 18 with transOff 0, 3 with transOff 1 |
| 161 | 120 | −1 | 0x4004 | y = 0; xz travel 42.15 cm; T(0) = (0, 0, −0.001) | present, 0° max | none |
| 193 | 422 | −1 | 0x4004 | y = 0; xz travel 184.6 cm; T(0) = (9.04, 0, −30.37) | none | none |

- 161 and 193 are not referenced in bank 8 of NPCMotSet; the (bank 5, mot 161) hit belongs to another list. Their caller (an event, quest or FSM action) was not traced.
- **Seed and mode:**
  - With transOff (attr 9), 0 and 2 play in place; with attr 0, their seed is the start frame. Either way the height is unchanged, since T is 0.
  - 161 and 193 under attr 0 move only in xz, by T(f) − T(start). The research bake (seed zero) shifts 193 by (9.04, 0, −30.37) in xz only.
- **Measured:** the IK end targets' heights are identical in the three modes for all four motions (`same in all modes: True`).

## 3. Motion 193's 15 cm
- **No seed or mode lifts the body:** the root null holds no height and no rotation.
- **The skeleton** (`joint_heights_193.out`: 132 joints, game IK applied, no joint below 0):
  - lowest joints: 85 at 0.60 cm (frame 421), 104 at 0.86, 86 at 0.94;
  - joint 0 at 10.86 cm and the thigh roots (18 and 14) at 9.23 and 13.21 cm at frame 421.
- **The mesh** (`skin_heights_193.out`: 12,370 vertices, every skin matched to the body joints by `extras.no`, no unmatched weighted joint):
  - rest pose: lowest −0.07 cm; frame 0: −0.12; frame 300: −5.15; frames 394 and 421: −15.61 and −15.54, with 207 and 206 vertices below −5 cm;
  - lowest by mesh class at 421: Mid −15.54, low −10.47, High −6.17, body skin −3.12, hair −0.69.
- **The lowest vertices** (`low_vertices_193.out`) are in `armor-body_ab210000_00`, mesh `OBJ_EQ_Mid__13` (parts_no 132–134, lod 255):
  - weight 1.0 on joint 18 (the thigh root);
  - rest position about (6.3, 51.8, 21.3): 21.6 cm from the 18–19 bone, a coat flap in front of the thigh;
  - Leo lies face down at the end of 193, so the rigid flap points into the ground.
- **Verdict:** the 15 cm is armour geometry skinned rigidly to the thigh, not the placement or the solve. The skeleton rests on the ground; the skin itself goes 3.1 cm under.
- **Next candidates, none verified:**
  1. **Equipment parts display:** whether Leo's equipment set hides parts_no 132–136 (the `cpEquip`/`uHuman` parts-display code, not read).
  2. **The joint Constraint pass:** `uModel::updateJointWorldMatrix` (0xf47940 area) runs each joint's `mpConstraint`. No constrained joint carries this flap, so this is unlikely.
  3. **cpLegCtrl:** works only on feet and hands and lowers the waist (earlier report §4).

## 4. Shared attrs per list
- Within one NPCMotSet entry, every motion plays with that entry's attr (one `mTransOff` per InfoBinary).
- Across entries, the same motion appears with both values: 71 of 319 distinct (bank, motion) pairs, among them bank 8's motions 0 and 2 (`parse_nms.out`). By entry: 254 have transOff 0 and 126 have transOff 1.
- So the root-motion attr is a property of how the motion is used, not of the motion. Per motion, the export can read only the `.lmt` bits: no-loop (4), 0x4000 and 0x100000.

## Rule for the Rust evaluator (B78)
The root-motion mode is the player's choice, not the motion's.
- **"In place"** (attr bit 1, which NPCMotSet entries with mTransOff use, and talk turns with attr 1): the model keeps pos0/q0, and only the joint tracks and the IK move the body.
- **"Travel"** (attr 0): `pos = pos0 + R(q0 ⊗ N(s)⁻¹)·((T(f) − T(s)) ⊙ scale)`, `quat = q0 ⊗ N(s)⁻¹ ⊗ N(f)`, with s the start frame (0 for a viewer), not a zero seed.
- **Loop:** take it from the `.lmt` (`loop_frame < 0` means play once, attr 4). With attr 9, bit 8 zeroes `mBaseTrans`, so nothing carries over at a loop.
- **Heights:** on np400000_co the root null has no height or rotation on the four motions measured, so the mode never changes heights.
- **Feet acceptance:**
  - measure it on the IK end targets (joints 16 and 20, rest height 10.0 cm), not on vertices;
  - motion 0 stays at +0.013/+0.024 cm and motion 2 at +0.004/+0.196 cm over every frame, within 0.5 cm;
  - 161 (feet rise to +8.8 cm) and 193 (collapse; feet −5.5 to +35.8 cm) are not standing motions;
  - 193's −15.6 cm vertex is the armour flap skinned rigidly to thigh 18, which no root mode or ground pass explains.

## Not verified
- The NPCMotSet contents are PC 02030004 data, not the PS4 build; only the format version matches.
- Which caller plays np400000_co 161 and 193 (not in NPCMotSet bank 8), and so their attr.
- What attr 0x4000 (`info & 1`, set on all four motions) and 0x100000 do: no `test` on those bits of `mAttr` turned up in `uModel::`, `nMotion::` or `uDDOModel::` code. The 0x4000 test in `updateJointWorldMatrix` is on `mMotionCalcFlag`, not on `mAttr`.
- Whether `uHuman::callbackPreSetMotion` or the setMotion callbacks change the attr. They get it by value, and `setDDOMotion` passes its own copy to `setMotionEx`.
- Whether the root T.y is 0 for every np400000_co motion: measured on 4 motions only.
- Whether the game hides parts_no 132–136 for Leo, and whether the game itself shows the flap through the ground.
