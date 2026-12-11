# plan-NPC-EXPORT-1 (037 B62): handoff

Implementer, 2026-12-04, 06:16Z to 07:50Z by `date -u` (one turn). Lane `D:/ddon-client-explorer-wt/model-vertex-1`, branch `npc-export-1`, tip `d846432` (4 signed commits on main 80b83c7). Nothing pushed.

## Result

- **`npc export <id> [--look N] [--client <dir>] [--strict | --strict-applied] --out <dir>`** works from the client alone. `npc export 5` on `D:/DDON_02030004/nativePC/rom`: exit 0, 44 s warm (2 min 41 s the first, cold run), 11 parts, `completeness 126 resolved, 6 missing (6 run-time only), 10 not applied` (`npc-export-5.log`).
- **Blender 5.3 headless** (`blender_npc.py`, the importer's defaults): exit 0, import `FINISHED`; 43 mesh objects of the 11 parts (body 12, hair 3, beard 1, wear body 2, wear leg 1, armour body 9, arm 5, leg 4, accessory 2, sword 2, shield 2) and 3 `Icosphere` objects the importer adds as bone shapes; one armature of 132 joints (the body's) and one of 2 per weapon, under its attachment; 43 meshes skinned; bounds z from -1.0 to 182.5 (cm) (`blender-import.log`).
- **Render (EEVEE, look 00):** `C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/agent-ad615db87abb05616/target/scratch/npc-export-1/n0005_00-front.png`. Leo is recognisable: blond hair, face, collar, armour, coat, boots; no bare arm, hand, leg or foot shows through. The sword lies level at the hip, its blade out to the figure's left; the shield shows edge-on across the chest (both poses come from the inferred rotation order, below).
- **Each part imports alone:** `model import` of the parts' own folders with their sidecars gives the client's bytes for the arm armour, the body and the sword (3 of 3 tried, `cmp` identical).

## What was built

- `crates/ddon-cli/src/scene.rs`, **the assembler**, no NPC knowledge: a scene of several `.gltf` documents, each part's buffers and images by its folder's path. One part is the skeleton; a joined part's joints are the skeleton's joints of the same number (`extras.no`), refused by name when a joint's matrix differs by more than 1e-3; a joint the skeleton lacks is kept under its parent; an attached part goes under a node of its own below a skeleton joint; a part's undrawn part numbers lose their nodes (their meshes stay for the part's import); `KHR_materials_variants` lists are merged. ENEMY-EXPORT-1 and STAGE-EXPORT-1 call `scene::assemble` with `Placement::{Skeleton, Joined, Free, Attached}`.
- `crates/ddon-cli/src/model/client.rs`: one model of the client exported as `model export --client` does (material at its path, textures through the index, a montage's colour set, an edit's colours), with its marked tree. An edit whose palettes do not read is a not-applied line on the model.
- `crates/ddon-cli/src/npc.rs`, `npc/look.rs`: the command. The ledger (`etc\npc\npc`) by id and sex; the look `n<id>_<look>` (`.ned`, NPC's own archive first) and its `.edt` (else look 00's); items through `etc\itemlist` and `etc\wepResTable` (row of the NPC's sex or sex 0) to the model and montage ids; hair and beard through the unit type's model palettes (beard only for body type 0, `cpCharacterEdit::requestArcLoad`); the parts by `parts_display::display`; weapons at `param\weapon_offset\{primary,secondary}`.
- `ddon-client`: `Edge::{EquipModel, Palette, WeaponOffset, PartsList}`; `PaletteSet::{hair_palette, beard_palette}`.
- `model/edit_colors.rs`: `read_edit` from bytes (the `--edit` path calls it).
- README: the command's row and step 1 of the mod loop.

## Inferred (each printed as an `inferred` line)

1. The body model is `obj\pl\pl000000\model\pl000000_<body type>`.
2. A weapon's offset row is its weapon category; `mRot` is degrees about X, then Y, then Z; the sheathed pose is the first (`mJntNo`, `mRot`, `mOfs`). `mFat` is not applied.
3. A look's `.ned` is the file named `n<id>_<look>`; the `.edt` beside it, else look 00's.

## Not done

- The face shape is a not-applied line on the edit node (its rule, `fedt_jntpreset` and the sliders, was not read: `cpCharacterEdit`'s setup functions are stubs in the recompilation source).
- The makeup model: no path rule was found (no line). Leo's `mMakeup` is 0.
- Units stay centimetres, as `model export` writes them.

## The two cells

- **Character, step 1 (export by the object's name, client alone): works.** One command, completeness line, no path by hand.
- **Character, step 2 (opens in Blender 5.3): limit.** Leo opens as one character on one skeleton, look 00, parts hidden as the game hides them, weapons attached. Left by the table's bar: the face shape (not applied), plan package 4's 12 look lines (`fDetailNormalPower` 10, the eyes' `fAlbedoColor` 2), and the weapons' inferred rotation order.

## Gates (seconds)

| Gate | Result | Seconds |
|---|---|---|
| Rows `cargo test -p ddon-cli --test npc` | 7 of 7 (one part, two parts on one skeleton, a part hidden by a hide word, a weapon attached, a joint off the skeleton, an unknown NPC, a missing part) | 0.06 |
| Mutation: joint tolerance 1e-3 to 1.0 | the joint row fails; restored | one run |
| `xtask check` on 82a2ec9's tree | exit 0; coverage ddon-cli 84.6%, workspace 87.7% (`xtask-check-82a2ec9.log`) | 363 (coverage 348.7, cold) |
| `xtask check` on d846432 (the tip) | exit 0; coverage ddon-cli 84.6%, workspace 87.7% (`xtask-check-d846432.log`) | 401 (coverage 346.5) |
| `npc export 5` | exit 0 | 44 warm, 161 cold |
| Blender import and render | exit 0 | about 60 |
| `conformance` | not run: no conformance row changed | |

`git merge-tree --write-tree main HEAD` gives `38a4cfadb1ba5049737f8da46baf46d49cc719c5` with no conflict (main is still 80b83c7).

## For the coordinator

- The brief's "What is built" names RESOLVE-2's NPC edges as done; B2058 was closed as a duplicate of B62, so they were built here.
- `model export --client` of one part takes 24 s, most of it the index's comparison of each found texture with its other holders (`Mode::Compared`). Proposal, moves no cell: look up with `Mode::Content` in `npc export` and in the per-part export. Filed as deferred.
- BLENDER-LOOP-1's folder `specs/037-client-explorer/research/blender-loop-1/` named by the brief does not exist; the import used the importer's defaults, as the explorer's `tests/model_blender.rs` does.
