# plan-STAGE-EXPORT-1 (037 B81): handoff

Implementer, 2026-12-04, 14:58 to about 16:35 (WEST, by `date`).
- Lane: `D:/ddon-client-explorer-wt/model-vertex-1`, branch `stage-export-1`.
- Commits: `a81dc77` (the feature) and `bfff996` (main 3950fb3 merged in, no conflict). Both are signed. Nothing was pushed.
- Build target: `target/explorer-target` in this agent worktree. It is ENEMY-EXPORT-1's kept target, moved here (`mv`) rather than built again.

## Measure first: `stage deps 200` on explorer main 069fe2c

`3740 resolved, 1 missing (1 run-time only), 53 not applied` (`scripts/out/stage-deps-200-main.txt`).
- **The 1 missing:** `scr\sky\DDCube4_CM.rtex`, a render target (permanent).
- **The 53 not applied:** all are NPC records (`npc`).
- The report's 37 no-reader lines (`.swm`, `.dwm`, `.grs`) are gone.

The cold run took 493 s, on a cold page cache with other agents' work running beside it. The export below reads the same tree warm in 40 s.

## Result: `stage export 200 --out <dir>`

**The run:** exit 0 in 40 s (release build, warm cache). Output is in `scripts/out/stage-export-200.txt`; the scene is `<out>/st0200.gltf` (41 MiB), and the whole export is 5.1 GiB.

**The layers:**

| Layer | Files | Places |
|---|---|---|
| scenery | 86 | 86 |
| objects | 83 | 434 |
| object collision | 17 | 215 |
| scroll collision | 2 | 2 |
| effect collision | 2 | 2 |

- **Each file once:** each distinct model is written once, into a folder named by its path in the archives, as `model export --client` writes it with its sidecar. The scene draws it at each place. The same holds for each collision file.
- **Objects:** each placement is the record's `T(mPosition) · Ry · Rx · Rz · S(mScale)`, Z applied first (SCENE-EVIDENCE-1 rule 1). Each instance node is named for the record's `mName` and carries `extras {file, id, unit}`.
- **Layers in Blender:** each layer is a glTF scene of its own, under a root `st0200 <layer>` scaled from centimetres to metres. Blender 5.3 imports each glTF scene as a collection.
- **The completeness line:** `3522 resolved, 1 missing (1 run-time only), 271 not applied`.

**The not-applied lines by cause (271).** Each is on the node the scene does not draw.

| Count | Cause |
|---|---|
| 215 | `stage export does not place it`, of which:<br>- 93 object `mrCollision[..]`;<br>- 30 `mrSwingModel`, 26 `mrEffectProvider`, 20 `mrSoundRequest`, 7 `mrBrRigidBody`, 7 `mrBrModel`, 4 `mrSoftBody`, 2 `mrSoundMotionSe`, 2 `mrMotionList`, 1 `mrRigidBody`, 1 `mrCaught`;<br>- the stage info's members with no layer: zones 8, weather 3, navigation mesh, occluder, start positions, sound area, location, effect provider, `camera evt`;<br>- scheduler units that are not models: `mpGrass` 3, `mpEnvCubeTexture` 1 |
| 53 | `npc`: NPC records, placed and not followed, as `stage deps` marks them |
| 6 | the model export's own: `FBumpDetailNormalMap`, the detail normal map read at the secondary UV, not baked (sea and lake materials) |

- **No placement is dropped:** stage 200 has no `not placed` line, so every record's model and every scheduler unit's model is found.
- **The rows cover the other causes:** a missing model or a record with no object record gives `unit <name>: not placed: <file> is missing` or `record <id>: not placed: …` on the placing node.

## Blender 5.3 (headless, `scripts/blender_stage.py`)

**The import:** exit 0, `{'FINISHED'}`, no error. The import took 169 s and the whole run 206 s with two EEVEE renders. Output is in `scripts/out/blender-import.txt`.

**The counts Blender reports:**
- 7,263 objects: 6,085 meshes, 1,172 empties (the instance and layer nodes, and the object collision shapes) and 6 armatures.
- 5,092 mesh datablocks, 193 of them drawn by more than one object (the instances).
- 1,949 materials and 2,606 images.

**The collision layers are collections:** `scroll collision` (219 objects), `effect collision` (366) and `object collision` (646 empties). The other collections are `scenery` (4,323) and `objects` (1,703). Blender also adds its own `glTF_not_exported` (6 meshes no node draws).

**Ground check:** each placed object's origin was cast down against the scroll collision. Of 428 places, 383 have ground below them.
- The median gap is **0.004 m**; the hand-made sample's was 0.082 m.
- 201 places lie within 0.1 m of the ground and 99 lie further than 1 m from it: wall and roof objects, and lamps.
- Bounds of the objects layer: x −144 to 93 m, y −225 to 161 m, z 99 to 209 m. The scenery reaches ±5 km through the sea backdrop, which SCENE-EVIDENCE-1 rule 4 keeps in scenery.

**The renders (EEVEE, collision collections hidden):**
- `C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/agent-a2a678aa97a4d880e/target/scratch/stage-export-1/renders/st0200-top.png`: orthographic from above, framed on the objects layer. The temple's cross plan, the round towers, the bridge west over the sea and the town's roofs to the south all sit on the cliff.
- `…/renders/st0200-ground.png`: 1.7 m above the scroll collision at the placed objects' median place, looking east. It shows the temple facade with its spires, the double stair and the round tower, with the rocks and trees behind.

## What was built

**`ddon-cli`:**
- **`stage/export.rs` (new):** the command. It reuses `stage deps`'s tree through `stage::resolve`, which `deps` now uses too, and its output is unchanged. It gathers the plan from the tree and marks what is not placed. Then it exports each file in parallel (rayon, already a dependency) through `model::client::export` and `collision::export`, and assembles the scene.
- **`scene.rs` with `scene/placed.rs` (new):**
  - `Placement::Placed { layer, instances }` and `assemble_in(parts, pose, frame)`, with the `Instance` and `Frame` types.
  - The first instance takes the part's nodes. Each further instance takes a copy of the nodes over the same meshes, with copied skins.
  - Each layer is a glTF scene of its own.
  - `npc export` and `enemy export` take `assemble` unchanged.
- **Shared rather than copied:**
  - `read_model` moved from `enemy.rs` to `model/client.rs`;
  - `rLayout`'s `Info::om()` moved from `deps/stage.rs` into `ddon-client`'s `stage_layout.rs`, and the dependency walk uses it.
- **README:** the command's row.

**Tests:**
- `tests/stage_export.rs`, 7 rows over a fake client:
  - a record's place is its instance's matrix: turned about y, and z then x, which tells ZXY from XYZ;
  - one model placed twice is written once and drawn over the same meshes twice;
  - each layer is a scene, in metres, without and with a scroll mesh, and the collision mesh draws;
  - a missing scenery model and a record of no unit are each named in a not-applied line, before the completeness line.
- **`stage deps` unchanged:** `tests/stage_deps.rs`'s node-for-node tree passes on the shared fixture `tests/stage_client/mod.rs`, which now adds the two places and an optional scroll mesh.
- `tests/collision.rs` takes its `.sbc` builder from `tests/collision_fixture/mod.rs`.
- **No mutation check:** the package adds no new fail-closed condition.

## The mod route

Before: 15 of 24 (explorer main 3950fb3, after SKINNED-BOUNDS-1). The brief's 13 was at 069fe2c.
- **Stage, step 1 (export by the stage number, client alone): works.** It is one command by the number, ending in the completeness line with not-applied lines by cause.
- **Stage, step 2 (opens in Blender): works.** The import has no error, the collision layers are collections, the placements land on the ground (median 0.004 m), and the renders are recognisable.
- After: **17 of 24.**

## Gates (seconds)

| Gate | Result | Seconds |
|---|---|---|
| Rows: `stage_export` 7, `stage_deps` 5, `collision` 19, `npc` 14, `enemy` 6; `ddon-client` all | all pass | under 1 each (run) |
| clippy `-p ddon-cli -p ddon-client --all-targets -D warnings` | clean | |
| `xtask conformance stage stage_deps` (`DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`) | 14 pass, 3 ignored (milestone) | 281 in all; the rows 23 s, xtask's count 51 s, the rest the debug build |
| `stage deps 200` (main) | as above | 493 cold |
| `stage export 200` | exit 0 | 40 (after a 702 s release build) |
| Blender import and 2 renders | exit 0 | 206 (import 169) |
| Explorer `xtask check` on bfff996 | exit 0; coverage ddon-cli 84.4%, ddon-client 91.0%, workspace 88.0% (`scripts/out/xtask-check.txt`) | 670 (lint 74, coverage 355) |

`git merge-tree --write-tree main HEAD` in the lane gives `997db0b037f91556c3203ff4d29e0059a3d0709f`, with no conflict (main 3950fb3).

## For the coordinator

- **Disk:** C fell to 88 GB free during the package (106 at its start). I sent you a message then and started no new disk work.
- **Leftovers to clear:**
  - `target/scratch/stage-export-1/` in this worktree: `export-a/` (5.1 GiB), the renders, the Blender probes and the base binary `main-explorer.exe`;
  - the build target `target/explorer-target`.
- **Open, not in this brief (each moves stage steps 3 to 6 or the look, none moves steps 1 to 2):**
  - The group offset (SCENE-EVIDENCE-1 rule 3): `mPartsOffset` when the group parameter's `mDataCommon & 0x10000000`. The scene does not apply it, and no line marks such placements. With the median gap at 0.004 m, few if any stage 200 records seem affected, but this was not measured.
  - Shadow proxies (rule 5, `mDrawMode` without bit 2) and the `water` layer (rule 4) need the scheduler unit's class and tracks. Both are drawn in scenery now.
  - Lights, zones, the navigation mesh and NPC marks as layers (the draft brief's items). They are marked `stage export does not place it`.
  - Images are written per model (5.1 GiB). Writing each distinct image once by content would shrink the export.
- **No `receipt` ledger:** the gates are the explorer lane's, listed above, as in ENEMY-EXPORT-1's handoff.
