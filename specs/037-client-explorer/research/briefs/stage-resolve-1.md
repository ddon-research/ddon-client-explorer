Slots: none.

# Brief: plan-STAGE-RESOLVE-1: a stage's whole dependency tree on RESOLVE-1's resolver: `stage deps <number>` (037 B80)

Role: implementer, plan-STAGE-RESOLVE-1. Backlog B80 (037). Size M-L. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: the user, 2026-12-02: "no ad-hoc scripts to discover dependency trees … warnings about exporting unclean/incomplete model requests". SCENE-EXPORT-RESEARCH-1 traced stage 200 with five Python scripts (`research/scene-export-research-1/report.md` §1); this package makes the trace the explorer's own. It adds edges to B107 RESOLVE-1's resolver and no second resolver: `ResourceKey::Path { path, type_id }` or `ResourceKey::Id(type_id << 32 | jamcrc(path))`, `Node { key, edge, status, children }`, `Status` Resolved / Missing (RunTimeOnly, Absent, Unreadable) / NotApplied, the completeness lines, `--strict` and `--strict-applied` (B62 ruling D3).

## Where you work

**After B107 RESOLVE-1 (core lane, after TEXTURE-RESOLVE-1) and STAGE-READERS-1 have merged; NAV-READ-1 before it or its edge stays `Unreadable` with the reason.** The core lane worktree `D:/ddon-client-explorer-wt/core-1`, `git switch -c stage-resolve-1 main` from its root, its target rule; or a new worktree if the core lane is busy with NPC-EXPORT-1 (the two touch disjoint files apart from `deps.rs`'s `Edge` enum: see the report's coupling). Scratch under `C:/ddon-dwarf-reconstructor-rust/target/scratch/stage-resolve-1/`. The explorer's `AGENTS.md` is binding: `references()` stays pure over bytes in `ddon_client::deps`; only `ddon_client_fs::resolve` reads the index. Gate: `cargo xtask check`, then conformance: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked -p ddon-cli --test conformance -- --nocapture 2>&1 | rg '^conformance:'`.

## Do

1. **Measure first** over all 293 `.sti`: each stage's nodes per edge and per status, through the index alone.
2. **The edges** (`crates/ddon-client/src/deps/stage.rs`, each from the field that makes it):
   - from rStageInfo (STAGE-READERS-1's typed references): `Scheduler { role }` (model, filter, light, effect, lantern), `Collision { scr | eff, i }`, `NaviMesh`, `Occluder`, `StartPos`, `Zone { role, i }`, `Weather { role }`, `EffectProvider`, `Location`, `SoundArea`, `Camera { fld | evt }`;
   - from rScheduler (STAGE-READERS-1's `units()`): `SchedulerUnit { name, prop }` for every resource-typed value (`mpModel`, `mpGrass`, `mpEnvCubeTexture`);
   - from the layouts: `LayoutFile { split, kind, group }`, the entries of `stage/stNNNN/lot/*.arc` from the index (not a name rule), then `LayoutUnit { file, id }` → the rOmParam record by unit id → `OmModel`, `OmCollision` and the other resource ids;
   - from rModel: RESOLVE-1's Material and Texture edges.
3. **Statuses (stage 200's cases):** a unit whose `mrModel` is 0 has no model edge and is not Missing (5 of 88 units: `om511150`, `om511158`, `om522570`, `om522590` collision-only, `om511151` neither; 161 records; measured: scene research §1); a unit with no rOmParam record is `Missing(Absent)`; an NPC record (`cSetInfoNpc`) is `NotApplied("npc")`, NPC-EXPORT-1's; layout conditions (quest flags, rLayoutGroupParamList groups) are `NotApplied` until LAYOUT-GROUP-1 (B95) lands, then their group node is Resolved and the condition stays NotApplied; a class with no reader (rGrass, rSky, rWeatherStageInfo, rOccluder, rLocationData, rSoundAreaInfo until their PREP4-READERS packages land) is `Resolved` as a file with its content `NotApplied("no reader")`.
4. **`stage deps <number> [--json]`** (new `crates/ddon-cli/src/stage.rs` with its `deps` subcommand): the stage by rStageList number, its name from `ui/00_message/common/stage_list.gmd`; the tree and the completeness lines.
5. **Tests** (`crates/ddon-cli/tests/stage_deps.rs`, a fake folder): one stage info; a scheduler naming two models, one absent; a layout with an object whose rOmParam names a model, one whose `mrModel` is 0, a unit with no record, an NPC; checked node for node.

## Files

New `crates/ddon-client/src/deps/stage.rs` (and `deps.rs`'s `Edge` variants and `mod` line), `crates/ddon-client-fs/src/resolve.rs` (only if the walk needs a stage entry point), new `crates/ddon-cli/src/stage.rs`, `crates/ddon-cli/src/lib.rs` (the subcommand), new `crates/ddon-cli/tests/stage_deps.rs`, a conformance module `crates/ddon-cli/tests/conformance/stage_deps.rs` and its `families!` line, the README row.

## Done

- Step 1's counts over 293 stages, no `Unreadable` left unexplained.
- **`stage deps 200` in the conformance test:** the 86 scenery models, the 83 object models and the 4 stage collision meshes Resolved; the 5 model-less units without a model edge; the 53 NPC records NotApplied; `scr\sky\DDCube4_CM` (named by `lb000_00_w03.mrl`) `RunTimeOnly` by its holder's type id, or `Absent` with the routes tried (measured: scene research §1).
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


## Coordinator, 2026-12-03 (start), read first; it replaces the draft where they differ

- **Every dependency has merged:**
  - RESOLVE-1 (B107) as 638d295; its handoff is `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/resolve-1/handoff.md`;
  - STAGE-READERS-1, NAV-READ-1 (b0574ff) and LAYOUT-GROUP-1 (B95, 7c164e7);
  - EVENT-LIST-1 (a07e8cc);
  - SCENERY-READ-1 (23a68b7): rSky, rStarCatalog and rCnsTinyChain are read, so the sky and stars are Resolved, not `Resolved` without a reader;
  - COLLISION-GLTF-1 (9ac99eb): `collision export` and the shared glTF builder.

  Explorer main is 9ac99eb or later.
- **RESOLVE-1's API as merged differs from the draft's names:**
  - `ddon_client::deps` has the keys `Path`, `Id` and `File`, the edges `Material`, `Effect`, `Montage` and `Texture { slot }`, and `references()`, pure over bytes;
  - `ddon_client_fs::Resolver` (`resolve.rs`) walks to a sorted `Node` tree with `Status` and `Completeness`, and reports a cycle as `cycle`;
  - `ArchiveIndex::find_file` places an extracted file.

  Use these, extend `Edge` with the stage edges, and add no second resolver. The `Id` key is ready for `type_id << 32 | jamcrc(path)`.
- **Where you work:** the lane `D:/ddon-client-explorer-wt/font-read-1`. COLLISION-GLTF-1 is merged, and the target is warm. Start with `git -C D:/ddon-client-explorer-wt/font-read-1 switch -c stage-resolve-1 main`, and build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/font-read-1`. Scratch goes under your agent worktree's `target/scratch/stage-resolve-1/`. The core lane is busy with SHADER-PICK-1.
- **Running beside you:**
  - SHADER-PICK-1 (core-1; shader files);
  - MOTION-RELAYOUT-1 (model-vertex-1; motion);
  - CONFORMANCE-SPEED-2 (stage-readers-1; `conformance/**` walks, `verify.rs`). It may meet your conformance module and `families!` line at merge: keep yours an append-only module and one line.
- **Gate:** `cargo xtask check` with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`. If the full release conformance runs past 45 minutes, run the ratchet, your family and the loose-file test, and say so.
- **Handoff:** `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/stage-resolve-1/handoff.md`.
