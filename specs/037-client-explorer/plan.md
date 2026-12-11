# Implementation Plan: Client Explorer Phase 2 (Modality Completeness, UX Parity, Visual Editors, and Full Metadata Enrichment)

**Branch**: `037-client-explorer` | **Date**: 2026-12-10 | **Spec**: [spec.md](file:///C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/spec.md)

**Input**: Feature specification from [spec.md](file:///C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/spec.md)

## Summary

Phase 2 extends `D:\ddon-client-explorer` (following the verified Phase 1 milestone at `b27b31a` / `a1199b2`: `297 / 297` schema classes, `356,445 / 356,445` files verified, `224 / 224` release conformance checks passing) across 3 coordinated waves (Waves 11–13, `B2732`–`B2741`). It fixes concrete GUI-vs-CLI parity bugs (`stNNNN.ddon-stage.json` omission, custom screen PNG bug/UI freeze, texture hash sidecar, missing palette shortcuts), exposes existing `ddon-export` pipelines (`.lmt`, `.lcm`, `.gui`, `stage import`, `event export`, `.spkg` replace/pack) in `ddon-gui`, modernizes `ddon-cli` modding ergonomics (`mod init`/`add`, broader `mod build`, in-place asset reading, archive search, unified flags), adds modder/translator UX features and visual editors (global search, virtualized CSV/TSV tables, live `.mrl`/stage/`rGUI`/event/conversation/navmesh/effect UIs), and finishes `ddon-extractor`-level JSON `--enrich` parity.

## Technical Context

**Language/Version**: Rust (pinned nightly per `D:\ddon-client-explorer\rust-toolchain.toml`), Edition 2024, library MSRV `1.89` (`cargo xtask release-check`)

**Primary Dependencies**: `binrw`, `clap`, `eframe` / `egui` / `egui_dock` / `wgpu` (`ddon-gui`, `ddon-render`), `gltf`, `image` / `image_dds` / `texpresso`, `symphonia` / `hound` / `flacenc`, `naga`, `serde` / `serde_json` / `serde-saphyr`, `thiserror`, `rayon`, `rstest`, `egui_kittest`

**Storage**: Read-only client `nativePC` / `rom` `.arc` (`ARCC`/`ARCS`) & loose files + in-memory `EditBuffer` staged modifications + out-of-place `mod.json` folders and patched archives

**Testing**: `cargo xtask doc`, `cargo xtask check` (`schemas --check`, `fmt`, `clippy -D warnings`, `ast-grep`, `800`-line check, `deny`, `llvm-cov`), targeted `cargo xtask conformance <families>`, `cargo xtask site` + `zensical build --strict`, `cargo xtask release-check`

**Target Platform**: Windows first (DX12 / Vulkan GPU), Linux x86_64/ARM64 CI buildable for non-Windows crates

**Project Type**: Multi-crate Rust workspace (`ddon-schema`, `ddon-client`, `ddon-client-fs`, `ddon-export`, `ddon-render`, `ddon-gui`, `ddon-cli`, `xtask`)

**Performance Goals**: Asynchronous UI background jobs for custom `rGUI` rastering and global search; virtualized scrolling (`ScrollArea::show_rows`) for >10,000-row tables with zero UI-thread stalls; incremental target slots per host

**Constraints**: Pure domain crates (`ddon-schema`, `ddon-client`, `ddon-export`, `ddon-render`) forbid `std::fs`/`std::env`/`std::process`/`std::net`; `unsafe_code = "forbid"`; no `unwrap`/`panic!`/`unreachable!`; max `800` lines per `.rs`; GPG-signed (`-S`) commits with zero `Co-Authored-By:`; no provenance comments; Gemini 4 Hydrogen (`inherit`) / Neon (`pro`) only

**Scale/Scope**: 8 User Stories (`US1`–`US8`), `B2732`–`B2741`, organized into disjoint per-crate packages executed concurrently across `MorphoServer`, `nanopi`, and `local`

## Constitution Check

- **Domain-Driven Hexagonal Architecture (`AGENTS.md` + `xtask/tests/it/architecture.rs`)**: Pure formats/exporters stay in `ddon-client`/`ddon-export` without touching disk/env; CLI (`ddon-cli`), GUI (`ddon-gui`), and `ddon-client-fs` sit cleanly at the adapter/app boundary.
- **No Unapproved Dependencies / Exact Pins**: Reuses workspace crates; `cargo xtask deny` and `release-check` enforce licenses and MSRV `1.89` / `-Z direct-minimal-versions`.
- **Tests Outside `src/`**: All tests remain integration/conformance modules under `crates/*/tests/` (`no-test-module-in-src`), using synthetic archives/memory sources and real-client conformance rows.
- **Writing Integrity**: All comments, docstrings, and manual updates state what the code/data does now with zero provenance/task-ID mentions (`no-provenance-in-comments`, `xtask site`).

## Project Structure

### Documentation (this feature)

```text
specs/037-client-explorer/
├── spec.md              # Feature specification (US1-US8, FR-001..FR-011, SC-001..SC-005)
├── plan.md              # This file (architecture, constitution check, wave breakdown)
├── research/            # Existing research reports & briefs (enrich-research-1, etc.)
└── tasks.md             # Full Phase 1 packages/backlog + Phase 2 Spec Kit checklist (T001..T040)
```

### Source Code (`D:\ddon-client-explorer`)

```text
crates/
├── ddon-client/src/enrich/     # US5: XFS walker, bundle & ELF DWARF enums, derived joins (B2739, B2740)
├── ddon-export/src/            # US8: navmesh glTF export/import + effect/map helpers (B2738)
├── ddon-render/src/            # US6/US8: live material refresh & effect emitter preview (B2736, B2738)
├── ddon-gui/src/               # US1/US2/US4/US6/US7: parity fixes, I/O actions, search/table/tree UX, visual editors
├── ddon-cli/src/               # US3/US8: mod init/add, expanded mod build, in-place asset commands, find/navmesh CLI
└── xtask/src/enums.rs          # US5: full ELF DWARF enum extraction (B2740)
```

## Wave Plan & Dependencies

### Wave 11 (Parallel — Disjoint Crate Ownership)
1. **`B2732` `GUI-PARITY-1` (`US1`, `T001`–`T008`) — `MorphoServer` (`F:/wt/gui-parity-1`):**
   - *Owns:* `crates/ddon-gui/**`.
   - *Delivers:* `stNNNN.ddon-stage.json` on stage export, off-thread active-state `rGUI` screen PNG export, `<png>.json` hash sidecar + `Coverage::Alpha` + multi-layer cube/array PNG texture import, `Table`/`Inspector`/`Changes` palette shortcuts, `Flat::Map` auto-tab, `Screenshot3d` for all 3D views, `model --status` & `enemy --erosion` selectors.
2. **`B2735` `CLI-MODDING-UX-1` (`US3`, `T015`–`T020`) — `nanopi` (`/home/sehkah/worktrees/cli-modding-ux-1`):**
   - *Owns:* `crates/ddon-cli/**`.
   - *Delivers:* `mod init`/`mod add`, `mod build`/`mod check` support for `.wav`/`.flac`/`.ogg`, `.dds`/multi-layer PNG, BMFont `.fnt`, `.gui.json`, and `.spkg` dirs, in-place `--client` reading on asset subcommands, archive `list`/`find`, harmonized `--client`/`-o` flags and grouped `--help`.
3. **`B2739` `ENRICH-6` (`US5`, `T027`–`T030`) — `local` (`C:/ddon-client-explorer-wt/enrich-6`, IDA):**
   - *Owns:* `crates/ddon-client/src/enrich/**`, `crates/ddon-client/tests/it/enrich*.rs`.
   - *Delivers:* XFS `Value` traversal in `enrich/walk.rs` (`rScenario` `.sce`), ~18 remaining reader-proven bundle enums via `cargo xtask enums`.

### Wave 12 (After Wave 11 Lands)
4. **`B2733` `GUI-IO-PARITY-2` (`US2`, `T009`–`T014`) — `MorphoServer` (depends on `B2732`):**
   - *Delivers:* GUI actions for `.lmt` & `.lcm` glTF export/import, `.gui` export (`--sprites`)/import, `stage import`, `event export`, and `.spkg` replace/pack.
5. **`B2740` `ENRICH-7` (`US5`, `T031`–`T033`) — `local` (IDA + ELF `.debug_str`, depends on `B2739`):**
   - *Delivers:* `xtask/src/enums.rs` harvesting the 65 out-of-closure DWARF enum types (74 fields) + ~30 derived cross-table joins.

### Wave 13 (After Wave 12 Lands)
6. **`B2734` `GUI-MODDER-UX-1` (`US4`, `T021`–`T026`) — `MorphoServer` or `local` (depends on `B2732`, `B2733`):**
   - *Delivers:* Global `.gmd`/`.msg`/`.qtx`/enriched search, virtualized >500-row multiline Table + CSV/TSV import + `rStageLayout`, batch Tree extract/export, loose file Tree filter, inline item icons, Text scoped `Ctrl+F` & error jump.
7. **`B2736` `GUI-VISUAL-EDITORS-1` (`US6`, `T034`–`T036`) — `local` (GPU, depends on `B2732`, `B2734`):**
   - *Delivers:* Editable Material Inspector, 3D Stage placement editor & `rZone` wireframe overlay, interactive `rGUI` widget selector.
8. **`B2737` `EVENT-CONVO-UI-1` (`US7`, `T037`–`T038`) — `MorphoServer` (depends on `B2733`):**
   - *Delivers:* In-app cutscene/`rScheduler` timeline scrubber and `rAIFSM`/`rScenario`/`.gmd` dialogue graph viewer.
9. **`B2738` `NAVMESH-MAP-EFFECTS-1` (`US8`, `T039`–`T041`) — `nanopi` or `local` (depends on `B2732`):**
   - *Delivers:* `.nav` glTF round-trip, stitched Map PNG export, and 3D particle emitter preview.

### Coordinator Wave-End & Spec-End Gates
- Re-sign every branch commit locally (`-S`, zero `Co-Authored-By:`), merge `--no-ff -S` into `main`, run `cargo xtask doc`, `cargo xtask check` (delete `llvm-cov-target`), targeted `conformance`, update `D:\ddon-client-explorer\docs\`, and verify `site` + `zensical` + CI green.

---

## Phase 3 Wave Plan (`Waves 14–16`, `2026-12-10`)

### Wave 14 (Parallel Disjoint Worktrees — Core Libraries, Audio, 2D Maps, 3D Stages/Lights)
1. **`B2742` `AUDIO-6CH-FIX-1` (`US9`, `T044`–`T046`):** `ddon-gui/src/{platform.rs,viewsound.rs,state.rs}` — 6-ch stereo downmix before `rodio`, sound mix selector UI.
2. **`B2743` `NPC-SHADING-CORE-1` (`US10`, `T047`–`T050`):** `ddon-export/src/model/{surface_maps.rs,materials.rs,colors.rs}`, `ddon-export/src/npc/**` — `FEmission`/`FSpecularDisable`/variant order fix, `mUnitType == 3` (`Skeleton 525`) enemy-backed NPC resolution, NPC `.lmt` discovery helper.
3. **`B2744` `MAP-2D-FIX-1` (`US11`, `T051`–`T054`):** `ddon-gui/src/{map2d.rs,field_map.rs,field_map/plan.rs,state/map.rs,objects_view/controls.rs}`, `ddon-cli/src/map.rs` — monotonic `plan_id` cache + seamless stitching, Lestania `field000_m00`, `mapSpotStageList.msl` check (`st0202_msd`), live `Markers` toggle, `MapFocusPin`.
4. **`B2745` `STAGE-3D-HD-LIGHTS-1` (`US12`, `T055`–`T058`):** `ddon-client/src/{index/stage_tree.rs,deps/stage.rs}`, `ddon-export/src/stage.rs`, `ddon-render/src/{scene.rs,plan.rs,shader.wgsl,gpu.rs,gpu/frame.rs}` — `stNNNN_XX.arc` terrain sector discovery & loading, auxiliary-vs-missing `StagePlan` classification, stage point/hemisphere light extraction & multi-light GPU shader + interior `double_sided_override`.

### Wave 15 (Parallel Disjoint Worktrees — Navigation/Log, Items/NPC Motion, Effects/Events 3D)
5. **`B2746` `GUI-NAV-STATE-1` (`US13`, `T059`–`T062`):** `ddon-gui/src/{state.rs,state/game.rs,tabs.rs,ui.rs,ui/types.rs,ux/history.rs,ux/views.rs,ux/activity_log.rs,objects.rs,objects_view.rs}` — clear stale `selected` & reset `Flat::File`, hide inapplicable `"No record selected"` tabs, `History<NavTarget>` (`Back` to Stage), auto-open `Screens`/`Effects`/`Scenarios` (`rScenario` `.sce`), collapsible Activity Log panel, stage sector & light/interior toggles.
6. **`B2747` `ITEMS-ICON-3D-1` (`US14`, `T063`–`T065`):** `ddon-gui/src/{state/ux_jobs.rs,objects/domains/equipment.rs,objects/preview_mesh.rs,view3d.rs}` — `ii{icon_no:06}.arc` 64×64 item icons, `Kind::Item` 3D equip models with colors/parts, `Skeleton 525` & NPC `.lmt` motion cycling in GUI.
7. **`B2748` `EFFECTS-EVENTS-3D-1` (`US16`, `T069`–`T072`):** `ddon-render/src/gpu/effects.rs`, `ddon-export/src/event/live.rs`, `ddon-gui/src/{view3d/overlays.rs,handlers/effects_3d.rs,handlers/event_3d.rs,handlers/timeline_ui.rs}` — billboard texture re-upload + real particle evaluator, live multi-actor `.lmt`/`.lcm`/light/subtitle/audio 3D cutscene playback.

### Wave 16 (Rich Object Panels, Docs Sync & Final Milestone)
8. **`B2749` `OBJECTS-RICH-PANELS-1` (`US15`, `T066`–`T068`):** `ddon-gui/src/objects_panel/**`, `ddon-gui/src/objects/domains/{jobs.rs,areas.rs,shop_craft.rs,awards.rs}` — dedicated right-hand `ObjectDetails` UI for Dialogs, Jobs & Skills, Areas & Warps (2D map pin + 3D jump), Shops & Craft, Awards & Guides (`ACHIEVEMENT_INFO`, `TUTORIAL_GUIDE_CATEGORY`, images), and Quests.
9. **Final Docs Sync & Milestone Verification (`T073`–`T074`):** Refresh public-api snapshots if needed, sync `docs/` & `README.md`, pass full `doc`, `check`, `check --no-gpu`, `site`, `zensical --strict`, `release-check`, `ddon-cli verify`, full release `conformance`, and GitHub Actions CI + docs.

---

## Phase 4 Wave Plan (`Waves 17–18`, `2026-12-11`)

### Wave 17 (Parallel Disjoint Worktrees — Models, Audio, Multi-Skin Render, 2D Maps)
1. **`B2750` `MODEL-INDEXBASE-1` (`US17`, `T075`–`T076`):** `ddon-schema/src/model/vertex.rs`, `ddon-export/src/model/import/buffers.rs` — add `index_base` in `Primitive::vertex_range()`, zero `primitive.index_base` in `lay_out()`, verify `st0202`/`st0331` bounded triangles and zero gaps across all 14,048 client models.
2. **`B2751` `AUDIO-VORBIS-FIX-1` (`US18`, `T077`–`T079`):** `Cargo.toml`, `deny.toml`, `externals.tsv`, `ddon-export/src/sound{.rs,/blocks.rs}`, `ddon-gui/src/{viewsound.rs,platform.rs}` — replace `symphonia-codec-vorbis` with `lewton` (`0.10.2`, MIT/Apache-2.0) to eliminate 6-ch residue corruption, preserve WAVE 5.1 order, apply ITU-R BS.775 stereo downmix, construct `rodio::Player::new()` before mixer attachment, add `Speaker::set_volume`, throttle playback repaint to `16ms`.
3. **`B2752` `RENDER-NPC-POSE-1` (`US19`, `T080`–`T082`):** `ddon-render/src/{scene.rs,scene/build.rs,plan/batches.rs,plan/instanced.rs}`, `ddon-gui/src/handlers/item_npc_3d.rs` — retain full glTF node hierarchy & draw nodes, apply multi-skin + attached rigid weapon transforms at rest and when posed, anchor `load_npc_joints` to `skins[0]`, and pass lights/lighting_time/`double_sided_override` in `InstancedDrawList::build`.
4. **`B2753` `MAP-MARKERS-FIX-1` (`US20`, `T083`–`T085`):** `ddon-export/src/map_stitch{.rs,/render.rs}`, `ddon-cli/src/map.rs`, `ddon-gui/src/{map2d.rs,field_map/plan.rs,export_io/map_io.rs,objects_panel/data_areas.rs}` — add `cGUIFloorManager` OBB hit-testing for `floor_no == -9999`, draw `MarkerKind::Spot` as centered `(px, py + 24)` text labels without pin dots, scale markers by `tile_side / 512.0`, resolve `SPOT_NAME` GMDs in CLI, filter `disp_wide_map` on `Land`, fix `.fmd` PNG export tag, and project `data_areas.rs` `MapFocusPin` from world coordinates + `field000_m00`.

### Wave 18 (Parallel Disjoint Worktrees — Effect Performance, UX Cleanup & Final Milestone)
5. **`B2754` `EFFECTS-PERF-1` (`US21`, `T086`–`T088`):** `ddon-client-fs`, `ddon-render/src/gpu/effects.rs`, `ddon-gui/src/{handlers/effects_3d.rs,view3d/overlays.rs,motion3d_ui.rs}` — add `Resolver::read_first`, cache parsed `EffectAsset` + textures once per load, skip unchanged billboard syncs, key GPU textures by `(texture_gen, texture_index)`, reuse billboard uniform buffer, cap animation repaints at `16ms`.
6. **`B2755` `GUI-UX-CLEANUP-1` (`US22`, `T089`–`T090`):** `ddon-gui/src/{view3d.rs,view3d/overlays.rs,motion3d_ui.rs,handlers/item_npc_3d.rs,export_io/io_dispatch.rs,objects_panel.rs,objects_panel/item.rs,objects_view.rs}` — contextual 3D toolbar hiding, Item/Equipment `Pane::ObjectDetails`, and suppress duplicated left `Objects` panel metadata when `supports_rich_panel` is true.
7. **Phase 4 Docs Sync & Milestone Verification (`T091`–`T092`):** Sync `xtask/public-api/*.txt`, `docs/`, pass `doc`, `check`, `check --no-gpu`, `site`, `zensical --strict`, `release-check`, `ddon-cli verify`, full release `conformance`, push signed `main`, verify CI + docs workflows, close `autonomous-037.json`.
