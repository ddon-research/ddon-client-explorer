
Summary (five lines):
1. Leo (n0005) has no motion file of his own. As a uNpc he plays the shared NPC lists `obj\np\np400000\motion\*` (13 files; the full-stage set holds 496 motions). He also has 16 cut-scene lists named for him, `event\…\list\motion\npc0005_000` (267 motions). All 29 resolve, and the measured tree is below.
2. The client's files use 12 codecs, and all 12 decode, checked over every one of the 1,818 `.lmt` files. The ELF gives each codec's key size, bit layout, the −8 bias and the scale, and DWARF gives the record types. Each quantised component's stored value runs from 8 to the codec's top value minus 8 (for 7 bits that is 8..120). In all 1,414,355 keyed tracks the key frame counts add up to `frame_num − 1`.
3. Decoded motions play on a copy of Leo's tinted glTF in Blender 5.3 headless. Limbs keep their length, and in the idle and stepping motions the feet stay on the ground. The arms and legs are not stored as plain rotations: the game solves them by two-bone IK, so the export has to work them out frame by frame ("bake" them). Every chain end reaches its target exactly.
4. Way back: re-encoding a key from its decoded value before normalising, with the stored range and bottom, gives back 100% of the raw keys. After normalising (what a glTF round trip gives) only 37–70% of rotation keys match, so an unchanged track must keep its raw bytes. `verify` already round-trips rMotionList, because the motions are kept as bytes (13 of 13 in the NPC folders).
5. The cut is four CLI packages: (1) codec, (2) pose evaluator with IK bake, (3) `motion export`/`import`, (4) the NPC's motion set in `npc export`. The enemy export (B67) shares 1 to 3.

---

# MOTION-CODEC-RESEARCH-1: an NPC's motions as glTF animations (037 B46)

Scripts and their outputs: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/motion-codec-research-1/`. Renders and glTF: `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0005/motion/`. Python runs as `python -X utf8 -I <script>`. Time used: about 30 of the 90 minutes. No git state, code, client file or IDA database was changed.

## 1. The motion tree (Leo, n0005)

**How the game picks the lists** (corroboration only: IDA's `DDOORBIS.elf.c`, `uNpc::setup` at lines ~4537470–4538100, and `sNpcManager::loadCoMotionArc` / `loadFsmMotionArc` at ~3683740):
- `sNpcManager` loads the archive `npc_co_full`, or `npc_co_lite` where `isUseLiteMotionStage(StageNo)` holds, plus `npc_co_fsm` for FSM NPCs.
- `uNpc::setup` creates rMotionList and rMotionParam pairs by path and calls `uModel::setMotionList(this, res, slot)`:
  - slot 8: `np400000_co` (or `_co_lite`, or `np400000_fsm` for FSM NPCs);
  - `np400000_sp` (`_sp_lite`; for FSM NPCs `_sp_fsm` in slot 9);
  - slot 5: `np400000_fw`, or `np400000_ff` under a flag IDA mislabels, and NPC ids 6000–6009/6100 take a branch of their own;
  - slot 10: the stage's `RES_ID_STAGE_MOTION` from `st%04d`;
  - slot 11: `np400000_fc`;
  - slot 12: the fingers, `np400000_cof`;
  - slot 13: `np400000_ss` (`_ss_lite`).
- `elf_motion_paths.sh` scans the ELF's strings. The ELF names only these 12 `np400000` motion paths plus `pl000000\motion\finger\m0000_cof`. The player's `m0000_*` lists are not named by `uNpc::setup`.
- `n0005.arc` holds only `edit\n0005_00.ned/.edt`, `n0005_01.ned` and voice files: no motion of its own.
- rNPCMotionSet (which motion an NPC plays when) was not traced.
- The slot numbers come from an IDA decompile in which variables are reused (`sArchiveManager_2`), so they are leads.

**The tree:** `tree.py` writes `tree.out`. A resource id is `0x76820d81<<32 | jamcrc(path)`. Status is Resolved for every node: a loose file plus its archive.

| List (path) | Resource id | Archive | Slots | Motions | Tracks | Frames |
|---|---|---|---|---|---|---|
| np400000_co\np400000_co | 76820d8173b130f6 | npc_co_full | 256 | 213 | 8,584 | 32,783 |
| np400000_co\np400000_co_lite | 76820d810def2a65 | npc_co_lite | 256 | 42 | 1,960 | 5,852 |
| np400000_fsm\np400000_fsm | 76820d815d014c12 | npc_co_fsm | 256 | 209 | 8,260 | 31,498 |
| np400000_sp\np400000_sp | 76820d8141be60d1 | npc_co_full | 177 | 132 | 4,780 | 17,890 |
| np400000_sp\np400000_sp_lite | 76820d81532fc59f | npc_co_lite | 64 | 1 | 35 | 201 |
| np400000_sp\np400000_sp_fsm | 76820d814587785a | npc_co_fsm | 70 | 26 | 914 | 4,425 |
| np400000_ss\np400000_ss | 76820d81657d5da5 | npc_co_full and npc_co_fsm (same path) | 137 | 78 | 2,698 | 12,167 |
| np400000_ss\np400000_ss_lite | 76820d813f3d6a53 | npc_co_lite | 72 | 2 | 70 | 527 |
| np400000_fw\np400000_fw | 76820d81770d473f | npc_ex_mot | 111 | 42 | 1,537 | 2,985 |
| np400000_ff\np400000_ff | 76820d81742c1892 | npc_ex_mot | 83 | 21 | 801 | 1,432 |
| np400000_fc\np400000_fc | 76820d8119695f0e | npc_ex_mot | 13 | 4 | 65 | 426 |
| np400000_finger\np400000_cof | 76820d817fe8b35f | npc_common | 31 | 27 | 864 | 48 |

- **Full-stage set** (co, sp, ss, fw, fc, cof): 213 + 132 + 78 + 42 + 4 + 27 = **496 motions**.
- **Event lists:** 16 files `event\stXXXX\evNNN\list\motion\npc0005_000`, from 5 to 52 motions each, **267** in all, at 236 tracks per motion. rScheduler loads them as inner resources, so they are cut-scene only. Each file's id and counts are in `tree.out`.
- The player body's lists in `Human.arc` (`m0000_co/dm/em/emo/gp/pw/sp`, `finger\m0000_cof`) are in `tree.out` for comparison only.

## 2. The codecs

**Where the evidence comes from:**
- **Records:** DWARF, in the bundle's `output_2026-12-01_024_merge900/shared/nMotion.h`: `MOTION_PARAM` (header = `type:8 usage:8 jnt_type:8 jnt_no:8`), `MOTION_PARAM_EX{vrange, vbottom}` and every key struct with its bitfields. The PC offsets come from the explorer's `ddon-schema/src/pc32/motion.rs`: MOTION_INFO 0x3c and MOTION_PARAM 0x24.
- **Bodies:** in the bundle, every `nMotion::from*` decoder is a stub. `fromFloat16`/`fromFloat8` are approximate, and only the dummy getters are proven. So the decode facts come from the ELF itself:
  - `elf_tables.py` reads `nMotion::MotKeyFuncList` at 0x247b470 (16 × {paramSize, getFrame, getParam}) and the decoders' SIMD constants;
  - orbis-objdump disassembles `fromQuat32/40/48/64`, `fromQAxisX32` and `getFrame_KEY<T>` (`disasm_*.txt`);
  - IDA's `.elf.c` corroborates the `−8` and `1/65520` and `1/240` in the linear decoders.
- **Interpolation** (`calcMotionKey`, IDA): each key stores the frame count to the next key, and 0 means hold. Within a key t = local frame / count. Vectors are lerped. Rotations are nlerped: negated when the dot product is below 0, then normalised (the disassembly's add/sub branch).

**Codec table.** Track counts are for the whole client (`stats_all.py` writes `stats_all.out`; motions with `D_MOTION` set, 7,451 of them, are counted again) and for np400000_co. The stored-value range is the measured min..max.

| type | DWARF name | key bytes (ELF) | layout (bit 0 = LSB) | decode | range/bottom | frames field | all files | np400000_co | measured stored values |
|---|---|---|---|---|---|---|---|---|---|
| 1 | VECTOR3_CONST | 0 | `MOTION_PARAM.value` | value | – | – | 639,486 | 992 | – |
| 2 | QUATERNION3_CONST | 0 | `value` (x,y,z,w) | value | – | – | 471,045 | 2,637 | – |
| 3 | LINEARKEY | 16 | f32 x,y,z; u32 frame | float | no | u32 @0xc | 309 | 0 | – |
| 4 | LINEARKEY_16 | 8 | u16 x,y,z,frame | bot + rng·(v−8)/65520 | yes | u16 @6 | 82,652 | 384 | 8..65528 |
| 5 | LINEARKEY_8 | 4 | u8 x,y,z,frame | bot + rng·(v−8)/240 | yes | u8 @3 | 161,526 | 1,201 | 8..248 |
| 6 | POLAR3KEY | 8 | u64: x s14 @42, y @28, z @14, w @0 | s14·4·2⁻¹⁴ (= s14/4096), normalise | no | u8 @7 | 26,512 | 12 | −4096..4096 |
| 7 | POLAR3KEY_32 | 4 | x @21, y @14, z @7, w @0, 7 bits each | bot + rng·(v−8)/112, normalise | yes | bits 28–31 | 415,407 | 1,174 | 8..120 |
| 11/12/13 | QAXIS_X/Y/Z_32 | 4 | axis value @0 (14 bits), w @14 (14 bits); the other two components = bottom | bot + rng·(v−8)/16368, normalise | yes | bits 28–31 | 98,405 / 41,032 / 61,336 | 3 / 20 / 2 | 8..16376 |
| 14 | QUATKEY_48 | 6 | d=u32@0, h=u16@4: x=d&0x7ff; y=((d>>5)&0x7c0)\|((d>>16)&0x3f); z=((d>>21)&0x7fe)\|(h&1); w=(h>>1)&0x7ff | bot + rng·(v−8)/2032, normalise | yes | h>>12 | 86,769 | 697 | 8..2040 |
| 15 | QUATKEY_40 | 5 | b0, d=u32@1: x=(b0<<1)\|(d&1); y=((d<<1)&0x1fc)\|((d>>8)&3); z=((d>>7)&0x1f8)\|((d>>16)&7); w=((d>>15)&0x1f0)\|((d>>24)&0xf) | bot + rng·(v−8)/496, normalise | yes | b4>>4 | 440,407 | 1,462 | 8..504 |
| 8 / 9 | VECTOR3 / QUATERNION4 | 12 / 16 | f32, one key per frame | float | no | 1 | 0 | 0 | – |
| 10, 16, 17 | POLAR3, HERMITE3, SMALLEST3 | 0 / – | – | – | – | – | 0 | 0 | – |

**What the stored ranges show:**
- Every quantised codec's stored values span exactly [8, 2ⁿ−8]. This confirms each bit position and the −8 bias on the client's data: a wrong shift would leave the window.
- The key frame counts add up to `frame_num − 1` in all 1,414,355 keyed tracks, and to nothing else.
- Range and bottom are present exactly for the types outside the load's mask 0x34f.

**Track header fields.** These are the IDA switch in `uModel::setupMotionParam` plus the measured data:
- **usage:**
  - 0: joint rotation;
  - 1: joint translation;
  - 2: scale (`setupParam` on work+64, sets attr 0x40);
  - 3 and 4: the model's root rotation and translation (joint 255);
  - 5 (VECTOR3_CONST, 6,702 tracks) falls to `default` and is ignored.
- **jnt_type:** written into the joint's type byte. The client has only 0, 23 and 24 (2,381,084 / 71,096 / 72,706 tracks).
- **jnt_no:** the MT joint number, as in the model's joint `no`.

**Prior art (leads, not facts):**
- PredatorCZ/RevilLib, `src/mtf_lmt/codecs.cpp` (https://github.com/PredatorCZ/RevilLib, the raw file fetched 2026-12-02). Its codec names map to ours:
  - `LinearRotationQuat4_14bit` (type 6: W@0, Z@14, Y@28, X@42, signed);
  - `BiLinearRotationQuat4_7bit` (type 7, same offsets as above);
  - `BiLinearRotationQuatXW/YW/ZW_14bit` (types 11–13);
  - `BiLinearRotationQuat4_11bit` and `_9bit` (types 14 and 15);
  - `BiLinearVector3_16bit` and `_8bit` (types 4 and 5);
  - `StepRotationQuat3`, `SingleVector3` and `LinearVector3` (types 2, 1, 3);
  - plus `SphericalRotation` and `HermiteVector3`, which DDON's files do not use.
- RevilLib's bit positions agree with the disassembly. The fetched file shows **no −8 bias**, and the measured value ranges show the game uses one. The rest of the file was not read.
- A general search found nothing more specific.

**Decoded motion:** np400000_co motion 0 is an idle: 86 frames, loops at 0, 35 tracks. Its codecs are POLAR3KEY_32, QAXIS_X_32, LINEARKEY_8, VECTOR3_CONST and QUATERNION3_CONST. Every track is listed in the transcript of `lmt.py` use; the decoder is `lmt.py`.

## 3. On the rig

**Build:** `motion_to_gltf.py <tinted.gltf> <np400000_co.lmt> 0,2,161,193 <out>` writes `motion/n0005_00_motion.gltf` and `n0005_00_motion_motion.bin`, with 4 named animations `np400000_co_000/002/161/193`. Buffer and image URIs are rewritten relative, so the parts folders are reused. Its output is `motion_to_gltf.out`.

**How rest, bind and track spaces agree:**
- MT's local matrices are translation only: the largest rotation or scale term off identity over the 132 body joints is 4.5e-7.
- The inverse bind matrices in the tinted file are already inv(joint world) of that rest.
- So a usage-0 track is the joint's local rotation as it is, and a usage-1 track replaces the local translation. Joint 0's translation is absolute: 110.57 against a rest of 111.
- glTF animation needs TRS, so each joint node's `matrix` becomes `translation`.
- Joints map by `extras.no`, the MT number. All skins share the body's joint nodes.

**Limb IK must be baked.** Limbs come as a chain: a root rotation (jnt_type 23 on the thighs 14/18, 24 on the upper arms 6/10), no track on the knees and elbows (15/19, 7/11), and the hands and feet (8/12, 16/20) carry a translation and a rotation that work as **model-space targets**. The script solves each chain with two-bone IK:
1. bend the middle joint about local +X (legs) or ±Y (arms);
2. swing the chain root to point at the target;
3. set the end's local rotation to inv(mid world) · target rotation.

At frame 0 every end reaches its target to 0.01 cm, for example foot 16 at (−10.75, 10.01, −6.85) against the target (−10.75, 10.01, −6.85). Root motion (joint 255, usage 4/3) is baked into joint 0 and the targets (`DDON_BAKE_ROOT=1`).

**Blender check:** `blender_motion.py` under `DDON_ENGINE=BLENDER_EEVEE`. The run logs are `blender_motion_{000,161,193}.out`. Blender lists all 4 actions, and the importer rescales the glTF times to its 24 fps scene.

**Contact sheets:** `contact-np400000_co_000.png`, `_161.png` and `_193.png`, 6 frames each, front row above the side row.

What is right:
- **Idle (000):** standing, arms down, small breathing and weight shifts. Both foot joints sit at z 10.01–10.02 in all 6 frames, which is the rest ankle height, so the soles are on the ground.
- **161 (a stepping gesture, 42 cm root travel):** natural poses. The feet lift by up to 7 cm during the step and return to z ≈ 10.4.
- **193 (stagger and collapse, 422 frames, 150 cm travel):** arm gestures, then lying on the ground.
- **No limb stretching:** the bones' length change against rest is under 0.1 cm on every joint except the helper nulls 150–154. Those move by up to 119 cm, but `helper_weights.py` finds **no vertex weighted to them**: they are attach points, such as the sheathed sword.

What is wrong or unproven:
- The lowest vertex sits at −1.0 cm in standing frames, probably the boot soles or the cape. In 161 it reaches −6.3 cm at frame 19 (a toe). In 193 the body lies about 15 cm through the ground. The likely causes are untracked toe joints (70/71) and the game's ground IK (rLegCtrl), which is not applied.
- The hinge axes and the swing are my choice. MT's own solve (`uModel::calcIk*`, stubs in the bundle) is not read, so the knee and elbow plane can differ from the game's.
- In side views the 108 cm-wide camera cuts off a character that travels: a framing problem only.
- 30 fps for MT motion frames is assumed, not verified.

## 4. The way back

- **Unchanged file:** the explorer keeps the motions after the table as bytes (MOD-BYTES-1), so the bytes come back. `verify` on `rom/npc/{npc_co_full, npc_co_lite, npc_co_fsm, npc_ex_mot, npc_common}`: rMotionList 3/3, 3/3, 3/3, 3/3 and 1/1 round-tripped, exit 0 (`verify_*.out`). The client docs record a derived save for 1,818 of 1,818 files.
- **Re-encoding:** `reencode.py` over Leo's 29 lists (`leo_lmt.txt`), output in `reencode_leo.out`. Encoding is round((v − bottom)/range · S) + 8 per stored component.
  - (a) From the decoded value before normalising, with the stored range and bottom: **100%** of keys in every codec. The bit layouts, bias and scales therefore invert exactly.
  - (b) From the normalised quaternion, which is what glTF gives back: POLAR3KEY_32 46.0%, QUATKEY_40 46.1%, QUATKEY_48 54.8%, QAXIS 37–70%, POLAR3KEY round(q·4096) 66.3%. Vectors stay 100%.
  - (c) With a fresh per-component min/max range: 13.5–66%. Capcom's range and bottom are not simply min/max: only 8,186 of 24,952 POLAR3KEY_32 components span [8, 120].
- **Rule for the encoder:**
  - Keep each track's raw keys and its EX record while its decoded samples are unchanged. Compare against the sidecar's samples, not the bytes.
  - Re-encode an edited track in its own codec, with range and bottom fitted to its new values, then normalise.
  - Split gaps longer than the frames field allows: 15 frames for 4-bit fields, 255 for u8.
  - Turn baked IK back into targets: the end's model-space position and rotation, and the chain root's rotation. Drop the middle joint.
  - Root motion goes back to joint 255.
  - Never rewrite a `D_MOTION`, `D_SEQUENCE` or `D_KEYFRAME` motion's shared data on its own.
  - Types 8 and 9 (lossless floats) are in `MotKeyFuncList` but in no file, so writing them is untested.

## 5. The cut (dependency order)

1. **MOTION-CODEC-1, decode and encode** (`ddon-schema`, a typed view over the kept bytes; the write path stays the bytes).
   - First step: port `lmt.py` with a case table per codec (stored values 8, top and mid; sign; each frame-field width).
   - Acceptance:
     - over all 1,818 files: 1,414,355 keyed tracks with frame sums equal to `frame_num − 1`, every stored value within [8, top];
     - encode (a) returns 100% of the raw keys;
     - `verify` stays 1,818 of 1,818.
2. **MOTION-POSE-1, the pose evaluator.**
   - Contents: local TRS per joint; root motion; IK for jnt_type 23/24, the only kinds in the client.
   - First step: read `uModel::updateMotionJointParamEx` and `calcIk*` in the ELF to fix the hinge and pole. Today they are a guess.
   - Acceptance: on np400000_co, every IK end reaches its target to 0.01 cm; length change under 0.1 cm on every weighted joint; standing motions keep the foot joints within 0.5 cm of rest height.
3. **MOTION-GLTF-1 (B46), `motion export` and `motion import`.**
   - `export <lmt> --model <gltf or mod>` writes named animations `<list>_<index>`, plus a sidecar with each track's codec, EX record and raw-key hash, and the IK chains.
   - `import` writes the `.lmt` back.
   - Acceptance:
     - export then import of every unchanged file is byte-identical (Leo's 29 first, then all 1,818);
     - one joint rotated by 10° decodes back within each codec's step;
     - the Blender headless run (`blender_motion.py`) lists N actions and passes the 6-frame contact-sheet check for limb length and feet.
4. **NPC-EXPORT motions (B62).** `npc export` adds the tree above:
   - all motions as named actions, with a duplicate-motion (`D_MOTION`) dedup;
   - `--events` for the 16 `npc0005_000` lists;
   - the tree's nodes in the dependency report.
   - Acceptance: Leo's export holds 496 full-set actions (+267 with `--events`), and Blender lists them all.

**What the enemy export (B67) shares:** packages 1 to 3 whole: the codecs, the evaluator (the same two IK kinds exist across the whole client) and the motion export and import. It differs only in the list discovery (1,102 `.lmt` files under `EM/`) and the enemy's rig.

## What I am least sure of

1. The IK solve's hinge and pole, and whether MT also applies foot and ground correction here (rLegCtrl, rIKCtrl). The poses look right, but this is not the game's code.
2. Whether the hand and foot targets are model space in every motion. It holds in 4 of 4 checked motions: the IK reaches each target exactly and the idle feet sit at the rest ankle height.
3. The frame rate (30 fps assumed).
4. The motion-list slot numbers and the fw/ff choice: an IDA decompile with reused variables.
5. Which motion indices are idle or walk: picked by loop frame and root travel, since names are not in the file. I found no looping walk with root travel in np400000_co; walks may live in the stage list (slot 10).
6. Capcom's rule for choosing range and bottom: not min/max, and not found.

Files:
- Scripts: `lmt.py`, `tree.py`, `stats_all.py`, `elf_tables.py`, `elf_motion_paths.sh`, `motion_to_gltf.py`, `blender_motion.py`, `find_moving.py`, `helper_weights.py`, `reencode.py`, with their `.out`/`.txt` outputs and the `disasm_*.txt` files, in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/motion-codec-research-1/`.
- Outputs: `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0005/motion/n0005_00_motion.gltf`, `n0005_00_motion_motion.bin`, `contact-np400000_co_000.png`, `contact-np400000_co_161.png`, `contact-np400000_co_193.png`.
