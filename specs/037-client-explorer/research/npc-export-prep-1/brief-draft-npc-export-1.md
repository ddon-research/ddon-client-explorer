Slots: none.

# Brief: plan-NPC-EXPORT-1: `npc export <n>`: an NPC as one glTF on one rig, with no script (037 B62)

NOT READY: this brief waits on MODEL-IBM-1, RESOLVE-1, ITEMLIST-1, EDIT-DATA-1 and PARTS-DISPLAY-1, and on the user's decisions D1-D3 (NPC-EXPORT-PREP-1's report §7).

Role: implementer, plan-NPC-EXPORT-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: the user, 2026-12-02: "I hope in the future when we have the model export feature complete we don't have to create any ad-hoc scripts to discover dependency trees. I would expect that to be a built in behavior and warnings about exporting unclean/incomplete model requests."

## Where you work

The kept explorer worktree `D:/ddon-client-explorer-wt/core-1`, on a new branch `npc-export-1` from main. Use CRATES-1's target rule. Scratch goes under `C:/ddon-dwarf-reconstructor-rust/target/scratch/npc-export-1/`. The explorer's `AGENTS.md` is binding, and its gate is `cargo xtask check` plus conformance (release build). Tests drive public entries with a fake client folder. Never push; never write into the client folders.

## Do

1. **Measure first:** run `npc export` with the resolver's report alone (no merge) over every NPC number that has a `.ned`. Count the NPCs whose every slot resolves, and each missing class.
2. **`npc export <n> [--variant NN] [--client <rom>] [--weapons sheathed|held] --out <.gltf|.glb> [--strict]`.** The command:
   - reads the `.ned` (by variant) and the `.edt` (`_00`);
   - picks the body by `mBodyType` (EDIT-DATA-1's histogram and the code PARTS-DISPLAY-1 (a) names);
   - resolves each slot as item → `ItemList::equipment`, then the weapon table row by `(Mtag, Sex)`, then the model and montage ids, then the index;
   - resolves hair and beard as the palette row, then its id.
3. **One rig:** the body's.
   - Each part's skin is rebound onto the body's joints by MT joint number. Every part joint's matrix must equal the body's within 1e-3, or the export refuses by name.
   - Keep LOD0 by removing every primitive whose `lod` lacks bit 0 from the meshes, not only from the scene.
   - The visible parts come from PARTS-DISPLAY-1's `display`.
   - Weapons attach as child nodes of their joint, with `rWeaponOffset`'s rotation and offset for the pose `--weapons` names (default sheathed, decision D1).
   - The root node scales by 0.01, to metres.
4. **The report:**
   - `NotApplied` nodes for each palette tint (`edt_color_def` row), the face presets (`fedt_jntpreset`), the 63 `cEditValue` sliders and the items' `ColorNo`;
   - `RunTimeOnly` for render-target textures;
   - `--strict` as RESOLVE-1 defines it.

   The sidecar `<name>.ddon-npc.json` holds the tree and the choices made: body, montage ids, pose.
5. **Tests:** a fake folder with a synthetic body, an armour with two montages, a weapon and the lists. One rstest row each for:
   - the variant;
   - a hidden region;
   - a joint mismatch, refused;
   - a missing item;
   - `--strict`.

## Files

New `crates/ddon-cli/src/npc.rs` (and `npc/`), `crates/ddon-cli/src/lib.rs` (the subcommand), new `crates/ddon-cli/tests/npc.rs`, a new `crates/ddon-cli/tests/conformance/npc.rs`, and the README's command row.

## Done

- n0005 (both variants) and n1013 export with no script.
- Each has the Khronos validator clean.
- Each passes `C:/Tools/blender-5.3/blender.exe -b --factory-startup --python specs/037-client-explorer/research/scripts/npc-sample-1/blender_probe.py -- <gltf>`, with mesh bounds inside the bone heads' extent and a height of 1.5 to 2.1 m.
- Each reports only the not-applied classes named in step 4.
- Step 1's counts.
- `cargo xtask check` green, and the handoff.
