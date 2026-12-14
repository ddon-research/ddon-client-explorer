---
description: "Task list for Spec 042: Deep Enrichment Parity, Complete MFX/SPKG Shader Decompilation, and Technique-Mapped 3D Rendering"
---

# Tasks: Deep Enrichment Parity, Complete MFX/SPKG Shader Decompilation, and Technique-Mapped 3D Rendering

**Input**: Design documents from `/specs/042-enrichment-shader-depth/`
**Prerequisites**: `spec.md`, `plan.md`, `research/{enrichment-inventory,shader-decompile-inventory,gui-shader-mapping}.md`
**Concurrency Rule**: Execute **strictly ONE subagent at a time** sequentially across waves.

## Phase 1: Setup & Baseline Inventories

- [x] T001 Audit `D:\ddon-extractor` (`170` classes / `308` `@MetaInformation` fields), `DDOShaderPackage.mfx` (`249/300` compiled, `17/300` `root.spkg` matches), `root.spkg` (`178/3104`) / `launcher.spkg` (`20/36`), and `ddon-render` / `ddon-gui` shader usage; record in `research/`.

---

## Phase 2 (Wave 1): Core GMD Tables & Cross-Field Enrichment Engine (`US1`)

- [x] T002 [US1] Add `CLAN_FURNITURE_LAYOUT_NAME`, `PARAMETER`, and `EVENT_NAME` to `crates/ddon-client/src/enrich/paths.rs` + `Enricher` message key/name lookups (`B2930`)
- [x] T003 [US1] Add `StageId` (`stage_list.slt`), `rMsgSet` group/message serials, and cross-field `(job_id, skill_no)` lookups in `crates/ddon-client/src/enrich.rs` and `rules.rs`, plus unit + conformance tests (`B2931`)

---

## Phase 3 (Wave 2): Missing Season 2 Classes & Derived Inline Metadata (`US1`)

- [x] T004 [US1] Add missing Season 2 `rAIFSM` (`16` node param structs) and unenriched Season 2 class rules (`rAbilityList`, `rAIPawn*`, `rAISensor`, `rAreaMasterRankData`, `rMagic*`, `rNavigationMesh`, `rPartnerPawnTalk`, `rWeaponOffset`, clan furniture) (`B2932`)
- [x] T005 [US1] Add remaining partial class enum/lookup rules (`rNpcLedgerList`, `rItemList`, `rOmParam`, `rEventParam`, `rLayout`, `rStageMap`, `rStageInfo`, `rStageList`, `rFieldMapData`, `rRoomWearParam`, `rPawnQuestTalk`, `rShrinkBlowValue`, `rWeaponResTable`, `rScheduler`, `rReplaceWardGmdList`) and derived inline annotations (`Level`, `ItemIndex`, `EnemyNo`, `StageId`, `PathCRC`, `ResourceName`, `QualityName`, `PitchOrLinearSize`) with black-box unit + conformance tests (`B2932`, `B2933`)

---

## Phase 4 (Wave 3): MFX `fxc` Compile Fixes & Function-Slot Matching (`US2`)

- [x] T006 [US2] Fix SM3 lowering errors (`X5622`, `X5631`, `X5629`, `X4541`, `X4501`, `PSIZE0` / `vPos` mask / >11 outputs / duplicate `TEXCOORD` / `POSITION0` completeness) in `crates/ddon-schema/src/shader/source/{direct3d9.rs,signature.rs,program.rs}` (`B2934`)
- [x] T007 [US2] Fix expression/statement errors (`X3014`, `X4579`, `X3548`, `X3000`, `X4000`) across `crates/ddon-schema/src/shader/source/{expression.rs,direct3d9.rs}` and add unit tests per error class (`B2934`)
- [x] T008 [US2] Add function-slot / draw-state specialization matching for `shader programs --package` and verify improved match counts against `root.spkg` (`B2935`)

---

## Phase 5 (Wave 4): `.spkg` HLSL `def` Ordering & Idiom Parity (`US3`)

- [x] T009 [US3] Preserve original `def c#` constant declaration ordering and scalar/swizzle packing in `crates/ddon-schema/src/shader_package/hlsl/` to eliminate `the operands of def` diffs (`B2936`)
- [x] T010 [US3] Expand SM3 HLSL idiom reconstruction (`nrm`, `lrp`, `cmp`, `dp3+mad`, `rsq`/`rcp` variants) and add `ddon-schema` black-box tests verifying higher `instruction_identical` counts on `launcher.spkg` and `root.spkg` (`B2937`)

---

## Phase 5b (Wave 4b): Performance Profiling & Code/Test Optimization (`US6`)

- [x] T020 [US6] Profile runtime hot paths (`enrich`, `shader`, `export`, `render`, `cli`) and slowest test binaries/fixtures (`xtask check`, `conformance`) via `ddon-researcher`, writing baseline + action plan in `research/perf-profile.md` (`B2947`, `B2948`)
- [x] T021 [US6] Implement measured code hot-path optimizations (`B2947`) and test-suite/`xtask` speed improvements (`B2948` — e.g. consolidate non-GPU `ddon-render` CPU tests, share read-only conformance fixtures, speed slow tests) with before/after benchmarks in `research/perf-profile.md`

---

## Phase 6 (Wave 5): Material State, Technique & Multi-UV Propagation (`US4`)

- [x] T011 [US4] Extend `ddon-render::scene::{Scene, Material, Vertex}` to carry MFX technique name, `BlendEquation`, depth-test/write, cull mode, secondary UV (`TEXCOORD_1`), and extended material parameters (`B2938`)
- [x] T012 [US4] Populate technique, blend/depth/cull states, terrain splats, SSS, detail/tattoo, and water/foliage attributes from glTF `extras` (`ddon-render/src/scene/build.rs`), `ddon-export`, and `ddon-gui` direct scene builders (`model3d.rs`, `stage_scene/`, `objects/`) (`B2939`)

---

## Phase 7 (Wave 6): Technique-Mapped Multi-Pipeline Renderer (`US4`)

- [x] T013 [US4] Refactor `ddon-render/src/gpu.rs` & WGSL modules to dispatch `(BlendMode, DepthWrite, CullMode)` pipelines and dedicated WGSL shaders across all 6 MFX technique families (Characters/SSS/Tattoo, Stage/Terrain/Water/Grass/Sky, VFX/Particles, Helper/Deferred/Shadow/Post filter, 2D/UI, Debug) (`B2940`)
- [x] T014 [US4] Add `ddon-render` tests verifying all 70 MFX techniques map to valid pipeline descriptors, additive/alpha blending works, terrain splats/SSS/water/grass execute cleanly, and proxy/deferred passes stay suppressed (`B2941`)

---

## Phase 8 (Wave 7–8): Native `.spkg` Naga-WGSL Viewport & GUI Diagnostics (`US5`)

- [x] T015 [US5] Add `ShaderProgramBinding` / `.spkg` Naga-WGSL pipeline cache (`c0..c255`, `i0..i15`, `b0..b15`, `s0..s15`) in `ddon-render` fed pre-translated WGSL modules (keeping crate boundaries clean) with Tier-1 fallback on deferred/multi-target passes (`B2942`, `B2943`)
- [x] T016 [US5] Expose `Standard / Technique-Mapped / Native SPKG` viewport shading selector and **Inspector** material technique / draw-pass / `.spkg` VS+PS readout across `ddon-gui` (`view3d`, `objects`, `stage_scene`) with black-box GUI tests (`B2944`)

---

## Phase 9 (Wave 9): Documentation & Spec End Verification

- [x] T017 Update manual docs (`features/documents-tables-and-text.md`, `features/shaders.md`, `features/models-and-materials.md`, `reference/commands.md`), run `ddon-editor`, `cargo xtask site --write`, and `uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml` (`B2945`)
- [x] T018 Run full Spec `042` end verification (`cargo xtask check`, `cargo xtask doc`, `cargo xtask conformance enrich shader model stage`) (`B2945`)
- [x] T019 Write `specs/042-enrichment-shader-depth/research/retrospective.md` and run an end-of-spec revalidation, audit, and improvement pass across docs, tests, performance, tools (`xtask`), and harness/hooks (`.agents/`), then close Spec `042`, clean temporary target caches, commit signed (`-S`), and push `origin/main` (`B2946`)

---

## Backlog

### Enrichment Parity (`ddon-extractor`)

- [x] B2930 [high] ENRICH-GMD-1 (`specs/042-enrichment-shader-depth/{spec.md#us1,tasks.md#phase-2}` Wave 1, T002): add `CLAN_FURNITURE_LAYOUT_NAME`, `PARAMETER`, and `EVENT_NAME` GMD lookup tables + message key lookups in `crates/ddon-client/src/enrich/paths.rs`. (done 2026-12-13: `b7c583c` — `CLAN_FURNITURE_LAYOUT_NAME`, `PARAMETER`/`PARAMETER_GUI_CMN`, `EVENT_NAME`, `Enricher::{message_key, message_by_key, parameter_name, event_name}`)
- [x] B2931 [high] ENRICH-XREF-1 (`specs/042-enrichment-shader-depth/{spec.md#us1,tasks.md#phase-2}` Wave 1, T003): support `StageId` (`stage_list.slt`), `rMsgSet` group/message serials, and cross-field `(job_id, skill_no)` lookups in `crates/ddon-client/src/enrich.rs`. (done 2026-12-13: `b7c583c` — `Table::StageIds`, `NameKind::{StageId, Parameter, Skill, Event}`, `MsgSetIndex`, `CrossRule`/`CROSS_RULES` `SKILL_LEARN`, 45/45 `conformance enrich`)
- [x] B2932 [high] ENRICH-CLASSES-1 (`specs/042-enrichment-shader-depth/{spec.md#us1,tasks.md#phase-3}` Wave 2, T004–T005): cover the remaining `16` `rAIFSM` node parameter types, unenriched Season 2 classes (`rAbilityList`, `rAIPawn*`, `rAISensor`, `rAreaMasterRankData`, `rMagic*`, `rNavigationMesh`, `rPartnerPawnTalk`, `rWeaponOffset`, clan furniture), and missing partial class fields. (done 2026-12-13: `b1a0430` — multi-word `t::Words` bitsets, 16 `fsm_rules.rs` rules, 46 `class_rules.rs` rules, 47 `pawn_enums`/`game_enums` tables, 73/73 `conformance enrich`)
- [x] B2933 [medium] ENRICH-DERIVED-1 (`specs/042-enrichment-shader-depth/{spec.md#us1,tasks.md#phase-3}` Wave 2, T005): emit derived inline index/level/structural annotations (`Level`, `ItemIndex`, `EnemyNo`, `StageId`, `PathCRC`, `ResourceName`, `QualityName`, `PitchOrLinearSize`) under `--enrich`. (done 2026-12-13: `a2b88a4b` — `enrich/derived.rs`, array-anchor inline placement, 85/85 `conformance enrich`)

### Shader Compilation & Decompilation (`MFX` / `SPKG`)

- [x] B2934 [high] MFX-FXC-1 (`specs/042-enrichment-shader-depth/{spec.md#us2,tasks.md#phase-4}` Wave 3, T006–T007): eliminate all 51 `fxc` compile errors across 24 MFX techniques (`X5622`, `X5631`, `X5629`, `X3014`, `X4579`, `X3548`, `X3000`, `X4541`, `X4000`, `X4501`). (done 2026-12-13: `cff107f6` — `vertex_wrap.rs`, `wrapper.rs`, `switch.rs`, `300 / 300` compiled by `fxc.exe`, `0` refused)
- [x] B2935 [medium] MFX-SLOT-1 (`specs/042-enrichment-shader-depth/{spec.md#us2,tasks.md#phase-4}` Wave 3, T008): add MFX function-slot / draw-state specialization matching to raise `shader programs --package root.spkg` instruction-identical matches beyond `17 / 300`. (done 2026-12-13: `cff107f6` — `specialize.rs`, `24 / 300` programs / `9 / 3,104` package programs instruction-identical, `16/16` `conformance shader`)
- [x] B2936 [high] SPKG-DEF-1 (`specs/042-enrichment-shader-depth/{spec.md#us3,tasks.md#phase-5}` Wave 4, T009): align `def c#` constant emission ordering and swizzles in `crates/ddon-schema/src/shader_package/hlsl/` to reduce the `1,749 / 2,926` `the operands of def` diffs. (done 2026-12-14: `94f47758` — `schedule.rs` dependency-preserving `def` scheduler + scope-aware dead-temp tracking, `-81` `def` diffs on `root.spkg`)
- [x] B2937 [medium] SPKG-IDIOM-1 (`specs/042-enrichment-shader-depth/{spec.md#us3,tasks.md#phase-5}` Wave 4, T010): expand SM3 HLSL reconstruction (`nrm`, `lrp`, `cmp`, `dp3`/`mad`, `rsq`/`rcp`) to raise instruction identity above `178 / 3,104` (`root.spkg`) and `20 / 36` (`launcher.spkg`). (done 2026-12-14: `94f47758` — `rounding.rs` `floor`/`trunc`, `normalize`, `rcp` division, subtracted literals; `launcher.spkg` `23/36`, `root.spkg` `280/3,104`, `0` compile failures)

### Technique-Mapped Rendering & GUI Exposure

- [x] B2938 [high] RENDER-STATE-1 (`specs/042-enrichment-shader-depth/{spec.md#us4,tasks.md#phase-6}` Wave 5, T011): add MFX technique name, `BlendEquation`, depth test/write, cull mode, `TEXCOORD_1`, and extended material parameters to `ddon-render::scene`. (done 2026-12-14: `4c01458a` — `material_state.rs`, `TechniqueKind` covering all 70 MFX techniques, `BlendMode`/`BlendEquation`, `MaterialRole`, `ExtendedMaterialParams`, `Vertex::uv1`)
- [x] B2939 [high] EXPORT-STATE-1 (`specs/042-enrichment-shader-depth/{spec.md#us4,tasks.md#phase-6}` Wave 5, T012): populate technique, blend/depth/cull, terrain splat, SSS, tattoo/detail, and water/foliage attributes from glTF `extras`, `ddon-export`, and `ddon-gui` builders. (done 2026-12-14: `4c01458a` — `material_extras.rs`, `scene/build/extras.rs`, `stage_scene`/`model3d`/`effects_3d`/`geom3d`, `268` render + `567` export + `712` gui tests passing)
- [x] B2940 [high] RENDER-TECH-1 (`specs/042-enrichment-shader-depth/{spec.md#us4,tasks.md#phase-7}` Wave 6, T013): implement `(BlendMode, DepthWrite, CullMode)` pipeline matrix and 6 use-case WGSL shader families covering all 70 MFX techniques in `ddon-render`. (done 2026-12-14: `770ae39e` — `PipelineCache`/`PipelineKey`, `SURFACE_BYTES=240`, bindings `0..16`, `shader.wgsl` 11 entry points across all 6 families, back-to-front blend sort, role suppression)
- [x] B2941 [medium] RENDER-TECH-TESTS (`specs/042-enrichment-shader-depth/{spec.md#us4,tasks.md#phase-7}` Wave 6, T014): verify all 70 MFX techniques map cleanly with blend/depth/helper filtering tests in `ddon-render/tests/`. (done 2026-12-14: `770ae39e` — `235` CPU `it` + `28` GPU `draw` + `22` other GPU tests passing at `91.7%` coverage)
- [x] B2942 [high] RENDER-SPKG-1 (`specs/042-enrichment-shader-depth/{spec.md#us5,tasks.md#phase-8}` Wave 7, T015): execute forward `.spkg` Naga-WGSL VS/PS shaders cached by `(vs, ps, state)` with DX9 constant/sampler packing in `ddon-render`. (done 2026-12-14: `1f6d453b` — `scene/spkg_binding.rs`, `gpu/spkg.rs`, `ShadingTier`, `c0..c255`/`i0..i15`/`b0..b15` + `s0..s15`, Tier-1 fallback, `238` CPU + `53` GPU tests passing)
- [x] B2943 [medium] EXPORT-SPKG-BIND (`specs/042-enrichment-shader-depth/{spec.md#us5,tasks.md#phase-8}` Wave 7, T015): resolve `(rMaterial, DDOShaderPackage.mfx, root.spkg)` -> `ShaderProgramBinding` + uniform maps in `ddon-export`/`ddon-gui` with Tier-1 fallback on deferred passes. (done 2026-12-14: `1f6d453b` — `ddon-export/src/shader_bind.rs` + `constants.rs`, `model3d` pre-wiring, `569` export + `17` shader conformance + `public-api` passing)
- [x] B2944 [high] GUI-SHADER-UI (`specs/042-enrichment-shader-depth/{spec.md#us5,tasks.md#phase-8}` Wave 8, T016): expose `Standard / Technique-Mapped / Native SPKG` mode switch and **Inspector** technique/program diagnostics in `ddon-gui`. (done 2026-12-14: `00c88207` — situational `ShadingTier` toolbar + persisted settings, `Records::shader_package` cached `.spkg` binding, 3D/stage/material **Inspector** diagnostics, standalone collision fix; `717/717` `window` + `1/1` conformance at `81.3%`)
- [x] B2945 [low] DOCS-042 (`specs/042-enrichment-shader-depth/tasks.md#phase-9` Wave 9, T017–T018): synchronize feature/reference docs with Spec `042` changes and pass `ddon-editor` + `xtask site` + `zensical build --strict --clean`. (done 2026-12-14: updated `features/{documents-tables-and-text,models-and-materials,shaders}.md` + `reference/commands.md`; polished via `ddon-editor`; `xtask site --write` (`131` hover forms, `12` diagrams, `0` internal-rule issues, `148` valid `ddon-data-s2` links) & `zensical build --strict --clean` (`54/54` pages); `xtask check` (`84.6%`), `doc`, & `conformance enrich shader model stage` (`123/123` + `3` ign) passing)
- [x] B2946 [medium] RETRO-042 (`specs/042-enrichment-shader-depth/tasks.md#phase-9` Wave 9, T019): write Spec `042` retrospective and revalidate, check, and improve docs, tests, performance, tools (`xtask`), and harness/hooks (`.agents/`) before closing Spec `042`. (done 2026-12-14: `research/retrospective.md`; fixed `material_state.rs:307` doc link, `xtask/src/check.rs` `--all-features` conformance filter, `workspace-hack` `[lints]` table, and `agy_hook_bridge.py` `.specify/active-specs.json` fallback)

### Performance Profiling & Test Speed (`US6`)

- [x] B2947 [high] PERF-CODE-1 (`specs/042-enrichment-shader-depth/{spec.md#us6,tasks.md#phase-5b}` Wave 4b, T020–T021): profile and optimize runtime hot paths across `enrich`, `shader`, `export`, `render`, and `cli`. (done 2026-12-14: `3bbde0ce` — `ClassRules` hash index, zero-alloc `Translation`, direct `inline::to_node`, stage `TextureCache`, `TempDir` reuse & `schedule.rs` bitmasks; `export --enrich --translation` `3.96s -> 3.09s` dbg / `1.12s -> 0.85s` rel; `stage export 100` `90.96s -> 83.26s` dbg)
- [x] B2948 [high] PERF-TESTS-1 (`specs/042-enrichment-shader-depth/{spec.md#us6,tasks.md#phase-5b}` Wave 4b, T020–T021): profile and speed up slow unit/integration/conformance tests and multi-binary link overhead (keeping GPU-device `ddon-render` binaries separate per `AGENTS.md`). (done 2026-12-14: `3bbde0ce` — `OnceLock` `json_schemas`/`tbl2` regexes/`architecture` metadata/`conformance` fixtures, consolidated 6 CPU `ddon-render` + `shader_source` binaries, gated `Plan::shown`; `xtask-tests` `9.00s -> 3.42s`, `ddon-cli it` `7.17s -> 2.05s`)
