
Summary:
- **The codec:** the explorer's motion codec (main 1b85930) decodes all 37 `.lcm` files unchanged. That is 773 cameras and 59,279 keys, with 0 problems. The FOV curve has no decoder in the explorer yet; DWARF gives its 3 key layouts that occur in the files.
- **The camera:** in IDA 9.3's `uMotionCamera::move` (a lead, not yet a DWARF fact), the camera looks from `mot_pos` toward `mot_target`. `mot_quat` only rotates the up vector, so the glTF orientation must be built as a look-at, not taken from the quaternion.
- **The frame rate:** camera frames are timeline frames. In the canary, all 14 cut switches land exactly on each cut's `frame_num`. The timeline runs at 30 fps (9 of 11 movies measure 29.75 to 30.36), which matches `ddon_client::pose::FRAMES_PER_SECOND`.
- **B96:** take rCameraList out of B96 PC32-TABLES-1 into CAMERA-LIST-1, the same way `.dme` moved to B74. B96 would keep everything after the records as bytes, but CAMERA-LIST-1 must decode those bytes and write them back.
- **The draft:** `brief-draft-camera-list-1.md`, a 4 h package with export and import, the Blender EEVEE check and the Khronos validator. The canary is `st0120ev045`'s `camera.lcm`: 15 cuts, `frame_num` 330 to 2,060.

# CAMERA-LIST-PREP: CAMERA-LIST-1's open facts settled (037 B1982)

Inputs:
- explorer `D:/ddon-client-explorer` main 1b85930, source only (`motion_list/codec.rs`, `track.rs`, `pose.rs`);
- the PC tree `D:/DDON_02030004/nativePC/rom/event/**` and `nativePC/movie`, read-only;
- gate 974's bundle `output_2026-12-02_024_merge974/shared/` (`rCameraList.h`/`.cpp`, `nMotion.h`/`.cpp`, `uMotionCamera.cpp`);
- the reconstructor harness's `crates/reconstructor-harness/src/pc32/tables.rs`;
- IDA 9.3's `DDOORBIS.elf.c`, read as a text lead only.

Scripts and outputs are in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/camera-list-prep/scripts/`. Run each with `python -X utf8 -I <script> > <out>`:
- `lcm_probe.py` → `lcm_probe.txt`;
- `frame_rate.py` → `frame_rate.txt` (ffprobe from `/e/software/ffmpeg/bin`);
- `camera_keys.py` → `camera_keys.txt`.

## 1. The codec

**The PC layout, measured.** Byte offsets of `CAMERA_INFO` match `tables.rs`'s parts:
- `CAMERA_INFO` is 0xac bytes on the PC: 736 gaps of exactly 0xac between consecutive records.
- `userdata` s32[8] sits at 0, `frame_num` at 0x20, `fovtype` at 0x24 and `aspect` at 0x28.
- `mot_pos` is at 0x2c, `mot_target` at 0x50 and `mot_quat` at 0x74. Each is a MOTION_PARAM of 0x24 bytes in the record layout `track.rs` already reads: header, weight, `param_size`, `pparam` at 0xc, value at 0x10, `pparamex` at 0x20.
- `mot_fov` is at 0x98: a CURVE_PARAM of 0x14 bytes (header, `param_size`, `fbottom`, `frange`, `pparam`).
- DWARF's `padding` at 0x2c exists only on the PS4, where the record is 0xd8.
- The header: magic `LCM\0`, version 5, `camera_num` 256 in all 37 files.
- Offsets count from the file's start, as in `.lmt` (`rCameraList::load` adds `mpHdr`).
- `rCameraList::load` moves `pparamex` whenever it is not zero; it applies no type mask. Every quantised track has one, and no kept-type track does.

**What the probe ran.** `lcm_probe.py` follows `codec.rs`: the key sizes, the bit unpacking, the bias of 8, the scales and `PARAMEX_KEPT`. It found:
- 37 files, 773 cameras, 59,279 keys, 0 problems;
- every non-zero byte inside a header, a record, a key block or an ex block (10,616 bytes are zero padding);
- all 11,993 rotation keys within 0.05 of unit norm;
- `userdata` all zero; `fovtype` 1 in 772 cameras and 0 in 1; `aspect` 1.7778.

**Track types:**

| Track | Types (count) |
|---|---|
| pos | LINEARKEY_16 469, VECTOR3_CONST 203, LINEARKEY_8 92, LINEARKEY 9 |
| target | LINEARKEY_16 562, LINEARKEY_8 188, LINEARKEY 14, VECTOR3_CONST 9 |
| quat | POLAR3KEY_32 371, QUATKEY_40 201, POLAR3KEY 109, QUATKEY_48 64, QUATERNION3_CONST 20, QAXIS_Y_32 4, QAXIS_Z_32 3, QAXIS_X_32 1 |

Usage is 1 on pos and target, 0 on quat. Every type in the table already has a codec in `codec.rs`.

**Frames.** In every keyed track (pos 570, target 764, quat 753, fov 49), the frames of all keys but the last sum to `frame_num − 1`.

**The FOV curve is new code.** The types used: FLOAT_CONST 724, FLOATKEY_16 26, FLOATKEY_8 23.
- FLOAT_CONST: the value is in `fbottom`, between 10.3 and 107.1 degrees.
- FLOATKEY_16: the key is `u16 v, u16 frame` and decodes as `fbottom + frange·(v−8)/65520` (`nMotion::fromFloat16`, bundle `nMotion.cpp:11`).
- FLOATKEY_8: the key is `u8 v, u8 frame` with a scale of 240 (`fromFloat8`).
- All 688 FOV keys lie in (0, 180).
- FLOATKEY and FLOAT occur in no file.

## 2. The frame rate

- **Camera frames are timeline frames.** In `st0120ev045.sdl` the uOfsMotionCamera keys `mCut` at frames 0, 330, 480, …, 3658. Each step equals the previous cut's `frame_num` (14 of 14), and the last cut ends at 5718, against `frame_max` 5717. `mFrame` is keyed 0 at each cut and `mSpeed` 0 (mode bytes 1 and 0); which of these drives the cut's frame was not established.
- **The timeline runs at 30 fps.** I compared the 11 `.wmv` durations against their main timelines' `frame_max` (`frame_rate.txt`). Nine give 29.75 to 30.36 frames per second; st0101ev070 gives 32.28 and st0201ev030 gives 38.32, and both have `frame_max` 6000, which looks like a rounded length. This matches `FRAMES_PER_SECOND` 30.
- **Lead from IDA 9.3 (`uMotionCamera::move`):**
  - `mFrame += mSpeed · mDeltaTime`, clamped to `frame_num − 1`;
  - eye = `calcMotionKey(mot_pos)`, target = `calcMotionKey(mot_target)`;
  - up = the quaternion applied to (0, 1, 0);
  - fov = `calcCurveKey`, and `mFovType` is set from `fovtype`.
  The bundle renders `move` as a stub, so this still needs a DWARF or decode check. The unit `mDeltaTime` counts in is not established.

## 3. B96's overlap

B96 PC32-TABLES-1 is still a draft (`research/prep4-readers/brief-draft-pc32-tables-1.md`). It reads `lcm` as a table image with the rest kept as bytes. CAMERA-LIST-1 must decode exactly that rest (the key and ex blocks) and lay it out again on write, so the B96 form would be rewritten.

The recommendation: B96 drops `lcm`, as it dropped `.dme` to B74, and CAMERA-LIST-1 owns rCameraList's reader and its PS4 crossing. The crossing facts are `tables.rs`'s `CAMERA_INFO` parts: PS4 padding after 0x2c and after each `param_size`, 8-byte `pparam`/`pparamex`/curve `pparam`, 8-byte slots, and the rest at the next multiple of 16.

The two packages then share no file except the registry lines. CAMERA-LIST-1 does not have to wait for B96, and it should not wait for SCHEDULER-VALUES-1 either.

## 4. The draft

`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/camera-list-prep/brief-draft-camera-list-1.md` (4 h). It covers:
- a shared nMotion record and curve module: `track.rs`'s MOTION_PARAM reader over any whole-file image, plus the curve codec;
- `ddon_client::camera_list` V5 plus `Unknown`, byte for byte, with a `ViaPc` PS4 crossing;
- `camera export`: one glTF camera per cut, built as a look-at from eye, target and up at 30 fps; yfov in `extras` or through KHR_animation_pointer; a `.ddon-camera.json` sidecar;
- `camera import`, byte for byte with a per-track report;
- the Blender headless EEVEE check (target at the image centre within 1 px, up within 1 degree) and the Khronos validator;
- the canary `event/st0120/ev045/list/camera/camera.lcm`, then all 37 through conformance;
- rstest tables per equivalence class.

## Not verified

- The camera semantics (look-at with up from the quaternion; frame step `mSpeed·mDeltaTime`) rest on IDA's decompile only.
- `fovtype`'s meaning (vertical or horizontal FOV) is unknown.
- What `mFrame`'s mode 1 means in the timeline.
- The PS4 `.lcm` files were not measured here; the crossing rests on the harness's facts.
- The two movie outliers (32.28 and 38.32) are unexplained.

## Files

- `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/camera-list-prep/brief-draft-camera-list-1.md`
- `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/camera-list-prep/scripts/` — `lcm_probe.py`/`.txt`, `frame_rate.py`/`.txt`, `camera_keys.py`/`.txt`
