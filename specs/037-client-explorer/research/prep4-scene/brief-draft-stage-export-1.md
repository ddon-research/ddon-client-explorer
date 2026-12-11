Slots: none.

# Brief: plan-STAGE-EXPORT-1: `stage export <number>`: a stage as one glTF scene with its layers and its completeness report (037 B81)

Ready when STAGE-RESOLVE-1, COLLISION-GLTF-1 (export half), NAV-READ-1, MODEL-IBM-1 and SCENE-EVIDENCE-1 are done.

Role: implementer, plan-STAGE-EXPORT-1. Time box: 3.5 hours. At 3.25 hours, commit and end with a handoff.

IDA: none.

Usage: the user, 2026-12-02: a stage a modder opens in Blender: terrain and scenery placed, collision as its own layer, zones and navigation as data, lights and sky where the files hold them; scope: a scene export places the stage's own models, layouts and collision (an NPC export never merges scenes; the NPC records here are marks). The bar is the hand-made `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/scene-st0200/` (SCENE-EXPORT-RESEARCH-1 §2): 169 models (86 scenery, 83 objects), 434 placements of 80 object models as linked copies, 342 distinct images after removing 2,191 duplicates, a 582 MB `.glb` from 5.1 GB of per-model exports, median ground distance 0.082 m under 388 placed objects, placement error 0 on 3 sampled records, and two faults: the 2 skinned objects (`om502620`, `om522120`) exploded to 28 km through the old inverse bind matrices, and backdrops up to 10 km were left in (measured: scene research §2).

## Where you work

The core lane or a new worktree as the coordinator places it, `git switch -c stage-export-1 main`; target under `C:/ddon-dwarf-reconstructor-rust/target/explorer/<worktree>`. Scratch under `C:/ddon-dwarf-reconstructor-rust/target/scratch/stage-export-1/`. The explorer's `AGENTS.md` is binding (each rule from data, never a name or a size; tests drive public entries with a fake client folder; no Python). The command composes what `model export` and `collision export` build per model in-process; it does not call the CLI. Gate: `cargo xtask check`, then conformance: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked -p ddon-cli --test conformance -- --nocapture 2>&1 | rg '^conformance:'`.

## Do

1. **Measure first** from STAGE-RESOLVE-1's tree for stage 200: nodes per layer, distinct images by content hash, models and placements.
2. **`stage export <number> --out <scene.glb|.gltf> [--layers scenery,objects,collision,navigation,lights,zones,npc-marks] [--strict] [--strict-applied]`** (`crates/ddon-cli/src/stage/` modules by concept: scene, layers, images):
   - a root `st<NNNN>` scaled 0.01 to metres; each layer a child node named for it;
   - **scenery:** each `mpModel` of the model scheduler at identity (vertices in stage space). Shadow-only primitives are left out by MODEL-IBM-1's rule (a `draw_mode` without `nDraw::MODE_DEFAULT`), so the 9 `lb000_00_shadowNN` units carry no node; backdrops and water by SCENE-EVIDENCE-1's data rule (their own layer, or scenery);
   - **objects:** one glTF mesh per model, one node per layout record using it, its transform the record's position, angle (in SCENE-EVIDENCE-1's order) and scale, `extras.ddon = { file, id, kind, unit }` for STAGE-IMPORT-1; each object's `mrObjCollision` placed with it in the collision layer;
   - **collision:** the stage's `_h`/`_e` meshes (named by SCENE-EVIDENCE-1's use) from COLLISION-GLTF-1's builder;
   - **navigation:** NAV-READ-1's polygons, node attributes in extras;
   - **lights:** point and spot units as `KHR_lights_punctual`, their game values in extras; the colour scale `NotApplied` unless SCENE-EVIDENCE-1 found a mapping;
   - **zones:** each rZone shape as an empty with its kind and extents in extras;
   - **NPC marks:** an empty per `cSetInfoNpc` record (the model is NPC-EXPORT-1's: `NotApplied("npc")`);
   - images written once by content hash; never a lighting rig, sky render or a scene the files do not hold.
3. **Completeness:** RESOLVE-1's lines and the sidecar tree; `NotApplied` at least for layout conditions, light units' colour scale, sky, weather and fog, grass, occluders, and each class still without a reader.
4. **Data checks reported as warnings:** a placed object whose model bounds after its transform lie outside the collision's box by more than its own size (catches a skin or rotation fault); a layout unit without an rOmParam record.
5. **Tests** (`crates/ddon-cli/tests/stage_export.rs`, a fake folder): one scenery model, one object placed twice (one mesh, two nodes), a rotated record, an NPC mark, a light, a missing model (`--strict` fails), a shadow-only primitive (no node).

## Files

New `crates/ddon-cli/src/stage/{scene,layers,images}.rs` (beside STAGE-RESOLVE-1's `stage.rs`, which gains the `export` subcommand), new `crates/ddon-cli/tests/stage_export.rs`, a conformance module `crates/ddon-cli/tests/conformance/stage_export.rs` and its `families!` line, the README row.

## Done

Checked in Rust in the conformance test on stage 200 (Blender only a preview):
- 434 object placements and 80 object meshes (one mesh per model); at most 342 distinct images, each written once; the file smaller than the sample's 582 MB (measured: scene research §2);
- placement error 0 on `om502620` p01#0 (yaw 0.4745), `om508133` s03#6 (3.0929), `om502610` s12#0 (0) (measured: scene research §2), and the angle order SCENE-EVIDENCE-1 proved on one record with a non-zero x or z angle;
- median distance from each placed object's origin down to the collision layer ≤ 0.1 m (the sample: 0.082 m), computed in Rust by ray against the collision triangles;
- no object outside the collision's box beyond step 4's tolerance: `om502620` and `om522120` stay within the city;
- the document valid through the `gltf` crate; the completeness lines only of step 3's classes;
- a Blender preview (`research/scripts/scene-export-research-1/render_scene.py`) for the receipt; the Khronos validator if installed, never a gate;
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.

## Rules from SCENE-EVIDENCE-1 (added by the coordinator, 2026-12-02)

From `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scene-evidence-1/evidence.md` ("Rules for STAGE-EXPORT-1" 1-8, each with its function and instruction addresses), replacing the drafts' guesses:
1. **Rotation:** `cSetInfoCoord::mAngle` (radians) applies Z, then X, then Y: column form `R = Ry(y) Rx(x) Rz(z)`, quaternion `qy * qx * qz` (`cLayoutSetOm::createUnitOm` 0x2d7580; `uCoord`'s default `mOrder = 4`, ORDER_ZXY); 200 of 200 random angles match only this order. Blender's mode is `ZXY`.
2. **NPC marks:** yaw only (`angle.y`).
3. **Group offset:** when the record's group parameter has `mDataCommon & 0x10000000`, add `mPartsOffset` (from `.gpl`, B95) to the position; until `.gpl` is read, mark such placements partial.
4. **Water:** `uSkyWaterModel` units (DTI 0x5fbf562b) go to a `water` layer by class; every `uScrBaseModel`, `md05` included, stays scenery (no data field marks a backdrop).
5. **Shadow proxies:** `uScrBaseModel` units whose `mDrawMode` lacks bit 2 (8200 here) are non-drawn proxies, not a name rule.
6. **Lights:** keep `mColor`/`mLightColor`/`mNightColor`, `mStart`, `mEnd`, `mCone`, `mSpread`, `mFalloff` and the blink, time and night parameters unchanged in extras; glTF `range = mEnd / 100` m; spot `outerConeAngle = mCone/2`, `innerConeAngle = (mCone - mSpread)/2` (degrees to radians, clamped); any glTF `intensity` is a display choice, labelled; Blink and DayNight lights use `mLightColor`.
7. **Collision names:** `_e` meshes are the effect collision (type 2: projectiles, aiming, effects, surface material), `_h` the scroll collision (type 1: movement, camera).
8. **Object archives:** tag = `jamcrc("om%06d")`, file `ala/<tag & 0x7f as 2 hex digits>.ala`, the tag's entry's path names the archive; then the resource by `mrModel` inside it; never `mArcTagID` (0 in all 1,943 records), never an archive name built from the om id (17 ids live under `armor\`).
