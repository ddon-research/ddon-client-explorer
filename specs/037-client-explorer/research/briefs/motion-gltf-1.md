Slots: none.

# Brief: plan-MOTION-GLTF-1: `motion export` and `motion import`: a motion list as named glTF animations on a model's skeleton, and back byte for byte (037 B46)

Role: implementer, plan-MOTION-GLTF-1. Backlog B46. Time box: 3.5 hours. At 3.25 hours, commit and end with a handoff (what is done, what is left).

IDA: none. The evidence is read (MOTION-CODEC-RESEARCH-1 §3, §4, `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/motion-codec-research-1/report.md`; MOTION-IK-EVIDENCE-1 §5; MOTION-ATTR-EVIDENCE-1). The research's `motion_to_gltf.py`, `reencode.py` and `blender_motion.py` (`research/scripts/motion-codec-research-1/`) are the reference only.

Usage: the user, 2026-12-02, on the Leo sample: "What about his animations and poses? Are we able to cycle them?" An export carries its motions as named glTF animations on its rig, which Blender's Action editor cycles; the way back keeps every unchanged track's bytes. `npc export` (B62) and `enemy export` (B75) compose this command's domain later.

## Where you work

The worktree `D:/ddon-client-explorer-wt/model-vertex-1` (free since MOTION-POSE-1 merged at main d41644d; it sits on `motion-pose-1`): `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c motion-gltf-1 main`. `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/model-vertex-1` (warm). Scratch and samples only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/motion-gltf-1/`. Never push; never write into `D:/DDON_02030004` or `D:/ddon-data-s2`.

The explorer's `AGENTS.md` is binding (the CLI composes the domain; the domain reads no file; comments as the code is now; tests in `tests/`, rstest tables, the file system through the CLI's `Context` fake; no Python; no `unwrap`). Gate: `cargo xtask check`, then conformance (release, `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`).

**Coordinator's note (2026-12-02):** promoted from `research/prep5-enemy-motion/brief-draft-motion-gltf-1.md`. Main now also has MATERIAL-TRANSLATE-1 (4b2c5c0: `model export` writes the colour sets as `KHR_materials_variants`): read `model/export.rs` as it is on main before you rely on the joints' and skin's shape below, and name any difference in the handoff.

## What exists

- MOTION-CODEC-1: `Motions::motion(i)`, `Motion::tracks()`, `Track::{keys, sample}`, `codec::{decode, encode}`.
- MOTION-POSE-1: `Skeleton::new`, `pose::evaluate(…, &PoseOptions { root, start_frame, mirror })`, `Pose { locals, worlds, placement, chains }`.
- `model export` (`crates/ddon-cli/src/model/`, the core lane's files: read, never edit): joints become nodes named `joint_<index>` with a `matrix` and `extras` `{ no, parent, symmetry, radius, length, offset }`, one skin over every joint (`model/export.rs` `fn joints`, `fn skin`); `model/document.rs`'s `Builder` holds the buffer.
- The glTF crate `gltf` 1.4 with `names`, `extras`, `utils` (workspace `Cargo.toml`).

## The rules (from the research)

- **Spaces:** a usage-0 track is the joint's local rotation as it is; a usage-1 track replaces the local translation; joint 0's translation is absolute (MOTION-CODEC-RESEARCH-1 §3). Joints match by `extras.no` = MT number.
- **Animated nodes need TRS:** the export writes each joint node's `matrix` as `translation`/`rotation`/`scale` (decomposed; a node whose matrix is not a rotation, translation and positive scale is refused by name).
- **Time:** one frame is 1/30 s at speed 1 (MOTION-IK-EVIDENCE-1 §3). Keys are written at every integer frame 0..`frame_num − 1` (the IK bake is per frame); `LINEAR` interpolation for translations, and for rotations (glTF's `LINEAR` rotation is slerp; the frames are dense enough that it differs from nlerp only between frames).
- **IK baked:** each chain's root, mid and end get the evaluator's locals per frame.
- **Root motion:** a node `root_motion` above the skeleton's roots carries the placement (`--root travel`, the default) or none (`--root in-place`), with the start frame as seed (MOTION-ATTR-EVIDENCE-1).
- **The way back** (MOTION-CODEC-RESEARCH-1 §4, "Rule for the encoder"):
  - keep each track's raw keys and EX record while its decoded samples are unchanged: compare the glTF's values at the track's key frames with the decoded keys, each within half its codec's step (`range / S` per component), never the bytes;
  - re-encode an edited track in its own codec, its range and bottom fitted to the new values, keys at the same frames;
  - turn a baked chain back into its tracks: the end's model-space translation and rotation, the root's rotation; the mid has no track;
  - the `root_motion` node goes back to joint 255's usage 3 and 4 tracks;
  - never rewrite a `D_MOTION`, `D_SEQUENCE` or `D_KEYFRAME` motion's shared data on its own (an edit to a duplicated motion is refused by name);
  - a change in a track's key count (a new key, a split gap past 15 or 255 frames) needs the motion re-laid out: refused by name in this package (`NotApplied` in the report), the follow-up named in the handoff.

## Do

1. **Measure first:** the 29 lists Leo plays (the paths in `research/scripts/motion-codec-research-1/leo_lmt.txt`: the 13 `obj/np/np400000/motion/*` lists and the 16 `npc0005_000` event lists) through the view: motions, tracks, D_MOTION motions; the body skeleton's match (every `jnt_no` in the lists found among `pl000000_00.mod`'s joint numbers, or the missing numbers listed).
2. **`motion export <lmt>… --model <.gltf> [--motions <i,j,…>] [--root travel|in-place] --out <.gltf|.glb>`** in a new `crates/ddon-cli/src/motion.rs` with `motion/{export,import,sidecar}.rs`: the model document `model export` wrote, with one animation per motion named `<list>_<index>` (the list's file stem, the index in three digits), and a sidecar `<out>.ddon-motion.json`: per list its path and the original file's hash; per motion its index, `frame_num`, `loop_frame`, the `.lmt` attr bits, `duplicate`; per track its codec, usage, `jnt_type`, `jnt_no`, weight, EX record, raw keys (base64) and their hash; per chain its numbers and type; the bytes of the file outside the tracks' keys (records, sequences, key-frame infos) as kept spans, as `model/sidecar.rs` keeps them. `--model none`: no skeleton; one node per joint number at the identity rest, each track written as its channel as stored (IK not baked, chain ends marked in `extras` as model-space targets), for lists with no model.
3. **`motion import <.gltf> --sidecar <.ddon-motion.json> --out-dir <dir>`**: each list rebuilt from the document and the sidecar alone by the way-back rules, and a report on stdout: per track `kept`, `re-encoded` or `not-applied` with the reason.
4. **Conformance** (`crates/ddon-cli/tests/conformance/motion.rs`, a new test beside MOTION-CODEC-1's): Leo's 29 lists exported with the body (`model export` of `Human/obj/pl/pl000000/model/pl000000_00.mod` into a temp dir) and imported back byte for byte; every loose `.lmt` (1,818) through `--model none` and back byte for byte; the exported np400000_co document read back with the `gltf` crate and walked in Rust: joints 16 and 20 within 0.5 cm of their rest height on every frame of motions 0 and 2, every chain segment within 0.1 cm of its rest length.
5. **The 10-degree edit:** in np400000_co motion 0, one joint with a usage-0 keyed track, every key's rotation turned by 10° about the joint's local X in the document; import; decode the result: that track's keys within one step of its codec of the edited values, every other track kept byte for byte.
6. **Tests** (`crates/ddon-cli/tests/motion.rs`, synthetic files through the CLI's `run` and `Context` fake): rstest rows: one motion, many; a list with a null `pmotion` slot; a constant track; a chain baked and unbaked back; `--root in-place` and `travel`; an unchanged track kept; an edited track re-encoded; an edit to a D_MOTION motion (refused); a key-count change (not applied); a joint number the model lacks (listed, its track kept); a model node with a non-TRS matrix (refused).
7. **The Blender sample (not the acceptance):** Leo's body with np400000_co's motions 0, 2, 161 and 193 under `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0005/motion-rust/`, opened in Blender 5.3 headless (`C:/Tools/blender-5.3`, `-b --factory-startup`) with the research's `blender_motion.py`: it lists 4 actions, and a 6-frame contact sheet per motion beside the research's (`target/explorer-samples/npc-n0005/motion/contact-np400000_co_*.png`). Report the command and the log; the user sees the sample only after this check.

## Files

New `crates/ddon-cli/src/motion.rs` and `crates/ddon-cli/src/motion/{export,import,sidecar}.rs`, `crates/ddon-cli/src/lib.rs` (the `Motion` subcommand line), new `crates/ddon-cli/tests/motion.rs`, `crates/ddon-cli/tests/conformance/motion.rs`, the README's `motion` rows. Not `crates/ddon-cli/src/model*`: if the glTF builder or the model export's entry must be shared, name the one-line visibility change in the handoff and let the coordinator place it after the core lane's merge.

## Never

- A raw key rewritten when its decoded samples did not change.
- A frame rate, hinge or root seed other than the rules above.
- Python or a Blender script in the explorer: Blender is the sample's check, outside it.

## Done

- Step 1's measurement.
- **Byte for byte:** Leo's 29 lists through export and import with the body; all 1,818 `.lmt` through `--model none` and back.
- **The edit:** the 10-degree edit decodes back within its codec's step; every other track kept.
- **The Rust check:** on the exported document, the feet (0.5 cm) and the limb lengths (0.1 cm) on motions 0 and 2.
- The Blender sample's command and log (4 actions listed).
- `cargo xtask check` green, and the handoff (the domain entry `npc export` and `enemy export` will call).

Hand back the tip; the coordinator reviews and merges.
