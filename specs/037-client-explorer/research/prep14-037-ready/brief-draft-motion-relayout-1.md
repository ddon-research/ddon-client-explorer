Slots: none.

# Brief: plan-MOTION-RELAYOUT-1: an edited motion written back when its layout changes: keys added or moved, gaps split, constant tracks (037 B1944)

Role: implementer, plan-MOTION-RELAYOUT-1. Backlog B1944 (037). Size M. Time box: 3 hours. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: the user asked whether animations are fully supported; Leo (n0005) comes first. `motion import` writes an edited track only when its key count and frames stay as they were; every other edit comes back `not-applied`. MOTION-RELAYOUT-PREP (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/motion-relayout-prep/report.md`) measured the game's layout over all 1,818 PC `.lmt` files. This refreshes the 2026-12-02 brief (`research/briefs/motion-relayout-1.md`, 5 hours on 1b85930) onto explorer main 408745f and cuts it to M: Leo's rows here; the `D_MOTION` rows (5a, 5b; none of Leo's 12 lists has a D_MOTION motion, 892 of the 976 sharing files are under `EM/`) become plan-MOTION-RELAYOUT-2 (S, after this one, for the enemy export).

**The coordinator's ruling (2026-12-02):** a key time off the 1/30 s frame grid is refused by name, never rounded; the appended-block rule is admitted as measured.

Measured on explorer main 408745f:

- The only motion change since 1b85930 is CAMERA-LIST-1 (4d4f828): it moved the track reader and codec into shared modules that rCameraList also uses: `crates/ddon-client/src/motion_list/param.rs` (`nMotion::MOTION_PARAM`, 0x24 bytes, `Track`, `Param::record(param_size, pparam, pparamex)`, `Param::key_bytes`, `sample` as `calcMotionKey`), `motion_list/curve.rs` (`decode`, `encode`, `encode_key`, `Curve::record`), `motion_list/codec.rs`; `motion_list/track.rs` lost 300 lines to them; `pc32/motion.rs` shrank by 113 and shares the crossing with `pc32/camera_list.rs`. The writer builds on `param.rs`'s record writer and `codec`/`curve`'s encoders, never a copy.
- `crates/ddon-cli/src/motion/import.rs` (591 lines) holds 19 `not-applied`/refusal sites; `crates/ddon-cli/src/camera/import.rs` 10 (a camera key-count edit is out of scope here; name in the handoff whether the writer serves it).
- Tests on main: `crates/ddon-client/tests/motion_list.rs`, `motion_codec.rs`, `motion_builder/`, `camera_list.rs`; `crates/ddon-cli/tests/motion.rs`, `motion_gltf/`, `camera.rs`.

## The rule

As the 2026-12-02 brief's section "The rule" states it (`research/briefs/motion-relayout-1.md`; measured in `research/motion-relayout-prep/scripts/lmt_layout_all.txt`): the game's layout order (header, `pmotion`, MOTION_INFOs at 16; per motion its MOTION_PARAM block, its EX records from the next 16, its key blocks each at the next 4, sequences, key-frame infos; trailing data carried); frames of all keys but the last sum to `frame_num − 1`; long gaps split at 15 (4-bit) and 255 (u8). **The append rule:** an edited track's keys go after the file's last byte at the next 4, its quantised EX at the next 16; its MOTION_PARAM takes the new `param_size`, `pparam`, `pparamex`; old keys stay as unreferenced bytes; a new constant value is written in place (record + 0x10); a constant track made animated takes the codec of the motion's other tracks of the same usage, or LINEARKEY_16 for a vector and QUATKEY_48 for a rotation, reported; a gap past the field's maximum is split at the interpolated value (lerp, nlerp); a last key past `frame_num − 1` changes `frame_num`, reported.

## Where you work

The motion lane (`D:/ddon-client-explorer-wt/model-vertex-1` by reuse; it sits on the old `motion-gltf-1` branch at 63e5f7d: `git switch -c motion-relayout-1 main` from its root), or a worktree the coordinator names. `CARGO_TARGET_DIR` and scratch as the coordinator names. The explorer's `AGENTS.md` is binding. Never push; never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Gate: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo xtask check`.

## Do

1. **Measure first** (a conformance print): today's `not-applied` count per cause over the table's documents.
2. **The writer** (`crates/ddon-client/src/motion_list/relayout.rs`, new): `MotionList::with_edits(&self, edits) -> Result<Vec<u8>, Error>`; each edit is (motion, track, new keys as frames and values, or a new constant); the append rule; encoding through `codec`/`curve` with the range and bottom fitted as `import.rs` does; a field it cannot hold refused by name. A track of a `D_MOTION` motion is refused by name here (MOTION-RELAYOUT-2).
3. **`motion import`**: route every `not-applied` cause the rule covers to the writer and report `relaid` with what moved; keep `not-applied` for `D_MOTION` (until MOTION-RELAYOUT-2), `D_SEQUENCE`/`D_KEYFRAME` (in no file), sequences and key-frame infos (carried).
4. **The PS4 crossing:** a relaid PC file still crosses through `pc32/motion.rs`; an appended block keeps the PS4 alignment rule, or the crossing refuses it by name; test both.

## The disproof table, as tests (each row checks the written bytes and the decoded values, and reads the file back through `MotionList::read`, sampling every track at every frame: unedited tracks bit for bit, edited within one codec step)

| Row | Canary | Edit | Expected |
|---|---|---|---|
| 1 | Leo `np400000_co.lmt` motion 6 (frame_num 31, 35 tracks: 8 constant, 9 with u8 frames, 1 4-bit track with a 15-frame key) | one key added to a keyed rotation track | applied: the track's MOTION_PARAM and appended keys and EX; every other byte identical; frames sum to 30 |
| 2 | the same motion, its 4-bit track | a key moved so one gap is 20 frames | applied: split 15 + 5 at the nlerp value |
| 3 | `np400000_co.lmt` motion 27 (frame_num 261; a u8 track with a 255-frame key) | a u8 gap made 300 | applied: split 255 + 45 |
| 4a | motion 6, a constant translation track | a new constant | applied in place: 16 bytes at record + 0x10 |
| 4b | motion 6, a constant rotation track | animated (two keys) | applied: type changed, keys and EX appended, codec reported |
| 5 | `EM/EM030105/obj/em/em030105/motion/em030105_co/em030105_co.lmt` motion 5 (shares motion 0's block) | any edit | refused by name (`D_MOTION`, MOTION-RELAYOUT-2) |
| 6 | Leo motion 6 through a document | key times moved on the grid, and one off it | on: applied as row 1; off: refused by name |

Synthetic rows in `crates/ddon-client/tests/motion_relayout.rs` (rstest: zero, one, many keys; each field width at its maximum and one past); the table through `motion import` in `crates/ddon-cli/tests/motion.rs`; game files only in conformance.

## Blender headless check (Leo, receipt only, never a gate)

Export Leo's `np400000_co` (`model export`, `motion export`), edit motion 6 in Blender headless (`C:/Tools/blender-5.3 -b`, a bpy script under scratch: a key on the right forearm's rotation, a spine key moved 3 frames, a constant track changed), `motion import`, export again, compare frames 0, 15, 30 by sampled values; renders to `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/motion-relayout-1/`.

## Files

`crates/ddon-client/src/motion_list/relayout.rs` (new), `motion_list.rs` (module line, `with_edits`), possibly `motion_list/param.rs` (a record writer it lacks, extended not copied); `crates/ddon-cli/src/motion/import.rs` and `motion.rs` (`relaid`); tests above; a conformance row in `crates/ddon-cli/tests/conformance/motion.rs` (every Leo list relaid with no edit gives the original bytes). **Overlap:** RESOLVE-1 (B107, running) touches `crates/ddon-cli/src/model*` and `deps.rs`/`resolve.rs`, not motion files; EVENT-LIST-1 (B2009): none. CAMERA-LIST-1's `camera/*` and `camera_list.rs` share `param.rs`/`curve.rs`: a change there keeps `tests/camera_list.rs` and `tests/camera.rs` green.

## Never

No rewrite of a byte the edit does not name; no key time rounded onto the grid; no guessed width; no `unwrap`; no `#[cfg(test)]` in `src/`; no committed game file; no Python in a gate.

## Done

Rows 1-4b and 6 applied, row 5 refused by name; every Leo list (12) relaid with no edit byte-identical; the PS4 crossing of a relaid file (or its refusal) tested; `cargo xtask check` with `DDON_CLIENT_DIR` green; the handoff with the tip, the Blender comparison and MOTION-RELAYOUT-2's `D_MOTION` rows (5a, 5b of the 2026-12-02 brief) named as left.
