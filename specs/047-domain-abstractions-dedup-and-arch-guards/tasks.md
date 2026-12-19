---
description: "Task list for Spec 047: Domain Abstractions, Deduplication & Architectural Guards"
---

# Tasks: Domain Abstractions, Deduplication & Architectural Guards

**Prerequisites**: `spec.md`, `plan.md`  
**Concurrency Rule**: Strictly **ONE `ddon-implementer` at a time** sequentially per wave, with adversarial `ddon-reviewer` (`Model: "inherit"`, Helium) before every wave commit.

---

## Wave 1: Principled Architectural Unit Tests (`US1`)

- [x] T001 [US1] Add `NO_STRING_ERROR_API`, `ZERO_DEPS`, `GUI_UI_FREE_MODULES`, `PROCESS_ADAPTER_ONLY`, and auto-`PATHLESS` for `Layer::Pure` in `xtask/src/architecture.rs` & `xtask/tests/it/architecture.rs` with planted-violation tables; align `deny.toml` wrappers (`B2996`)
- [x] T002 [US1] Add `.ast-grep/rules/no-raw-format-magic-in-apps.yml` + rule tests + `WAVE1-REV-1` adversarial review (`B2997`)

## Wave 2: Centralized Enums & Zero-Dep Shared Contracts (`US2`)

- [ ] T003 [US2] Centralize `SceneLight`, `CompressedFormat`, `BlendFactor`/`BlendOp`/`BlendEquation`, `MaterialTextureSlot` in `ddon-render-api` and add serde directly on `ddon-render::{Shading, ShadingTier}` (`B2998`)
- [ ] T004 [US2] Move `ParamType`/`KeyMode`/`PoolKind` to `ddon-schema::gui`, add `KeyframeMode` & retire `TrackKind`, add `FillMode`/`CullMode` + `Rasterizer` helpers & `ObjCollisionShapeKind` + `WAVE2-REV-1` review (`B2999`)

## Wave 3: Rich Domain Models & Core Pure Abstractions (`US3`)

- [ ] T005 [US3] Move `rMaterial`/`Effect` mutation & state resolution methods into `ddon-schema` and introduce zero-cost `ParticleRefs` composition across 31 `rEffectList` particle structs (`B3000`)
- [ ] T006 [US3] Add `TypedXfs::index()`/`TypedObject` in `ddon-schema`, hoist `class_key`/`push_text_ref` in `ddon-client::deps`, centralize `sha256_hex`, `PngPixelSidecar`, `GuiDocument` serde/bundle, and `sound::import_resource` in `ddon-export` + `WAVE3-REV-1` review (`B3001`)

## Wave 4: Unified Stage Engine, Generic App Pipelines & Rich `Scene` (`US4`)

- [ ] T007 [US4] Unify `ddon-export::stage::{sidecar, import, scene_meshes}` across `ddon-cli` and `ddon-gui`, collapse `platform/import*` into `pick_and_import_bundle` (safe relative reads), add `ClientLookup`, `export_io` combinators, and lazy `InputLoader` (`B3002`)
- [ ] T008 [US4] Co-locate `ddon-render::Scene` (`Draw` fields, `SceneImage`, semantic methods) and centralize `PipelineSpec` / `build_render_pipeline` + `WAVE4-REV-1` review (`B3003`)

## Wave 5: Full Gates, API Snapshots & Closure (`US5`)

- [ ] T009 [US5] Refresh `xtask/public-api/*.txt` (LF) and pass full unfiltered `RUST_TEST_THREADS=1 cargo xtask check`, `doc`, `release-check`, and `conformance` (`B3004`)
- [ ] T010 [US5] Write `research/retrospective.md`, complete 5-pillar revalidation across `docs`, `tests`, `performance`, `tools`, and `harness`, close Spec `047`, and return `.specify/active-specs.json` to `["045"]` (`B3005`)

---

## Backlog

- [x] B2996 [high] ARCH-GUARDS-XTASK (`specs/047-domain-abstractions-dedup-and-arch-guards/tasks.md#wave-1` Wave 1, T001): `NO_STRING_ERROR_API`, `ZERO_DEPS`, `GUI_UI_FREE_MODULES`, `PROCESS_ADAPTER_ONLY`, auto-`PATHLESS`, `deny.toml` alignment.
- [x] B2997 [high] ARCH-GUARDS-AST (`specs/047-domain-abstractions-dedup-and-arch-guards/tasks.md#wave-1` Wave 1, T002): `no-raw-format-magic-in-apps` ast-grep rule + tests.
- [ ] B2998 [high] ENUMS-RENDER-API (`specs/047-domain-abstractions-dedup-and-arch-guards/tasks.md#wave-2` Wave 2, T003): Centralize shared render enums in `ddon-render-api` and serde `Shading`/`ShadingTier`.
- [ ] B2999 [high] ENUMS-SCHEMA (`specs/047-domain-abstractions-dedup-and-arch-guards/tasks.md#wave-2` Wave 2, T004): Centralize GUI/scheduler/rasterizer/collision enums in `ddon-schema`.
- [ ] B3000 [high] RICH-MATERIAL-PARTICLES (`specs/047-domain-abstractions-dedup-and-arch-guards/tasks.md#wave-3` Wave 3, T005): Rich `rMaterial`/`Effect` domain methods & `ParticleRefs` zero-cost composition.
- [ ] B3001 [high] XFS-AND-UTILS (`specs/047-domain-abstractions-dedup-and-arch-guards/tasks.md#wave-3` Wave 3, T006): `TypedXfs::index()`, `deps` helpers, `sha256_hex`, `PngPixelSidecar`, `GuiDocument`, `sound::import_resource`.
- [ ] B3002 [high] STAGE-AND-APP-PIPELINES (`specs/047-domain-abstractions-dedup-and-arch-guards/tasks.md#wave-4` Wave 4, T007): Unified `ddon-export::stage` engine & generic CLI/GUI pipelines.
- [ ] B3003 [medium] RENDER-SCENE-PIPELINE (`specs/047-domain-abstractions-dedup-and-arch-guards/tasks.md#wave-4` Wave 4, T008): Rich `ddon-render::Scene` & `PipelineSpec`.
- [ ] B3004 [high] GATES-047 (`specs/047-domain-abstractions-dedup-and-arch-guards/tasks.md#wave-5` Wave 5, T009): `public-api` snapshots + full unfiltered gates.
- [ ] B3005 [medium] RETRO-047 (`specs/047-domain-abstractions-dedup-and-arch-guards/tasks.md#wave-5` Wave 5, T010): Retrospective and `docs`/`tests`/`performance`/`tools`/`harness` 5-pillar revalidation.
