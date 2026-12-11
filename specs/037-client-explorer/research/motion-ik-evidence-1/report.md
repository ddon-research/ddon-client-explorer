
Summary:
1. The game's limb IK (`uModel::calcIk`, 0xf3f330–0xf41303) is the research's solve. The hinge is `up × normalize(mid.mOffset)`, with `up` = (0,0,1) for type 23 and (0,0,−1) for type 24. On Leo's rest pose that gives legs +X and arms ±Y, exactly the research's choice. The chain end's translation and rotation are model-space targets.
2. A port of the decoded solve, run on Leo's motions 0, 2, 161 and 193, reaches every target exactly. That is the sign check. It differs from the research's solve by at most 0.0007 cm at the knee or elbow and 0.0022° in the root rotation. Two things differ in general: how the root is aimed (an explicit frame, not a shortest-arc swing) and the chain rule (joint numbers N, N+1, N+2).
3. Root motion (joint 255: usage 3 → `mQuatParam`, usage 4 → `mTransParam`) moves the model's `mPos`/`mQuat` by per-frame deltas. The IK's `nullmat` is built from those, so the research's bake (`root_t + root_r·x`) is right for the default seed.
4. Key interpolation is linear for translations and nlerp for quaternions. One motion frame lasts 1/30 s: `sDDOMain` sets `sMain::mFps` = 30.0, and frames advance by `mSpeed × mDeltaTime`. The research's 30 fps holds.
5. Ground correction: for NPCs the built-in IK's `adjustFoot` hook and waist adjust do nothing. `cpLegCtrl` (rLegCtrl) does run for NPCs, but it needs stage collision raycasts and changes nothing on a flat floor that matches the motion's ground. It cannot explain a body lying 15 cm through the ground in motion 193.

# MOTION-IK-EVIDENCE-1: the ELF's two-bone IK and motion application (037 B78)

## 0. Setup and identity
- **IDA:** a private copy, made by `bash tools/ida/private_copy.sh motion_ik_ev1` (the input SHA-256 was checked against AGENTS.md's ELF). It is `C:/ddon-dwarf-reconstructor-rust/target/ida/motion_ik_ev1/DDOORBIS.elf.i64`, instance `5c43b2771d47`. `idc.get_idb_path()` confirms that path: metapc, 64-bit, image base 0x0. Nothing was renamed, retyped, commented or patched. I never called save; the worker saves the copy when it exits.
- **Decompiles and scripts** are in `specs/037-client-explorer/research/scripts/motion-ik-evidence-1/`: one `.c` per function, plus `compare_ik.py`/`.out`, `chain_children.py`/`.out` and `joint_extras.py`/`.out`.
- **Bundle:** `output_2026-12-01_024_merge900`. The bodies of `calcIk`, `calcBuiltInIK`, `updateMotionNullParam` and `uModel::adjustFoot` are stubs, so the rules below come from the ELF code. The bundle does contribute the DWARF local names of `calcIk` (uModel.cpp:1266–1294): `pjnt1/2/3`, `dist`, `len0`, `len1`, `over`, `roty`, `rotx`, `iX/iY/iZ`, `up`, `vecx`, `vecz`, `wmat_dir`, `wmat0/1/2`, `rx`, `ry`, `wpos1`, `wpos3`.
- **Proven bodies used:** `uModel::updateLocalMatrix` (0xf47850, "Proven from the ELF") and `cpComponent::cpComponent` (0x46b520: `mActive = true`, proven).
- **Data inputs:**
  - `D:/DDON_02030004/nativePC/rom/npc/npc_co_full/obj/np/np400000/motion/np400000_co/np400000_co.lmt`
  - `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0005/n0005_00_combined_game_tinted.gltf`

MT's maths uses row vectors: world = local · parent, and a quaternion's matrix is the transpose of the column form. In this report, "q_a ⊗ q_b" is the Hamilton product as in the research script's `qmul`.

## 1. `updateMotionJointParamEx` and the `calcIk*` family

**Where the IK runs (the call path).**
1. `uModel::move` → `moveMotion` → `updateMotionParam` (0xf4b8d0). That calls `updateMotionNullParam`, then `updateMotionJointParamEx` when `mMotionCalcFlag & 0x82004140`. `setupMotionParam` sets bit 0x02000000 whenever a joint's type byte is non-zero.
2. `updateMotionJointParamEx` (0xf50a50–0xf51ace) writes each joint's tracks into `Joint.mQuat/mTrans/mScale`. Without a track, `mTrans` gets the rest `mOffset`.
   - It sets `mCalcBuiltInIKReq = 1` (0xf51120) when `(Joint+0xA0 word) & 0xFF0000`, that is when `Joint.mType != 0`. It clears it at the start (0xf50bf8).
   - Types 23 and 24 are not in its special mask `0xFF00000678060` and are not 20, so both the root's rotation track and the end's translation/rotation tracks are stored as they are.
3. `uModel::updateLocalMatrix` (0xf47850, proven) calls `uCoord::updateLocalMatrix` (0xf47859), then `calcBuiltInIK` when that flag is set (0xf4786a), then `interpolateMotion`.
4. `calcBuiltInIK` (0xf2f1b0–0xf2f908) builds `nullmat = this->mLmat` with `m[3].y -= mWaistAdjust`. It walks the joints and switches on `Joint.mType`: cases 0x17–0x1C and 0x23–0x28 call `uModel::calcIk(nullmat, Joint.mNo, type)` (call at 0xf2f359), and 0x1D–0x22 call `calcIk2` (0xf2f36d).
5. `uCoord::updateLocalMatrix` (0xe80f20) is the rotation of `mQuat` with the translation `mPos`, without scale. So `nullmat` is the model transform.

**`calcIk`: the chain.** `pjnt1 = mJoint[mJointTable[N]]`, `pjnt2 = mJoint[mJointTable[N+1]]` and `pjnt3 = mJoint[mJointTable[N+2]]`. The chain is joint numbers N, N+1, N+2, not a child walk.
- On Leo, a first-child walk fails: knee 15's children are [70, 16] and elbow 7's are [56, 8] (`chain_children.out`).
- The research script found the end through "the child with a usage-1 track", which happens to give the same N+2.

**`calcIk`: the hinge axis and the bend plane** (0xf3f80f–0xf3f8f0 and the decompile).
- `up` is read from three float tables indexed by type−23 for the types in mask 0x3F03F (23–28 and 35–40):
  - x at 0x1C1C590, y at 0x1C1C540, z at 0x1C1C4F0 (`lea rsi/rcx/rax` at 0xf3f849/0xf3f83e/0xf3f833);
  - type 23 → (0,0,1), type 24 → (0,0,−1);
  - for reference: 25 → (0,1,0), 26 → (0,−1,0), 27 → (1,0,0), 28 → (−1,0,0).
- `d = normalize(pjnt2.mOffset)` (the threshold 1.1920929e−7 is at 0x1F5E374).
- The rest frame in the root's local space has rows `iX = up × d`, `iY = −d`, `iZ = d × iX`. Its inverse is `wmat_inv` (`MtMatrix::inverse`, 0xf3f997).
- The hinge is `h = up × d`, in the root's local space. Leo's rest offsets give h = (1,0,0) on both legs, (0,1,0) on arm 6 and (0,−1,0) on arm 10 (`compare_ik.out` field `hinge_local`).
- The bend plane is set by the animated root rotation.
  - `w` is h carried by the root's animated world rotation (root `mQuat` × parent chain × nullmat).
  - `D = wpos1 − wpos3`, from the target to the root.
  - The target frame is `Y' = D/|D|`, `Z' = norm(w × D)`, `X' = norm(D × (w × D))`. So X' is w projected perpendicular to D. These are `vecx`/`vecz`/`wmat_dir`.
- The root position `wpos1` is the parent's world matrix applied to `pjnt1.mOffset`, the rest offset. The root's own translation track is not used.
- The bone lengths are `len0 = |pjnt2.mOffset|` and `len1 = |pjnt3.mOffset|`.

**Order of swing and bend** (0xf3ffea and 0xf3ffff `acosf`, 0xf4003c, 0xf40048, 0xf40050).
- When `len0 + len1 > dist`:
  - `roty = acos(clamp((len0² − len1² + dist²)/(2·dist·len0)))` is the angle at the root;
  - the bend is `acos(clamp((len0² + len1² − dist²)/(2·len0·len1)))`;
  - the half-angles are `roty·(−0.5)` (constant −0.5 at 0x1F5E380) and `(π − bend)·0.5` (π at 0x1F5E37C, 0.5 at 0x1F5E384);
  - the quaternions come from `_FSin` at 0xf402fe/0xf4031a and 0xf40455/0xf40471.
- Otherwise `over = 1` and both angles are 0, so the chain is straight.
- Both rotations turn about X'. Write `M` for the rotation that takes (h, −d, iZ) onto (X', Y', Z').
  - Root world rotation: `W0 = rot(X', −roty) · M`.
  - Mid world rotation: `W1 = rot(X', −roty) · rot(X', π − bend) · M`.
  - Mid position: `wpos1 + W0 · pjnt2.mOffset`.
- The locals are written back with `MtQuaternion::setRotationMatrix`:
  - root: W0 · inverse(parent), at 0xf40dd7;
  - mid: W1 · inverse(W0), at 0xf41063. That is a pure rotation about the local h by π − bend, with translation `mOffset`;
  - end: Wend · inverse(W1), at 0xf4129a.
- So the bend and the aim are not "bend, then shortest-arc swing". The root is aimed along the root-to-target line, keeping its animated hinge direction projected; then it is rotated by −roty and the mid bent by π − bend, both about that hinge.

**The end's rotation.**
- `pjnt3.mWmat` gets `R(pjnt3.mQuat) · nullmat` as rotation and `pjnt3.mTrans · nullmat` as position (decompile lines 555–645).
- So the end's track rotation is the end's world rotation in model space, and its local is `inv(W1) · that`.
- When `over` is set, the end is moved to `mid + W1·pjnt3.mOffset`, keeping its rotation. There is no stretch.

**Are the targets model space? Yes.** Both the target and the parent chain are multiplied by `nullmat`. Since the transform is rigid, solving in model space is equivalent (`compare_ik.py` does that).

**The `adjustFoot` hook.**
- `calcIk` calls `vtable+0x150`, slot 42 `adjustFoot(pjnt3, wpos1)` (0xf3fcd3), for every chain, arms included.
- `uNpc`'s vtable slot points to `uModel::adjustFoot` (0xf435a0).
- That function returns at once unless `mFootAdjust` is set (`cmp` at 0xf435c9). `uModel::uModel` sets it to 1 (0xf29607), but `uDDOModel::uDDOModel` sets it to 0 (0x8d5fb4), and `uDDOActorModel` sets it to 0 too (0x8cfa73).
- No other code store to offset 0x1F3D exists in CODE. The only other reference is `uModel::createProperty` (0xf2bebd).
- So for NPCs (uNpc : uHuman : uCharacter : uDDOModel) the hook is off.

**Measured.** `python -X utf8 -I compare_ik.py <tinted.gltf> <np400000_co.lmt> 0,2,161,193` gives `compare_ik.out`: 4 motions, 4 chains each, 755 frames per chain, 3020 chain-frames in all.

| Measure | Result |
|---|---|
| Game solve, end-to-target error | 0.0 everywhere (the decoded signs are right) |
| Research solve, end-to-target error | 0.0 |
| Knee/elbow position difference, max | 0.0007 cm (161, arm 10; 193, arm 6) |
| Root world rotation difference, max | 0.0022° (193, arm 6) |
| Mid local rotation difference | 0.0° |
| Unreachable frames | 3 (motion 2, arm 10) |

**Verdicts on the research's choices:**
- Hinge legs +X, arms ±Y chosen by the sign of the rest x: holds for Leo, as the special case of `up × d`.
- Bend the mid by π − inner about the local hinge: holds.
- Swing the root to the target by shortest arc: numerically equal on these motions (≤0.0022°), but not the game's rule. The game uses an explicit frame: hinge = the animated hinge projected perpendicular to the root-to-target line.
- End local = inv(mid world) · target rotation: holds.
- Targets in model space: holds.
- Chain found by child walk: wrong in general; use numbers N, N+1, N+2.
- Root position from its translation track: wrong; the game uses `mOffset`.
- Out of reach: the research clamps to l1 + l2 − 1e−4, a difference of about 0.2°; the game goes straight with the end at the chain tip.

## 2. Root motion (joint 255, usage 3 and 4)
- **Usage mapping:** `setupMotionParam` (decompile lines 269–276) sends usage 3 to `Motion.mQuatParam` and usage 4 to `Motion.mTransParam`.
- **Per frame:** `updateMotionNullParam` (0xf4f170–0xf50a4e) samples `N` (rotation) and `T` (translation) at `mNowFrame`. With motion attr bit 0x8100 (mirror) it negates T.x, N.y and N.z.
- **Default path (motion attr & 0x2020 == 0):**
  - `Δq = P⁻¹ ⊗ N` and `δ = R(Q ⊗ P⁻¹)·(T − Tprev)`, where P and Tprev are the previous null values and Q is the model's `mQuat`;
  - δ is taken into model axes, scaled by `mScale ⊙ mNullTransScale` (0xf5080d–0xf50835), and rotated back;
  - then `mPos += δ` (0xf5087d–0xf5088c) and `mQuat = Q ⊗ Δq`, normalised;
  - the previous values are then replaced (decompile lines 1150–1153).
- **Absolute modes:** attr 0x2000/0x20 sets `mPos` from the summed T directly (×scale with 0x2000), and attr 0x80 sets `mQuat = Δ` directly.
- **Closed form:** `pos_n = pos_s + R(Q_s ⊗ P_seed⁻¹)·(T_n − T_seed)` and `quat_n = Q_s ⊗ P_seed⁻¹ ⊗ N_n`.
- **The seed** (`setupMotionParam` lines 611–675):
  - attr 2, or the `setupMotion` reset: zero translation, identity rotation;
  - attr 0x10000: the value at `mStartFrame`;
  - attr 0x400: the value at frame − speed·dt.
- **How it reaches the IK:** `mLmat` is built from `mPos`/`mQuat`, and `nullmat = mLmat`. Joint 0 and the IK targets therefore ride on the moved model. The research's bake `lt[0] = root_t + root_r·lt[0]`, `target = root_t + root_r·target` is this closed form with a zero/identity seed and the model at the origin.

## 3. Interpolation and frame rate
- **`nMotion::calcMotionKey`** (0x1157520–0x11576bf) walks the keys to `cur_frame` and passes `t = (cur_frame − key_start)/key_frames` to the codec's `getParam`. The table is at 0x247B470, records of {paramSize, getFrame, getParam}.
- **Quaternion codecs:** `fromQuat48` (0x11586e0) and `fromQuat64` (0x1157e70) decode two keys and compute `normalize((1−t)·q0 ± t·q1)`, with the sign taken from dot ≥ 0. That is nlerp, not slerp. `fromLinear*` are linear.
- **The sampled frame:** `updateMotionParam` takes `mNowFrame = max(0, min(mFrame, mFrameMax))` and `mNextFrame = max(0, min(mFrame + mSpeed·mDeltaTime, mFrameMax))`. A motion attr bit floors it (`_mm_round_ss(...,1)`).
- **The advance:** `updateFrame` (0xf4b9f0, at 0xf4bf82) adds `mDeltaTime · Motion.mSpeed`, where `Motion::Motion` sets `mSpeed = 1.0`. It loops back by `mFrameMax − mLoopFrame` and carries `mBaseTrans`/`mBaseQuat`.
- **The time unit:**
  - `cUnit::mDeltaTime = sMain::mDeltaTime × MoveLine::mDeltaTime` (`sUnit::move`, 0x12ab382 → 0x12ab3cb; the line default is 1.0);
  - `sMain::mDeltaTime` is elapsed time × `mFps` (`sMain::move`, 0x1248487; `nFsm::getDeltaSec = mDeltaTime / mFps`);
  - `sMain::sMain` sets `mFps = 60.0` (0x124666d), then `sDDOMain::sDDOMain` writes `0x4270000041F00000` (0x85f35b/0x85f365): `mFps = 30.0` and 60.0 in the next field (likely `mMaxFps`).
- **Verdict:** one motion frame is 1/30 s at speed 1. The research's 30 fps holds.

## 4. Ground and foot correction for an NPC
- **Built-in IK:** the `adjustFoot` hook is off (§1). The waist adjust is 0:
  - `uModel::uModel` zeroes `mWaistOffset` and `mWaistAdjustFactor` with one qword store (0xf295da), and `mWaistAdjust` (0xf295e5);
  - no other code store to them exists;
  - so `calcBuiltInIK` computes `easeIn(·)·0 − 0 = 0` (0xf2f23f) and `nullmat = mLmat`.
- **cpLegCtrl (rLegCtrl) does run for NPCs:**
  - `uNpc::createComponent` (0xca78a0) calls `uHuman::createComponent` (0xc6e4b0), which creates a `cpLegCtrl` and a `cpIKCtrl` in both its branches, light NPC or not;
  - `uHuman::initLegCtrl` loads "Human" `RES_ID_HUMAN_LEG_CTRL`;
  - `cpComponent::cpComponent` sets `mActive = true` (proven);
  - `uHuman::updateMatrix` (0xc6d6b6) calls `cpLegCtrl::updateLegCtrl` (0x194c00) unless `mObjStatus & 0x20`.
- **What updateLegCtrl requires and does:**
  - It needs `mpIKCtrl`, the resource, `mActive` (or `mDiff < 0`), a camera-distance quality other than LOW (`calcLegIkQuality`) and a visible model.
  - For each foot (and the arms by `mLegType`), `cpLegCtrl::adjustFoot` raycasts the stage collision (`sCollisionExt::findIntersectionEx`) and turns `cpIKCtrl`'s `cIKHandle` effectors on.
  - It lowers the waist through a `uCnsLegCtrl` on joint 0: `mOffset.y = mDiff`, clamped to the resource's `mDiffMin`/`mDiffMax` × scale.y, at `mDiffSpeed` per delta.
  - It pitches the feet to the ground (`adjustPitchLight`).
- **rIKCtrl's handles** are switched off each frame in `uHuman::updateMatrix` (5× `setIKActive(false)`). Only `cpLegCtrl::updateLegCtrl`, `uHuman::updateArmIK`, `uCnsShakeCtrl::move` and `uHuman::setupIKEffectorSimple` turn them on.
- **Verdict for the explorer:** the ground correction depends on the level's collision geometry. On a flat floor matching the motion's ground it changes nothing, so a preview can skip it. It works on feet and hands, so it cannot explain a body lying 15 cm through the ground in motion 193.

## 5. The corrected solve, as a spec for the Rust evaluator (B78)

**Per frame, for the model:**
1. Sample every track at `frame` (0-based, fractional). Translations are linear between keys; quaternions are nlerp with the shorter-arc sign, then normalised. `frame = time_s × 30 × speed`.
2. **Joint locals:** a rotation track gives the rotation, otherwise identity. A translation track gives the translation, otherwise `mOffset`. Scale is 1 unless tracked.
3. **Model placement (root motion):** `pos = pos0 + R(q0 ⊗ Nseed⁻¹)·((T(f) − Tseed) ⊙ scale)` and `quat = q0 ⊗ Nseed⁻¹ ⊗ N(f)`.
   - T is usage 4 and N usage 3 on joint 255.
   - The seed is zero/identity by default; a viewer starting at frame 0 uses (0, identity).
   - Mirrored motions negate T.x, N.y and N.z.
4. **For each joint J in index order with `type ∈ {23, 24}`** (25–28 and 35–40 use the same code with the axes in §1), with N = J's number:
   - Root = N, mid = N+1, end = N+2, by joint number.
   - `up` = (0,0,1) for 23, (0,0,−1) for 24. `d = normalize(mid.offset)`, `h = up × d`, `zB = d × h`.
   - `P` = world of N's parent, from the animated locals, times the model placement.
   - `p0 = P·root.offset` (the rest offset, not the track).
   - `w = (P.rot ⊗ root.animated_rot)·h`.
   - Target `T = model·end.translation_track`. `D = p0 − T`, `dist = |D|`, `l1 = |mid.offset|`, `l2 = |end.offset|`.
   - `Y' = D/dist`, `Z' = norm(w × D)`, `X' = norm(D × (w × D))`. `M` = the rotation taking (norm(h), −d, norm(zB)) to (X', Y', Z'), exact when h is unit.
   - If `l1 + l2 > dist`: `A = acos(clamp((l1² − l2² + dist²)/(2·dist·l1)))`, `B = acos(clamp((l1² + l2² − dist²)/(2·l1·l2)))`. Otherwise A = 0, B = π.
   - Root world rotation `W0 = rot(X', −A) ⊗ M`. Mid world rotation `W1 = rot(X', −A) ⊗ rot(X', π − B) ⊗ M`. Mid position `p0 + W0·mid.offset`.
   - End world rotation = `model.rot ⊗ end.rotation_track`. End position = T, or `mid + W1·end.offset` when out of reach.
   - New locals: root `P.rot⁻¹ ⊗ W0` (translation `root.offset`), mid `W0⁻¹ ⊗ W1` (translation `mid.offset`), end `W1⁻¹ ⊗ end world rotation`, translation from W1.
5. **No ground pass** for a flat preview. A stage viewer would need §4's cpLegCtrl with collision.

`compare_ik.py` holds a working reference of step 4 in column-form Python (`game_solve`).

## 6. Unproven or not verified
- **Whether these NPC motions set the root-motion seed or absolute-mode attrs** (2, 0x400, 0x10000, 0x20, 0x80, 0x2000). The attr comes from `setMotionEx`'s caller, which I did not trace.
- **`calcIk2`** (types 29–34) and the `calcIkFoot*`/`calcIkHand*` families (types 3–22 and 41–51) were not read. Leo's np400000_co motions use only 23 and 24 (the research's `ik_chains`).
- **A_INVERSE_ROTATE** (Joint attr bit 3). `calcBuiltInIK` replaces such a joint's local with `nlerp(q, parent_local⁻¹ ⊗ q, mRotInverseWeight = 1)` (0xf29618 sets the weight to 1.0). It only runs when the IK request is set.
  - rModel's `JOINT_INFO` has no attr byte; byte 3 is `reserved`.
  - `Joint::setAttr` is only referenced from `createProperty`, and an `or [..+0A0h], imm&8` scan found nothing.
  - So which joints have it, if any, is unknown. The glTF extras do not carry it (`joint_extras.out`).
- **Properties set from data.** `mFootAdjust`, `mWaistAdjustFactor` and `mFps` could in principle be set through the `MtProperty` paths (createProperty). Only code stores were scanned.
- **Why the research's shortest-arc swing matches the game to ≤0.0022°.** My unchecked explanation: the root tracks already carry the solved aim. A motion whose root track is far from the solved aim would show the difference.
- **Whether the arm IK** (`uHuman::updateArmIK`) runs for NPCs in idle lists.
- **The root translation track** on the thigh and shoulder roots. The game ignores it (`mOffset`). I did not check whether Leo's motions have one.
- **Cost of the Glob tool:** it listed the Season-2 glTF set from `target/`. It found `n0005_00_combined_game_tinted.gltf`, which the research report names without a path, so I assumed it is the same file.

## Files
- `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/motion-ik-evidence-1/`:
  - `compare_ik.py`, `compare_ik.out`
  - `chain_children.py`, `chain_children.out`
  - `joint_extras.py`, `joint_extras.out`
  - the decompiles: `calcIk.c`, `calcBuiltInIK.c`, `updateMotionJointParamEx.c`, `updateMotionNullParam.c`, `setupMotionParam.c`, `setupMotion.c`, `updateFrame.c`, `updateMotionParam.c`, `calcMotionKey.c`, `getParam_type14.c`, `getParam_type6.c`, the `cpLegCtrl_*.c` files, `uHuman_createComponent.c`, `uHuman_updateMatrix.c` and others.
- IDA copy: `C:/ddon-dwarf-reconstructor-rust/target/ida/motion_ik_ev1/DDOORBIS.elf.i64`.
