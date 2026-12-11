Slots: none.

# Brief: plan-STAGE-EXPORT-1: `stage export <number>`: a stage as one glTF scene with its layers, and the completeness report (037 B64)

Role: implementer, plan-STAGE-EXPORT-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: the user, 2026-12-02, asked for a stage a modder opens in Blender: terrain and scenery placed, collision as its own layer, zones and navigation as data, lights and sky where the files hold them. SCENE-EXPORT-RESEARCH-1 assembled stage 200 by script, and its report (§2) lists what a correct export must do differently from that trial:
- the trial wrote 2,533 images for 342 distinct ones. 5.1 GB of per-model PNGs became a 584 MB scene only after deduplication;
- the trial copied each mesh per placement. 434 placements share 80 models;
- the trial left the backdrops in: `lb000_00_md05` spans 3.6 km, and the water planes `lb000_00_w00`/`w01` span 2.7 km and 10 km. The city's collision spans 340 m;
- the shadow proxies (`lb000_00_shadow00`-`08`) are scheduler units like the scenery and must be kept out;
- the two skinned objects explode through B63's inverse bind matrices.

## Where you work

The core lane, after STAGE-RESOLVE-1, MODEL-IBM-1 (P1) and the export half of COLLISION-GLTF-1, on a new branch `stage-export-1` from `main`. Scratch goes under `C:/ddon-dwarf-reconstructor-rust/target/scratch/stage-export-1/`. The explorer's `AGENTS.md` and gate apply. The command composes what `model export` and `collision export` build per model; it does not call the CLI.

## Do

1. **Measure first**, from STAGE-RESOLVE-1's tree for st0200:
   - the nodes per layer;
   - the distinct images by content hash;
   - the model and placement counts.
2. **`stage export <number> --out <scene.glb|.gltf> [--layers scenery,objects,collision,navigation,lights,zones,npc-marks]`**:
   - a root node `st<NNNN>` with scale 0.01 to metres. Each layer is a child node named for it;
   - **scenery:** each `mpModel` of the model scheduler, at identity (the vertices are in stage space). A unit whose model is the shadow proxy goes to a hidden `shadow_proxies` node. Name that rule after MODEL-IBM-1's M5: the data field that marks a proxy, never the file name;
   - **objects:** one glTF mesh per model, and one node per layout record that references it. The node's transform is the record's position, angle and scale, and its `extras.ddon` is `{file, id, kind, unit}`, which STAGE-IMPORT-1 reads back. The Euler order of `angle` must be proven before it is fixed (see "Least sure" in the research report). Until then it is XYZ, and NotApplied lists it;
   - **collision:** the stage's `_h`/`_e` meshes, plus each object's own `mrObjCollision` placed with its object;
   - **navigation:** the polygons, with each node's attributes as extras;
   - **lights:** the light scheduler's point and spot lights as `KHR_lights_punctual`, with the game's colour scale reported as NotApplied (it has no photometric unit);
   - **zones:** each rZone shape as an empty with its kind and extents in extras (the shapes are in `stage-zones-and-navigation.md`);
   - **NPC marks:** an empty per `cSetInfoNpc` record (the models are NPC-EXPORT-1's);
   - images written once, by content hash.
3. **Completeness:** RESOLVE-1's stderr lines and sidecar tree. The research's NotApplied list is the minimum:
   - layout conditions;
   - the angle order;
   - light units;
   - the sky, weather and fog (`rSky`, `rWeatherStageInfo` have no reader);
   - grass (`rGrass`);
   - occluders.

## Files

A new `crates/ddon-cli/src/stage.rs` (and `stage/` modules by concept: scene, layers, images), the CLI registry line, `tests/stage.rs`, the README row.

## Done

- `stage export 200` passes the Khronos validator, with one image per distinct texture.
- Blender headless imports it, using the research's `render_scene.py` (`scripts/scene-export-research-1/`):
  - the ground median under placed objects stays at or under 0.1 m (the trial measured 0.082 m);
  - the five placement checks show a position error of 0;
  - the top-down collision and navigation renders match the trial's.
- The completeness lines name only the NotApplied classes above.
- `cargo xtask check` is green, and the handoff is written.
