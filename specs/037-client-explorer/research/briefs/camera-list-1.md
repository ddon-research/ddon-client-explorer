Slots: none.

# Brief: plan-CAMERA-LIST-1: rCameraList (`.lcm`) read through the motion codec, exported as a glTF camera animation and imported byte for byte (037 B1982)

Role: implementer, plan-CAMERA-LIST-1. Backlog B1982. Time box: 4 hours. At 3.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: the user asked for events and cutscenes. EVENT-RESEARCH-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/event-research-1/report.md`) found that each of the 37 scripted cutscenes plays its camera from one rCameraList. CAMERA-LIST-PREP (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/camera-list-prep/report.md`) measured that the explorer's motion codec decodes all 37 files unchanged. This package takes rCameraList out of B96 PC32-TABLES-1, as `.dme` went to B74. B96 drops `lcm` from its table images.

## Where you work

A new explorer worktree from main (1b85930 or later): `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/camera-list-1 -b camera-list-1 main`. Set `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/camera-list-1` in every cargo and xtask call. Keep scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/camera-list-1/`. Never push, and never write into the client folders.

The explorer's `AGENTS.md` is binding:
- The domain takes bytes and reads no file.
- A layout cites its header or function (`rCameraList::load`, `uMotionCamera::move`).
- Comments state what the code is now.
- Tests live in `tests/`, drive public entries and are rstest tables.
- No Python.

The gate is `cargo xtask check`, then conformance: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`, `cargo test --release --locked -p ddon-cli --test conformance`.

**How a class is added:**
- a `#[resource(...)]` version enum over binrw records with `#[derive(FieldTable)]`;
- one line in `crates/ddon-client/src/catalog.rs`'s `resources!` table;
- a module line in `lib.rs`;
- its `Ps4Route`;
- its conformance family.

Shapes to copy: `motion_list.rs` with `pc32/motion.rs`, and `montage.rs` with `pc32/montage.rs`.

## Facts (measured; cite the function, not this brief)

**Layout** (`rCameraList.h`, `rCameraList::load` at 0x11c2240, gate 974's bundle `shared/`):
- `CAMERA_LIST_HDR`:
  - `magic` `LCM\0` (0x4d434c);
  - `version` u16, `DATA_VERSION` 5;
  - `camera_num` u16, 256 in every file;
  - 256 `pcamera` offsets from the file's start, 4 bytes on the PC and 8 on the PS4, 0 for an empty slot.
- `CAMERA_INFO`, 0xac bytes on the PC and 0xd8 on the PS4:
  - `userdata` s32[8], all zero in 773 of 773;
  - `frame_num` at 0x20;
  - `fovtype` at 0x24;
  - `aspect` f32 at 0x28;
  - `mot_pos` at 0x2c, `mot_target` at 0x50 and `mot_quat` at 0x74 (`nMotion::MOTION_PARAM`, 0x24 on the PC, the record `motion_list/track.rs` already reads);
  - `mot_fov` at 0x98 (`nMotion::CURVE_PARAM`, 0x14 on the PC: `header`, `param_size`, `fbottom`, `frange`, `pparam`).
- The PS4's `padding` at 0x2c exists only on the PS4. Every PS4 widening is in the reconstructor harness's `crates/reconstructor-harness/src/pc32/tables.rs` `CAMERA_INFO` parts: facts to copy, never a dependency.
- `rCameraList::load` moves `pparam` and `pparamex` whenever they are not 0. Unlike rMotionList, it applies no type mask. A quantised type's `pparamex` is set in every file, and a kept type's is 0 in every file.
- The key blocks follow the records from the next multiple of 16. Every non-zero byte of the 37 files is in a header, a record, a key block or a `MOTION_PARAM_EX`; 10,616 bytes are zero padding.

**The codec:** `motion_list::codec::decode`/`encode` decode the 59,279 keys of 773 cameras unchanged, with 0 problems.
- Position and target: LINEARKEY, LINEARKEY_16, LINEARKEY_8 and VECTOR3_CONST.
- The up rotation: POLAR3KEY, POLAR3KEY_32, QAXIS_X/Y/Z_32, QUATKEY_40, QUATKEY_48 and QUATERNION3_CONST.
- In every keyed track, the frames of all keys but the last sum to `frame_num − 1`.

**The FOV curve** (`nMotion::CURVE_PARAM::TYPE`; the keys are `CPARAM_FLOATKEY*` in `nMotion.h`):
- FLOAT_CONST: 724, the value in `fbottom`.
- FLOATKEY_16: 26; the key is `u16 v, u16 frame` and decodes `fbottom + frange · (v − 8) / 65520` (`nMotion::fromFloat16`).
- FLOATKEY_8: 23; the key is `u8 v, u8 frame` and decodes with a scale of 240 (`fromFloat8`).
- FLOATKEY (`f32 v, u32 frame`) and FLOAT have no file: give them the codec from `nMotion.h`, or refuse them by name.
- 688 FOV keys, all in (0, 180) degrees.

**The camera** (lead: IDA 9.3 `uMotionCamera::move`; confirm on DWARF before citing):
- `mot_pos` is the eye and `mot_target` the look-at point.
- `mot_quat` only rotates the up vector: up = (2xy − 2wz, 1 − 2(x² + z²), 2yz + 2wx).
- FOV comes from `calcCurveKey`; `mFovType` is set from `fovtype` (1 in 772 of 773).
- The frame is clamped to `frame_num − 1`, and `mFrame += mSpeed · mDeltaTime`.
- The view is therefore look-at(eye, target, up). It is not the quaternion as an orientation.

**The frame rate:**
- In the canary, the timeline's `mCut` keys switch cuts exactly at each cut's `frame_num` (14 of 14), so camera frames are timeline frames.
- The timeline runs at 30 frames per second. The 11 pre-rendered movies' durations against their timelines' `frame_max` give 29.75 to 30.36 in 9 of 11 (`frame_rate.txt`).
- Use `ddon_client::pose::FRAMES_PER_SECOND` (30).

## Do

1. **Measure first** (a conformance print): 37 `.lcm`, 0 read today.
2. **The nMotion records:** make `motion_list::track`'s `MOTION_PARAM` record reader usable over any whole-file image. The keys' offsets count from the file's start in both classes. Do it in a shared `nmotion` module the two classes use, never a copy. Add the curve codec there: `CurveType`, decode and encode for FLOATKEY, FLOATKEY_16 and FLOATKEY_8, with the frame fields' limits refused by name as `codec.rs` does.
3. **rCameraList** (`ddon_client::camera_list`, `.lcm`, `V5` plus `Unknown`):
   - the header;
   - the 256 slots;
   - each `CAMERA_INFO` as fields (userdata, frame_num, fovtype, aspect, three tracks, the curve);
   - each track's keys through the codec, each curve's keys through the curve codec.
   The write re-lays the records and blocks in the file's order, with zero padding at the measured alignments. 37 of 37 must come back byte for byte. The PS4 route is `ViaPc` through a `pc32` crossing from the harness's parts. The crossing fails closed: a dropped byte must be zero.
4. **`camera export <.lcm>… --out <.gltf|.glb>`** (in `ddon-cli/src/camera/`, beside `motion/`; reuse `motion/gltf_io.rs`'s writer and frame times):
   - one glTF perspective camera node per cut;
   - one animation per cut named `<list>_<cut>`;
   - translation = eye;
   - rotation = the look-at orientation from eye, target and up, keyed at every frame from 0 to `frame_num − 1`;
   - yfov from the FOV curve, keyed in `extras` (core glTF cannot animate yfov; KHR_animation_pointer may, so record which one was used);
   - `aspectRatio` from `aspect`.
   Beside it goes a `.ddon-camera.json` sidecar for everything glTF has no place for: each track's type, usage, weight, ex and raw keys, the curve's type and raw keys, fovtype, userdata and the slot indices. Without that sidecar, the import cannot rebuild the file.
5. **`camera import <.gltf|.glb> --sidecar <.ddon-camera.json> --out-dir <dir>`**: each file is rebuilt byte for byte where nothing changed. An edited camera (a moved key) is re-encoded through the codec, as `motion import` does, with a per-track report: `kept`, `re-encoded` or `not-applied` with why.
6. **Blender check:** export the canary's 15 cuts. Import them in Blender headless (`C:/Tools/blender-5.3`, `-b`) and render frame 0 and the middle frame of cut 0 with EEVEE, looking from the exported camera at a marker placed at the target. The target must be at the image centre within 1 pixel, and the camera's up must agree with the decoded up vector within 1 degree. Also run the Khronos glTF validator on the export: 0 errors.

## Files

- `crates/ddon-client/src/camera_list.rs` (new);
- `crates/ddon-client/src/pc32/camera_list.rs` (new);
- a shared nMotion record and curve module under `crates/ddon-client/src/motion_list/` (or `nmotion.rs`), and `motion_list/track.rs` (moving to it);
- `crates/ddon-cli/src/camera/` (new) and `crates/ddon-cli/src/lib.rs` (the command);
- tests: `crates/ddon-client/tests/camera_list.rs`, `crates/ddon-cli/tests/camera.rs`, a conformance family;
- the registry lines in `lib.rs`, `catalog.rs` and `conformance/main.rs` (append-only).

## Tests (rstest tables, synthetic files)

- **Header:** no camera; one; many; a slot at 0 between live ones; an offset past the end or into a record; a version other than 5 (read as `Unknown`, kept as bytes).
- **Each track type the files use:** const; float keys; each quantised type at its field's 0, its maximum and the bias of 8; a quantised type with no `pparamex` (refused by name); a `param_size` that is not a whole number of keys.
- **The curve:** const, FLOATKEY_16 and FLOATKEY_8, each at 0, its maximum and the bias; an unknown curve type.
- **The PS4 crossing:** PC to PS4 to PC; a non-zero byte in PS4 padding (refused).
- **Export and import:** a two-cut list exported and imported byte for byte; a key moved in glTF re-encoded and read back at the moved value within the type's step.

## Never

- No change outside your worktree; no push; no write into `D:/DDON_02030004` or `D:/ddon-data-s2`.
- No guessed width, no name heuristic, no `unwrap`, no `#[cfg(test)]` in `src/`, no committed game file.
- No claim that every client file round-trips.
- No model call.

## Done

- 37 of 37 `.lcm` read and written back byte for byte (PC), and crossed PC to PS4 to PC. `verify` shows rCameraList at 37 of 37, and the unread ratchet falls by one class.
- `camera export` and `camera import` of the canary `event/st0120/ev045/list/camera/camera.lcm` (in `st0120ev045.arc`; 15 cuts, frame_num 330 to 2,060) byte for byte. The same holds for all 37, through a conformance test.
- The Blender EEVEE check and the Khronos validator pass on the canary, with the renders at `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/camera-list-1/`.
- `cargo xtask check` green; conformance before and after (release), every earlier count identical or higher.
- A handoff in your final message: the counts, the FOV route chosen (extras or KHR_animation_pointer), what stays unproven, and the tip.
