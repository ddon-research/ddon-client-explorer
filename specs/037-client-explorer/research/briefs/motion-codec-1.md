Slots: none.

# Brief: plan-MOTION-CODEC-1: rMotionList's tracks as typed values: the 12 key codecs decoded, sampled and encoded (037 B77)

Role: implementer, plan-MOTION-CODEC-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none. The evidence is read: MOTION-CODEC-RESEARCH-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/motion-codec-research-1/report.md` §2, §4) took each codec's key size from the ELF's `nMotion::MotKeyFuncList` (0x247b470, 16 × {paramSize, getFrame, getParam}) and the bit layouts, the −8 bias and the scales from `orbis-objdump` of `nMotion::fromQuat32/40/48/64`, `fromQAxisX32` and `getFrame_KEY<T>`; MOTION-IK-EVIDENCE-1 (`research/motion-ik-evidence-1/report.md` §3) read `nMotion::calcMotionKey` (0x1157520) and the interpolation. Its Python (`research/scripts/motion-codec-research-1/lmt.py`, `reencode.py`) is the reference only: nothing of it enters the explorer.

Usage: the user, 2026-12-02, on the Leo sample: "What about his animations and poses? Are we able to cycle them?" (B46). Every later motion package (the pose evaluator B78, `motion export`/`import` B46, the enemy export B75) reads tracks through this package's API.

## Where you work

The paused texture lane's kept worktree, which becomes the motion lane (disjoint from the core lane, MATERIAL-STATES-1 in `core-1`, and the montage lane, `montage-1`): `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c motion-codec-1 main` (main 062746f; the branch `texture-import-1` stays as it is, never delete or move it). `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/model-vertex-1` (warm, 24 GB) in every cargo and xtask call: drive C is tight, so build no other target dir. Scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/motion-codec-1/`. MOTION-POSE-1 and MOTION-GLTF-1 follow you in this worktree. Work only in your worktree, with absolute paths; never push; never write into `D:/DDON_02030004` or `D:/ddon-data-s2`.

The explorer's `AGENTS.md` is binding: the domain takes bytes and reads no file; a layout cites its source by header or function (`nMotion.h`, `nMotion::MotKeyFuncList`, `nMotion::fromQuat48`, `nMotion::calcMotionKey`); comments state what the code is now, with no reference to the reconstructor, a task id, a count of files or how a finding was made; tests live in `tests/`, drive public entries and are rstest tables; no Python; no `unwrap`, no `panic!`; widths through `try_from`. Gate: `cargo xtask check`, then conformance: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked -p ddon-cli --test conformance -- --nocapture 2>&1 | rg '^conformance:'`.

## What exists

- `crates/ddon-client/src/motion_list.rs`: `MotionList::V67(Motions)`, `Motions { motions: Vec<RelOffset>, data: Rest }`. The motions after the table are kept as bytes in the PC layout; a PS4 file is read through the PC image it narrows to (`Ps4Route::ViaPc`), so the view below reads `data` for both layouts. The write stays the bytes.
- `crates/ddon-client/src/pc32/motion.rs`: the PC and PS4 record tables (do not change it). PC: `MOTION_INFO` 0x3c (`param` u32 @0, `param_num` @4, `frame_num` @8, `loop_frame` s32 @0xc, `base_trans` @0x10, `base_quat` @0x20, `info` @0x30, `seq_info` @0x34, `kf_info` @0x38); `MOTION_PARAM` 0x24 (`header` @0 = `type:8 usage:8 jnt_type:8 jnt_no:8`, `weight` f32 @4, `param_size` @8, `pparam` @0xc, `value` MtFloat4 @0x10, `pparamex` @0x20); `MOTION_PARAM_EX` = `vrange` MtFloat4, `vbottom` MtFloat4 (`nMotion.h`). `info` = `attr:16 kf_num:5 seq_num:3 duplicate:3` (`D_MOTION` 1, `D_SEQUENCE` 2, `D_KEYFRAME` 4).
- Every offset in a motion (`pmotion`, `param`, `pparam`, `pparamex`) is from the file's start (`rMotionList::load` adds the header's address). In `Motions::data` the byte at file offset `o` is at `o − (8 + 4 · motion_num)` on the PC image; an offset before the data or past its end is refused by name, never a panic.
- `pparamex` exists only for the types outside the load's mask 0x34f (types 0, 1, 2, 3, 6, 8, 9 have none).
- The conformance family `crates/ddon-cli/tests/conformance/motion.rs` (today only `versioned`).

## The codecs (quoted from MOTION-CODEC-RESEARCH-1 §2)

Bit 0 is the LSB. `S` is the scale; a quantised component decodes as `bottom + range · (v − 8) / S`, then a rotation is normalised. Key count = `param_size / key bytes`. Each key stores the frame count to the next key; 0 holds.

| type | `nMotion.h` name | key bytes | layout | decode | EX | frames field | stored values (measured: §2 table) |
|---|---|---|---|---|---|---|---|
| 1 | VECTOR3_CONST | 0 | `MOTION_PARAM.value` | value | no | – | – |
| 2 | QUATERNION3_CONST | 0 | `value` (x,y,z,w) | value | no | – | – |
| 3 | LINEARKEY | 16 | f32 x,y,z; u32 frame | float | no | u32 @0xc | – |
| 4 | LINEARKEY_16 | 8 | u16 x,y,z,frame | S = 65520 | yes | u16 @6 | 8..65528 |
| 5 | LINEARKEY_8 | 4 | u8 x,y,z,frame | S = 240 | yes | u8 @3 | 8..248 |
| 6 | POLAR3KEY | 8 | u64: x s14 @42, y @28, z @14, w @0 | s14 / 4096, normalise | no | u8 @7 | −4096..4096 |
| 7 | POLAR3KEY_32 | 4 | x @21, y @14, z @7, w @0, 7 bits each | S = 112, normalise | yes | bits 28–31 | 8..120 |
| 11/12/13 | QAXIS_X/Y/Z_32 | 4 | the axis's value @0 (14 bits), w @14 (14 bits); the other two components = bottom | S = 16368, normalise | yes | bits 28–31 | 8..16376 |
| 14 | QUATKEY_48 | 6 | d = u32@0, h = u16@4: x = d&0x7ff; y = ((d>>5)&0x7c0)\|((d>>16)&0x3f); z = ((d>>21)&0x7fe)\|(h&1); w = (h>>1)&0x7ff | S = 2032, normalise | yes | h>>12 | 8..2040 |
| 15 | QUATKEY_40 | 5 | b0, d = u32@1: x = (b0<<1)\|(d&1); y = ((d<<1)&0x1fc)\|((d>>8)&3); z = ((d>>7)&0x1f8)\|((d>>16)&7); w = ((d>>15)&0x1f0)\|((d>>24)&0xf) | S = 496, normalise | yes | b4>>4 | 8..504 |
| 8 / 9 | VECTOR3 / QUATERNION4 | 12 / 16 | f32, one key per frame | float | no | 1 | (no file) |
| 10, 16, 17 | POLAR3, HERMITE3, SMALLEST3 | 0 / – | – | – | – | – | (no file): refused by name |

**Sampling** (`nMotion::calcMotionKey`; MOTION-IK-EVIDENCE-1 §3): walk the keys to `frame`; `t = (frame − key_start) / key_frames`; translations and scales lerp; quaternions nlerp: `normalize((1 − t)·q0 ± t·q1)`, the sign from `dot ≥ 0`. A key of 0 frames holds.

**Encoding** (MOTION-CODEC-RESEARCH-1 §4): `round((v − bottom) / range · S) + 8` per stored component; from the decoded value **before** normalising, with the stored range and bottom, it gave back 100% of the raw keys in every codec (measured: `research/scripts/motion-codec-research-1/reencode_leo.out`, on Leo's 29 lists only; this package measures all 1,818). From a normalised quaternion only 37–70% match (measured: same file), which is why an unchanged track keeps its raw keys (B46's rule, not this package's).

## Do

1. **Measure first** (a conformance print over every loose `.lmt`): files, `pmotion` slots, non-null motions, `duplicate` bits, tracks by type, keyed tracks. The research's figures to agree with or differ from by name: 1,818 files, 154,478 slots, 35,392 motions, `duplicate` 0: 27,941 and 1: 7,451 (D_MOTION motions counted again), tracks by type as the §2 table's "all files" column (measured: `research/scripts/motion-codec-research-1/stats_all.out`).
2. **The view** in a new `crates/ddon-client/src/motion_list/track.rs` (`motion_list.rs` gains its `mod` lines and `Motions::motion(index) -> Result<Option<Motion<'_>>, Error>`): `Motion { frame_num, loop_frame, base_trans, base_quat, attr, kf_num, seq_num, duplicate }` and `tracks() -> Result<Vec<Track<'_>>, Error>`; `Track { kind: TrackType, usage, jnt_type, jnt_no, weight, value: [f32; 4], ex: Option<ParamEx { range: [f32; 4], bottom: [f32; 4] }> }` with `keys() -> Result<Vec<Key>, Error>` (`Key { frames: u32, value: [f32; 4], raw: RawKey }`, `RawKey` the stored components) and `sample(frame: f32) -> Result<[f32; 4], Error>`. `TrackType` is an enum of the 18 `MOTION_PARAM::TYPE` values plus `Unknown(u8)`; `usage` an enum of 0 joint rotation, 1 joint translation, 2 scale, 3 root rotation, 4 root translation, and `Other(u8)` (5 is in the files: 6,702 VECTOR3_CONST tracks, ignored by `uModel::setupMotionParam`'s switch: MOTION-CODEC-RESEARCH-1 §2).
3. **The codecs** in a new `crates/ddon-client/src/motion_list/codec.rs`: `decode(kind, key_bytes, ex) -> Result<Key, Error>` and `encode(kind, value, frames, ex) -> Result<Vec<u8>, Error>`, both exact inverses for a stored value; a frames value past the field's width (15 for a 4-bit field, 255 for a u8) refused by name; a zero `range` component encodes as 8 and is counted in step 5. Constants as `const` with the function they come from.
4. **No change to the write**: the file bytes stay `Motions::data`; `verify` stays 1,818 of 1,818.
5. **Conformance** (`crates/ddon-cli/tests/conformance/motion.rs`, a new test function): over every loose `.lmt`, through the view: the counts of step 1; per codec the min and max stored value (each must lie in [8, top], −4096..4096 for type 6); the keyed tracks whose key frames sum to `frame_num − 1`, and those that sum to `frame_num`, printed apart (the research's check accepted either: `lmt.py` `stats()`, "key frame sum == frame_num or frame_num-1: 1414355 other: 0"; the split is this package's measurement); every key re-encoded from its decoded value with its track's range and bottom, compared with the raw bytes, per codec; the zero-range components. Print each as a `conformance:` line.
6. **Tests** (`crates/ddon-client/tests/motion_codec.rs`, a builder under `tests/motion_builder/` writing a synthetic `.lmt` with the schema): rstest tables, one row per class: per codec, stored values 8, top and mid; for type 6 the signs (−4096, 0, 4096); each frames field at 0 (hold), 1 and its maximum, and one past it on encode (refused); a track with `param_size` not a multiple of its key size (refused by name); an offset before or past the data (refused by name); a constant track (no keys); types 8 and 9 (one key per frame); types 10, 16, 17 (refused by name); a `D_MOTION` motion read as it is; sampling at a key, between keys, past the last key, and the nlerp sign flip (dot < 0).

## Files

New `crates/ddon-client/src/motion_list/{track,codec}.rs`, `crates/ddon-client/src/motion_list.rs` (its `mod` lines and the `motion` accessor), new `crates/ddon-client/tests/motion_codec.rs` and `crates/ddon-client/tests/motion_builder/mod.rs`, `crates/ddon-cli/tests/conformance/motion.rs`. Not `crates/ddon-client/src/pc32/**`, not `crates/ddon-cli/src/model*` (the core lane's).

## Never

- A value from a sample or a name: every width, shift, bias and scale cites the ELF function it comes from.
- A change to the bytes `verify` writes.
- B38 MOD-BYTES-1's decoding of the same motion bytes: if it lands first, keep its API and build on it.

## Done

- Step 1's counts, each equal to the research's or the difference named with the field that decides it.
- **1,818 of 1,818 `.lmt` read through the view**; **1,414,355 keyed tracks** (measured: `stats_all.out`, the sum of its keyed types) whose key frames sum to `frame_num − 1` or `frame_num`, the two counts printed, 0 other; every stored value in [8, top] per codec; **100% of raw keys** given back by `encode(decode(raw))` with the stored range and bottom, per codec, over all 1,818 files.
- `verify` stays 1,818 of 1,818 (the whole-folder test unchanged).
- `cargo xtask check` green, and the handoff (the API names MOTION-POSE-1 will call).

Hand back the tip; the coordinator reviews and merges.
