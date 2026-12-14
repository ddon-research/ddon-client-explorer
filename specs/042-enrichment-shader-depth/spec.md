# Feature Specification: Deep Enrichment Parity, Complete MFX/SPKG Shader Decompilation, and Technique-Mapped 3D Rendering

**Feature Branch**: `main`

**Created**: 2026-12-13

**Status**: Closed 2026-12-14

**Input**: User request for full depth across three pillars: (1) complete inventory and reimplementation of all `ddon-extractor` meta-information enrichments, (2) fixing the remaining MFX compile failures and SPKG HLSL decompilation diffs across all 70 MFX techniques and `.spkg` packages, and (3) applying the right shader techniques and real `.spkg` Naga-WGSL shader paths per use case in `ddon-render` and `ddon-gui`.

**Research Inputs**:
- [Enrichment Inventory](research/enrichment-inventory.md)
- [Shader Decompilation Inventory](research/shader-decompile-inventory.md)
- [GUI & Renderer Shader Mapping](research/gui-shader-mapping.md)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Full `ddon-extractor` Season 2 Meta-Information Parity (Priority: P1)

As a modder or data researcher exporting client files with `--enrich`, I want every Season 2 GMD table, cross-field lookup, bitflag, enum, and derived index/level annotation supported by `ddon-extractor` (`170` classes / `308` metadata fields) to resolve inline in `ddon-client-explorer`, so I never need Java `ddon-extractor` outputs to inspect FSM nodes, AI pawn tables, clan furniture, magic parameters, stage/quest metadata, or derived levels.

**Why this priority**: `ddon-client-explorer` currently covers `103` classes (`304` rules) and `23 / 26` Season 2 GMD tables, leaving `~67` extractor classes, `3` Season 2 GMD files (`CLAN_FURNITURE_LAYOUT_NAME`, `PARAMETER`, `EVENT_NAME`), cross-field lookups (`getStageNameByStageId`, `getMsgGroupTranslation`, `getSkillName(jobId, skillNo)`), and `16 / 21` `rAIFSM` node types unenriched.

**Independent Test**: Unit tests in `ddon-client` / `ddon-export` with synthetic client fixtures + `cargo xtask conformance enrich` against `D:\DDON_02030004\nativePC` verifying every newly added Season 2 rule, derived field, and JP/EN lookup resolves inline without regressing unenriched round-trip.

**Acceptance Scenarios**:

1. **Given** `D:\DDON_02030004\nativePC`, **When** exporting files using any Season 2 GMD table in `GUIMessageLookupTable` (`CLAN_FURNITURE_LAYOUT_NAME`, `PARAMETER`, `EVENT_NAME`), **Then** all `26 / 26` Season 2 GMD lookup tables resolve inline names and `--translation <csv>` attaches `_japanese` and `_english` fields.
2. **Given** records needing cross-field or secondary lookups (`stage_id` via `stage_list.slt`, `rMsgSet` message-group/message serials, `job_id + skill_no` pairs), **When** exported with `--enrich`, **Then** the resolved stage, message, and skill names appear inline beside the field.
3. **Given** previously missing Season 2 classes (`rAbilityList`, `rAIPawn*`, `rAISensor`, `rAreaMasterRankData`, `rMagic*`, `rNavigationMesh`, `rPartnerPawnTalk`, `rWeaponOffset`, remaining `rAIFSM` nodes) and derived index/structural metadata (`rPlayerExpTable`, `rCraft*Exp`, `rItemList`, `rEmBaseInfoSv`, `rStageList`, `rReplaceWardGmdList`, `rTexture`, `rArchive`), **When** exported with `--enrich`, **Then** all verified extractor annotations appear cleanly inline.

### User Story 2 - Zero `fxc` Compile Failures Across All 70 MFX Techniques (Priority: P1)

As a graphics researcher inspecting `DDOShaderPackage.mfx` (`70` techniques, `496` pass stages, `300` distinct programs), I want all `51` remaining `fxc.exe` compile failures across the `24` affected techniques fixed and function-slot specialization supported, so every `.mfx` technique produces valid compilable SM3 HLSL matching `.spkg` shaders.

**Why this priority**: Currently `51 / 300` pass programs (`17%`) fail `fxc` across core rendering techniques (`TMaterialStd*`, `TDDMaterial*`, `TWater`, `TGrass*`, `TShadowReceive`, `TGPUParticle`, `TSoftBody`, `TLightShaft`, `TMirage`, `TPrimitive*`, etc.), and only `17 / 300` match `root.spkg` instructions.

**Independent Test**: `ddon-schema` unit tests covering each fixed lowering class (`vPos`, output register packing, `PSIZE0`, `uint->int`, non-finite literals, vector constructors, uninitialized structs, duplicate `TEXCOORD`, statement `{` syntax) + `cargo xtask conformance shader` + `ddon-client-explorer shader programs D:\DDON_02030004\nativePC\usershader\DDOShaderPackage.mfx --fxc <fxc> --package root.spkg` showing `300 / 300` compiled (or zero actionable lowering failures) and higher `root.spkg` match rate.

**Acceptance Scenarios**:

1. **Given** `DDOShaderPackage.mfx`, **When** `shader programs --dialect d3d9 --fxc <fxc>` compiles all `300` pass programs, **Then** zero programs fail on `X5622`, `X5631`, `X5629`, `X3014`, `X4579`, `X3548`, `X3000`, `X4541`, `X4000`, or `X4501`.
2. **Given** `--package root.spkg` with MFX function-slot / draw-state specialization, **When** `shader programs` matches compiled pass variants against `.spkg` entries, **Then** instruction-identical match count increases beyond `17 / 300` with zero regressions.

### User Story 3 - Higher Instruction Identity Across `root.spkg` & `launcher.spkg` (Priority: P2)

As a shader decompilation user, I want `.spkg` SM3-to-HLSL reconstruction to eliminate constant `def` ordering/swizzle mismatches (`1,749 / 2,926` diffs on `root.spkg`) and recognize high-frequency DX9 compiler algebraic idioms (`mul`/`add`/`mad`/`dp3`/`nrm`/`rcp`/`cmp`/`lrp`/`texldl`), so `instruction_identical` rates rise substantially above `5.7%` (`178 / 3,104`) on `root.spkg` and `55.6%` (`20 / 36`) on `launcher.spkg`.

**Why this priority**: Nearly 60% of `root.spkg` recompilation mismatches fail at instruction 0 or 1 solely due to `def` constant emission order/swizzles rather than genuine semantic errors.

**Independent Test**: `ddon-schema` black-box unit tests per idiom/constant emission rule + `shader hlsl --fxc` on `launcher.spkg` and `root.spkg` confirming zero compile regressions and measurably higher `instruction_identical` counts.

**Acceptance Scenarios**:

1. **Given** compiled `.spkg` programs with multiple `def c#` constants or scalar broadcasts, **When** decompiled to HLSL and recompiled with `fxc.exe`, **Then** emitted constant expressions preserve original `def` register allocation/swizzle parity wherever `fxc` permits, cutting `the operands of def` diffs sharply.
2. **Given** DX9 `nrm`, `lrp`, `cmp`, `dp3`/`mad`, and `rsq`/`rcp` instruction sequences, **When** reconstructed into HLSL idioms, **Then** both `launcher.spkg` and `root.spkg` exceed baseline instruction identity (`> 20 / 36` and `> 178 / 3,104`) with zero compile failures.

### User Story 4 - Technique-Mapped 3D Viewport Pipelines Across All Use Cases (Priority: P1)

As a user browsing NPCs, monsters, items, stage terrain, water, foliage, skies, and VFX in the GUI (`view3d`, `objects`, `stage_scene`), I want `ddon-render` and `ddon-gui` to parse material techniques and render states instead of drawing nearly everything through one generic Blinn-Phong shader, so additive VFX don't look opaque, terrain vertex-alpha layers blend properly, character skin/tattoo/foliage/water look right, and shadow/helper proxies stay hidden.

**Why this priority**: Today `ddon-render/src/gpu.rs` uses a single `shader.wgsl` pipeline for all 70 MFX techniques and ignores blend equations, depth-write flags, `TEXCOORD_1`, terrain vertex-alpha blending, skin SSS, water, grass, and VFX shaders.

**Independent Test**: `ddon-render` unit + GPU rendering tests across technique families (`TMaterialSSS`, `TDDMaterialStdScrVtxAlpBld`, `TGrass`, `TWater`, `TGPUParticle`, `TMaterialNull`, additive blend, depth-write off) + `ddon-gui` wiring checks.

**Acceptance Scenarios**:

1. **Given** glTF / scene materials carrying `ddon.states.technique` and `draw.{blend, depth}`, **When** `ddon-render` builds pipelines and draws a scene, **Then** additive/alpha blend modes, depth-test/depth-write toggles, two-sided culling, and secondary UV sets apply faithfully.
2. **Given** each of the 6 MFX use-case families (Character/SSS/Tattoo, Stage/Terrain/Water/Grass/Sky, VFX/Particles, Helper/Deferred/Shadow/Post, 2D/UI, Debug), **When** drawn in `Shaded` mode, **Then** the dedicated WGSL shader path evaluates that technique family accurately while proxy/deferred/occlusion helper passes never render as opaque clutter.

### User Story 5 - Authentic `.spkg` Naga-WGSL Viewport Mode & Technique Inspector (Priority: P2)

As an advanced graphics modder or researcher in the GUI, I want an optional **Native SPKG Shader** mode that resolves the real `(rMaterial, DDOShaderPackage.mfx, DrawState) -> shader_id` VS/PS programs from `root.spkg` via Naga WGSL and lets me inspect which MFX technique and `.spkg` program indices drive each material, with seamless fallback when a pass requires deferred/multi-target G-buffer state.

**Why this priority**: `ddon-schema::shader_package::key` and `ddon-export::shader::translate` already validate `3,140 / 3,140` `.spkg` programs to WGSL offline; connecting them live closes the loop between static decompilation and interactive GUI rendering.

**Independent Test**: `ddon-render` & `ddon-gui` unit tests verifying `NativeSpkg` pipeline compilation/caching from synthetic VS/PS token streams, constant/sampler binding from `NamedMaterial`, clean Tier-1 fallback on multi-target/deferred passes, and **Inspector** readout accuracy.

**Acceptance Scenarios**:

1. **Given** a loaded model/stage with `DDOShaderPackage.mfx` and `root.spkg`, **When** the user switches viewport shading to `Native SPKG`, **Then** forward-compatible `.spkg` VS/PS programs execute via Naga-generated `wgpu` pipelines with mapped constants and samplers, and deferred passes fall back cleanly to Technique-Mapped Tier 1.
2. **Given** a selected mesh/material in GUI 3D **Inspector**, **When** viewing shader diagnostics, **Then** the UI displays the resolved MFX technique, draw pass, VS/PS `.spkg` program indices, and active rendering tier (or fallback reason).

### User Story 6 - Code & Test-Suite Performance Profiling and Optimization (Priority: P1)

As a maintainer and developer running workspace builds, `xtask check`, `conformance`, and large client exports/renders, I want measured runtime hot paths and slow test binaries/fixtures profiled and optimized so development gates and CLI/GUI operations stay fast across subsequent rendering waves.

**Independent Test**: `specs/042-enrichment-shader-depth/research/perf-profile.md` baseline vs. post-optimization wall-time and hot-path measurements + `cargo xtask check` + targeted conformance passing without regressions.

**Acceptance Scenarios**:

1. **Given** `xtask check` / `conformance` and core client pipelines (`enrich`, `shader`, `export`, `render`, `cli`), **When** profiled before and after Wave 4b, **Then** measured bottlenecks and multi-binary test link overheads drop materially without altering byte-exact outputs or reducing coverage.

## Requirements *(mandatory)*

- **FR-001**: `crates/ddon-client/src/enrich/paths.rs` and `enrich.rs` MUST include all 26 Season 2 `GUIMessageLookupTable` GMD paths (`CLAN_FURNITURE_LAYOUT_NAME`, `PARAMETER`, `EVENT_NAME`) and lookup mechanisms (`StageId` via `stage_list.slt`, `rMsgSet` group/message serials, cross-field `(job_id, skill_no)`).
- **FR-002**: `crates/ddon-client/src/enrich/{rules,enum_rules,derived}.rs` MUST cover the remaining Season 2 `ddon-extractor` classes (`rAIFSM` 16 remaining nodes, `rAbilityList`, `rAIPawn*`, `rAISensor`, `rAreaMasterRankData`, `rMagic*`, `rNavigationMesh`, `rPartnerPawnTalk`, `rWeaponOffset`, clan furniture) and missing fields on partially covered classes (`rNpcLedgerList`, `rItemList`, `rOmParam`, `rEventParam`, `rLayout`, `rStageMap`, `rStageInfo`, `rStageList`, `rFieldMapData`, `rRoomWearParam`, `rPawnQuestTalk`, `rShrinkBlowValue`, `rWeaponResTable`, `rScheduler`, `rReplaceWardGmdList`).
- **FR-003**: Derived index/level/structural annotations (`Level`, `ItemIndex`, `EnemyNo`, `StageId`, `PathCRC`, `ResourceName`, `QualityName`, `PitchOrLinearSize`) MUST be emitted strictly inline under `--enrich` without altering unenriched byte-exact round-trips.
- **FR-004**: `crates/ddon-schema/src/shader/source/` (`direct3d9.rs`, `expression.rs`, `program.rs`, `signature.rs`) MUST resolve all 8 `fxc` compile failure classes (`X5622`, `X5631`, `X5629`, `X3014`, `X4579`, `X3548`, `X3000`, `X4541`, `X4000`, `X4501`) across the 24 failing MFX techniques.
- **FR-005**: MFX pass matching (`shader programs --package`) MUST evaluate function-slot / draw-state specializations rather than only default pass slot bindings.
- **FR-006**: `crates/ddon-schema/src/shader_package/hlsl/` MUST preserve `def` constant register/swizzle ordering where valid SM3 allows and expand algebraic/intrinsic idiom reconstruction (`nrm`, `lrp`, `cmp`, `dp3`, `mad`, `rsq`/`rcp`) without compiling regressions.
- **FR-007**: `crates/ddon-export` + `crates/ddon-render` MUST propagate full MFX technique name, per-material `BlendEquation`, depth test/write, cull mode, `TEXCOORD_1`, terrain vertex-alpha splats, detail/status overlays, and water/foliage/SSS/VFX material attributes from client assets and glTF `extras`.
- **FR-008**: `crates/ddon-render/src/gpu.rs` + WGSL shaders MUST implement technique-mapped pipelines covering all 70 MFX techniques across 6 use-case families and filter non-color proxy/deferred/shadow/occlusion passes in normal visual modes.
- **FR-009**: `crates/ddon-render` + `crates/ddon-export::shader` + `crates/ddon-gui` MUST support opt-in **Native SPKG** WGSL execution via `sShader2::calcShaderID` + Naga translation, cached by `(vs, ps, state)`, with deterministic fallback to Technique-Mapped Tier 1 and clear **Inspector** diagnostics.
- **FR-010**: All docs pages (`docs/manual/features/{documents-tables-and-text,shaders,models-and-textures,3d-viewports}.md`, `commands.md`) MUST stay synchronized after implementation, passing `cargo xtask site`, `zensical build --strict --clean`, `cargo xtask check`, and `cargo xtask doc`.
- **FR-011**: A dedicated profiling pass MUST measure runtime hot paths (`enrich`, `shader`, `export`, `render`, `cli`) and per-binary/per-test wall times (`xtask check`, `conformance`) in `research/perf-profile.md`, implementing verified code and test-suite optimizations without altering byte-exact outputs or reducing coverage.

## Success Criteria *(mandatory)*

- **SC-001**: Zero Season 2 `GUIMessageLookupTable` tables missing in `paths.rs` (`26 / 26` present) and all `ddon-extractor` Season 2 `@MetaInformation` classes/fields present or explicitly justified as opaque/structurally unapplicable in `enrichment-inventory.md`.
- **SC-002**: `ddon-client-explorer shader programs DDOShaderPackage.mfx --fxc <fxc>` achieves **>= 295 / 300** (target `300 / 300`) clean SM3 compilations and strictly higher `root.spkg` instruction-identical matches (`> 17 / 300`).
- **SC-003**: `ddon-client-explorer shader hlsl --fxc` achieves **0** compile failures across all `3,104 + 36` programs and strictly higher `instruction_identical` counts than `178 / 3,104` (`root.spkg`) and `20 / 36` (`launcher.spkg`).
- **SC-004**: Every one of the `70` MFX techniques maps cleanly in `ddon-render` with verified blend/depth/technique-family tests and **Inspector** visibility in `ddon-gui`.
- **SC-005**: Full `cargo xtask check`, `cargo xtask doc`, `cargo xtask conformance enrich shader model stage`, `cargo xtask site`, and `zensical build --strict --clean` pass cleanly at spec end.
- **SC-006**: `specs/042-enrichment-shader-depth/research/perf-profile.md` documents before/after timings demonstrating measurable speedups across profiled code hot paths and test-suite / `xtask` execution.
