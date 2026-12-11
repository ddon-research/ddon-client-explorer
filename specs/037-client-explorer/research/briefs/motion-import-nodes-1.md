Slots: none.

# Brief: plan-MOTION-IMPORT-NODES-1: a motion edited in Blender imports whole (037 B2075)

Role: implementer, plan-MOTION-IMPORT-NODES-1. Backlog B2075 (037). Size M. Time box: 2.5 hours. At 2.25 hours, commit and end with a handoff.

IDA: none.

Usage: the user's order for the explorer is Leo first, then scenes, motions and enemies. MOTION-RELAYOUT-1 (merged, explorer main 7332310) writes an edited motion back when its layout changes, but its Blender check needed a hand-written script, and one of three edits did not apply. This package makes a Blender round trip of a motion work with the exporter and importer alone.

Read first, whole: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/motion-relayout-1/handoff.md` (what the writer does, the Blender check, "Left").

## Where you work

The explorer is its own repository. Your code lane is `D:/ddon-client-explorer-wt/stage-readers-1` (idle, its target warm): `git -C D:/ddon-client-explorer-wt/stage-readers-1 switch -c motion-import-nodes-1 main` (main is 7d65663 or later), and build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/stage-readers-1`. Scratch goes under your agent worktree's `target/scratch/motion-import-nodes-1/`. The explorer's `AGENTS.md` binds you: comments describe the code as it is, with no reference to the reconstructor; development tooling stays out of the product crates; tests drive public entries.

## Do

1. **Measure first.** Rebuild the handoff's check: Leo's `np400000_co` motion 6 on his body (`pl000000_00`), exported, edited in Blender 5.3 headless at 30 fps with the handoff's three edits (joint 10's rotation turned 20 degrees at frame 12; joint 3's key at frame 10 moved to 13; joint 153's constant rotation turned 15 degrees about z), exported by Blender, and imported with **no remapping script**. The first agent's scripts were scratch and are gone; write them again and commit them under `specs/037-client-explorer/research/motion-import-nodes-1/scripts/` on your agent worktree's branch, so the next package has them. Record what the import does today: which tracks apply, which are not applied and why, per cause.
2. **Channels by node name.** `motion import` maps a document's channels to joints by node index; Blender's export reorders the 152 nodes (index 0 becomes `joint_4`). Match by node name, as the exporter wrote it, and refuse by name what cannot be matched (a node the motion has no joint for, two nodes with one name, a renamed node). An untouched export still imports as before.
3. **A limb together.** The end joint's model-space target tracks (13 and 14 in the check) were relaid while the parent's rotation edit was not applied, which left the limb 19.6 degrees off at frame 12. The import applies a limb's tracks together or refuses them together, naming the limb and the track that held it back.
4. **The rotation step check.** The forearm's QUATKEY_40 edit was refused at 1.1 steps on one component once nlerp normalises, even with a key at every frame. Find which is true and build that one: the check should compare after normalisation (the tolerance counts what the game's own interpolation does), or the encoder should pick, for each key, the quantised value nearest after normalising. Say which, with the numbers for the forearm's keys. The check stays fail-closed: a planted key two steps off is still refused.
5. **The check again,** with the importer alone: the three edits import, and the re-export of the imported list matches the edited document within the codec's step at every edited frame (the handoff's `compare.py` numbers were 0.0003 to 0.034 degrees for the spine and 0.0000 for the constant). At 24 fps every key is off the 1/30 s grid and is still refused by name. Render original, edited and relaid at frames 0, 12, 15 and 30 with EEVEE into `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/motion-import-nodes-1/`, look at each PNG yourself, and say what it shows.

## Tests

rstest tables through public entries, in the existing motion import and relayout test files: node order (same, reversed, shuffled; a missing node, a duplicate name, an extra node); a limb with the parent applied and refused; the rotation rows (within a step after normalising, two steps off). The conformance row on game files prints the per-cause counts of step 1 before and after.

## Files

`crates/ddon-cli/src/motion/import.rs` and its siblings under `motion/`, `crates/ddon-client/src/motion_list/relayout.rs`, their tests, `crates/ddon-cli/tests/conformance/motion_relayout.rs`. Running beside you:
- SHADER-PICK-2a (core-1; `shader_package/key.rs`);
- STAGE-RESOLVE-1 (font-read-1; `deps/stage.rs`, `stage.rs`; it changes shared `pub` items in `deps.rs` and `model/lookup.rs`);
- EDIT-COLOR-APPLY-2 (nav-read-1; the model materials and character edit code).

Leave `D_MOTION` sharers and the camera's curves alone: they are MOTION-RELAYOUT-2 (B2076).

## Gates

Before the gate, merge `main` as it then stands and run `cargo xtask schemas` (never merge a schema file by hand). Then, with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`: `cargo xtask lint`, `cargo xtask deny`, the debug suites of ddon-client and ddon-cli, and in release the conformance families `motion`, `camera`, `model_gltf`, the unread ratchet (`the_classes_with_files_and_no_reader_only_fall`) and the loose-file test (`every_loose_file_of_a_known_class_round_trips`). The full conformance (about 60 minutes) is not yours: it runs on main at a milestone (B2079).

Commits signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand. Never commit game data: glTF and PNG files stay under `target/`. C has about 130 GB free and new builds stop under 75 GB: build only what the steps need. The machine may restart at any time: commit after each step and keep the handoff current.

## Done

- step 1's per-cause table before and after;
- the three edits imported with no script, with the comparison numbers;
- the rows of Tests;
- the gates' results, each with the tree it ran on;
- the tip, with its `git merge-tree --write-tree main HEAD`;
- the PNGs and what each shows;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/motion-import-nodes-1/handoff.md` (if the write is refused, commit it on your agent worktree's branch and name the commit).
