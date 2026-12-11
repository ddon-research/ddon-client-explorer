Slots: none.

# Brief: plan-MOTION-POSE-1: the pose evaluator: local TRS per joint, root motion and the client's two-bone IK (037 B78)

Role: implementer, plan-MOTION-POSE-1. Backlog B78 (037). Time box: 3 hours. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none. The evidence step is done: MOTION-IK-EVIDENCE-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/motion-ik-evidence-1/report.md` §1–§5) read `uModel::calcIk` (0xf3f330–0xf41303), `calcBuiltInIK`, `updateMotionJointParamEx`, `updateMotionNullParam` and `calcMotionKey` in the ELF, and MOTION-ATTR-EVIDENCE-1 (`research/motion-attr-evidence-1/report.md` §1, "Rule for the Rust evaluator") corrected the root-motion seed. `research/scripts/motion-ik-evidence-1/compare_ik.py` (`game_solve`) is the working reference in Python, for reading only.

Usage: the user, 2026-12-02 (B46): animations and poses cycled in the export. A glTF animation needs every joint's local TRS per frame; the client's arms and legs are not stored as rotations but solved by IK each frame, so the export bakes the solve. The enemy export (B75) uses the same evaluator: the client's tracks hold only joint types 0, 23 and 24 (2,381,084 / 71,096 / 72,706 tracks; measured: `research/scripts/motion-codec-research-1/stats_all.out`).

## Where you work

The motion lane's worktree, by reuse: `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c motion-pose-1 main` (explorer main 4b2c5c0: MOTION-CODEC-1, MODEL-EFFECT-PATH-1, MATERIAL-STATES-1 and MATERIAL-TRANSLATE-1 merged; the worktree's current branch `motion-codec-1` is merged, and `texture-import-1` stays as it is). `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/model-vertex-1` (warm). Scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/motion-pose-1/`. Never push; never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never `cd` into the main checkout's other worktrees.

The explorer's `AGENTS.md` is binding (the domain on bytes and values, no file; layouts and rules cite their function: `uModel::calcIk`, `uModel::updateMotionNullParam`; comments as the code is now; tests in `tests/`, rstest tables; no Python; no `unwrap`). Gate: `cargo xtask check`, then conformance (release, `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`).

**Maths from a crate:** `glam` (MIT OR Apache-2.0; `Vec3`, `Quat`, `Mat4`, f32) in the workspace's `[workspace.dependencies]` and `crates/ddon-client/Cargo.toml`, named with its version and licence in the commit. MT uses row vectors (world = local · parent) and a quaternion's matrix is the transpose of the column form; glam is column form (world = parent · local). Convert once at the boundary, write the rules below in glam's form, and cite the MT function beside each.

## What exists

- MOTION-CODEC-1: `Motions::motion(i)`, `Motion::tracks()`, `Track { kind, usage, jnt_type, jnt_no, … }`, `Track::sample(frame)` (lerp, nlerp with the shorter arc).
- `ddon_client::model::Joint` (`crates/ddon-client/src/model/records.rs`): `no` (the MT joint number), `parent` (an index into the joints, ≥ their count for a root), `offset` ([f32; 3], `mOffset`), `local` (the rest matrix). The rest locals are translation only (largest rotation or scale term off identity 4.5e-7 over 132 joints; measured: MOTION-CODEC-RESEARCH-1 §3).

## The rules (quoted from MOTION-IK-EVIDENCE-1 §5, with MOTION-ATTR-EVIDENCE-1's correction)

1. **Sample** every track at `frame` (0-based, fractional): translations linear, quaternions nlerp with the shorter-arc sign, then normalised. `frame = seconds × 30 × speed` (`sDDOMain` sets `sMain::mFps` = 30.0 at 0x85f35b).
2. **Joint locals** (`updateMotionJointParamEx` 0xf50a50): a usage-0 track gives the rotation, else identity; a usage-1 track gives the translation, else `offset`; usage 2 the scale, else 1. A track's joint is found by `jnt_no` = `Joint::no` (`mJointTable[no]`).
3. **Placement (root motion,** joint 255: usage 4 = T, usage 3 = N; `updateMotionNullParam` 0xf4f170). The mode is the player's, not the motion's (`cHumanActSetNpcMotion::init` passes attr `9 · mTransOff`): an option `RootMode`:
   - `InPlace` (attr bit 1): the model keeps `pos0`/`q0`; only joints and IK move.
   - `Travel` (attr 0, the default): `pos = pos0 + R(q0 ⊗ N(s)⁻¹)·((T(f) − T(s)) ⊙ scale)`, `quat = q0 ⊗ N(s)⁻¹ ⊗ N(f)`, with `s` the start frame (0 for a viewer). The seed is the start frame's value, not zero (MOTION-ATTR-EVIDENCE-1 §1 corrects the IK report).
   - `Mirror` (attr 0x8100): negate T.x, N.y and N.z. A two-variant enum, off by default.
   - From the `.lmt` itself only: no loop when `loop_frame < 0` (attr 4).
4. **IK** (`uModel::calcIk`, called from `calcBuiltInIK` for types 0x17–0x1C and 0x23–0x28). For each joint J in index order whose track `jnt_type` is 23 or 24, with N = J's number:
   - chain = joint **numbers** N, N+1, N+2 (root, mid, end), not a child walk (Leo's knee 15 has children [70, 16]: `chain_children.out`);
   - `up` = (0,0,1) for 23, (0,0,−1) for 24 (the tables at 0x1C1C590/0x1C1C540/0x1C1C4F0 indexed by type − 23; 25 → (0,1,0), 26 → (0,−1,0), 27 → (1,0,0), 28 → (−1,0,0));
   - `d = normalize(mid.offset)`, `h = up × d`, `zB = d × h`;
   - `P` = the world of N's parent from the animated locals, times the placement; `p0 = P · root.offset` (the root's translation track is ignored);
   - `w = (P.rot ⊗ root.animated_rot) · h`; target `T = placement · end.translation_track`; `D = p0 − T`, `dist = |D|`, `l1 = |mid.offset|`, `l2 = |end.offset|`;
   - `Y' = D / dist`, `Z' = norm(w × D)`, `X' = norm(D × (w × D))`; `M` = the rotation taking (norm(h), −d, norm(zB)) to (X', Y', Z');
   - if `l1 + l2 > dist`: `A = acos(clamp((l1² − l2² + dist²) / (2·dist·l1)))`, `B = acos(clamp((l1² + l2² − dist²) / (2·l1·l2)))`; otherwise A = 0, B = π (straight, no clamp to reach);
   - root world rotation `W0 = rot(X', −A) ⊗ M`; mid world rotation `W1 = rot(X', −A) ⊗ rot(X', π − B) ⊗ M`; mid position `p0 + W0 · mid.offset`;
   - end world rotation = `placement.rot ⊗ end.rotation_track` (a model-space rotation); end position = T, or `mid + W1 · end.offset` when out of reach;
   - new locals: root `P.rot⁻¹ ⊗ W0` (translation `root.offset`), mid `W0⁻¹ ⊗ W1` (translation `mid.offset`), end `W1⁻¹ ⊗ end world rotation`.
5. **No ground pass**: `uModel::adjustFoot` is off for every `uDDOModel` (`mFootAdjust` = 0 at 0x8d5fb4) and the waist adjust is 0; `cpLegCtrl` needs the stage's collision (MOTION-IK-EVIDENCE-1 §4).
6. **Other joint types**: 25–28 take the same code with their `up`; 35–40 share the code but their `up` values are not read; 29–34 (`calcIk2`) and 3–22, 41–51 (`calcIkFoot*`, `calcIkHand*`) are not read. No client track has them (only 0, 23, 24), so a track with any of them is refused by name (`UnsupportedJointType(n)`), never solved by a guess.

## Do

1. **Measure first** (a conformance print): `Human/obj/pl/pl000000/model/pl000000_00.mod`'s joints (count, and whether numbers 6–8, 10–12, 14–16, 18–20 exist), and the rest heights of joints 16 and 20 (10.0 cm; measured: MOTION-ATTR-EVIDENCE-1, "Rule for the Rust evaluator"). The research played the motions on a hand-merged glTF of Leo's parts (`n0005_00_combined_game_tinted.gltf`, 132 body joints); if the body `.mod`'s joints differ, name the difference and use the body `.mod`.
2. **The evaluator** in a new `crates/ddon-client/src/pose.rs` with `pose/{root,ik}.rs`: `Skeleton::new(&[Joint]) -> Result<Skeleton, Error>` (refuses a duplicate joint number or a parent cycle by name); `evaluate(&Skeleton, &Motion, frame: f32, &PoseOptions) -> Result<Pose, Error>`; `PoseOptions { root: RootMode, start_frame: f32, mirror: Mirror }`; `Pose { locals: Vec<Trs>, worlds: Vec<Mat4>, placement: Trs, unmatched: Vec<u8>, chains: Vec<Chain { root_no, joint_type, reached: Reach }> }` where `Reach` is `Reached` or `OutOfReach`. Ordered `Vec`s by joint index.
3. **Conformance** (a new `crates/ddon-cli/tests/conformance/pose.rs` and its `families!` line; the skeleton from the body `.mod`, the motions from `npc/npc_co_full/obj/np/np400000/motion/np400000_co/np400000_co.lmt`): over every motion and every integer frame of np400000_co: each IK end's distance to its target, the unreachable chain-frames, each joint's segment length against rest, and joints 16 and 20's heights on motions 0 and 2. For the weighted-joint set, export the body with `ddon_cli::run(["model", "export", …])` into a temp dir and read `JOINTS_0`/`WEIGHTS_0` with the `gltf` crate (joints 150–154 carry no weight: MOTION-CODEC-RESEARCH-1 §3).
4. **Reference rows** (gap G1 of PREP5-ENEMY-MOTION): pin the rows of `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/ik-rows-1/game_solve_rows.json` (IK-ROWS-1, B117, done: 48 rows, each self-contained with `inputs` and `outputs`; format in `research/ik-rows-1/report.md` "Format"; copy the file into the explorer's test data). No row covers the out-of-reach branch: motion 2 chain 10 has 3 unreachable frames, so add one as your own row. Pin its rows (per motion 0, 2, 161, 193, per chain, frames first, middle, last: the mid position and the root's world rotation) as an rstest table in the conformance test. Until then, say so in the handoff and keep step 3's invariants as the acceptance.
5. **Tests** (`crates/ddon-client/tests/pose.rs`, synthetic skeletons and motions through MOTION-CODEC-1's test builder): rstest rows: a chain bent, at full reach and out of reach (straight, end at the chain tip); type 23 and 24 (the hinge sign); a chain whose N+1 is not N's first child; a root translation track (ignored); a joint with no translation track (takes `offset`); `InPlace` against `Travel` with a start frame other than 0; `Mirror`; a joint type 29 (refused by name); a track for a joint number the skeleton lacks (skipped and listed in `Pose::unmatched`: what `uModel::setupMotionParam` does with an absent `mJointTable` entry is not read, so the evaluator reports it and never guesses).

## Files

New `crates/ddon-client/src/pose.rs` and `crates/ddon-client/src/pose/{root,ik}.rs`, `crates/ddon-client/src/lib.rs` (module line), `Cargo.toml` and `crates/ddon-client/Cargo.toml` (glam), `Cargo.lock`, new `crates/ddon-client/tests/pose.rs`, a new `crates/ddon-cli/tests/conformance/pose.rs` and its line in `conformance/main.rs`'s `families!`. Not `crates/ddon-client/src/motion_list/**` beyond a missing accessor (name it in the handoff), not `crates/ddon-cli/src/model*`.

## Never

- A hinge, pole or axis chosen by a sample's look: only §4's rules.
- A ground or foot correction.
- A root-motion mode read from the motion: it is the caller's option.

## Done

- Step 1's measurement.
- **On np400000_co, every motion, every frame:** every reachable IK end at its target within 0.01 cm; the unreachable chain-frames counted (motion 2, arm 10: 3 frames; measured: `research/scripts/motion-ik-evidence-1/compare_ik.out`); every weighted joint's segment within 0.1 cm of its rest length; joints 16 and 20 within 0.5 cm of their rest height on every frame of motions 0 and 2 (measured within 0.2 cm by the research's solve: MOTION-ATTR-EVIDENCE-1, "Rule for the Rust evaluator"). Motions 161 and 193 are not standing motions and are reported, not held to the feet rule.
- The hinge in the root's local space per chain: arm 6 (0, 1, 0), arm 10 (0, −1, 0), legs 14 and 18 (1, 0, 0) (measured: `compare_ik.out`, `hinge_local`).
- With G1's rows: the solve reproduces `game_solve` on motions 0, 2, 161 and 193 (3,020 chain-frames; measured: MOTION-IK-EVIDENCE-1 §1, "Measured") to 0.001 cm and 0.01 degrees on the pinned frames.
- `cargo xtask check` green, and the handoff (the API MOTION-GLTF-1 will call; glam's version and licence).

Hand back the tip; the coordinator reviews and merges.
