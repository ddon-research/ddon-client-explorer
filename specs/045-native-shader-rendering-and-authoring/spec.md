# Feature Specification: `NativeSpkg` Full 3D Rendering, `.spkg` Authoring & 100% Proven Parity

**Feature Branch**: `main`

**Created**: 2026-12-17

**Status**: Active

**Input**: Empirical closure of the remaining 3 DX9 `.mfx` → `root.spkg` bridge bugs, full `.spkg` shader synthesis/forking & `.mfx` descriptor editing, and two-phase `NativeSpkg` 3D viewer rendering (co-packed `playout` vertices, engine uniforms, `tMatrixMap` GPU skinning, linear HDR target, and DDON's 3-stage Light Pre-Pass) from [spec-045-forensics.md](research/spec-045-forensics.md).

**Research Inputs**:
- [Spec 045 Forensics](research/spec-045-forensics.md)
- Spec `044` Retrospectives & Audits (`specs/044-mfx-parity-and-shader-workflows/research/{ida-encode-targets.md,wave2-bridge-rules.md,retrospective.md}`)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - `100%` `--tier small --client` DX9 `.mfx` Bridge Parity (Priority: P1)

As a graphics developer verifying `.mfx` → `root.spkg` DX9 parity, I want `backward_switch` arm isolation, integer-typed `__packed` cbuffer declarations (`int4`/`uint4`), and paired-VS semantic filtering on PS struct interpolators so `--tier small --client --ctab-align` hits `100.0%` (`446/446`) L2 semantic equivalence with `0` PS `abi-diff`s.

**Why this priority**: All `7/7` remaining `small --client` divergences and `AllTractable` PS ABI diffs stem from these three clean, localized compiler-bridge fixes.

**Independent Test**: Unit tests in `ddon-schema` for `switch` liveness, `int4`/`uint4` packed cbuffers, and paired-VS PS semantic filtering, plus `ddon-cli shader programs --proven --tier small --client --ctab-align` achieving `446/446` (`100%`) L2 equivalence.

**Acceptance Scenarios**:

1. **Given** `PS_Develop` / `VS_Develop2D` (`TDevelop:0`), **When** `switch` arm liveness and `int4` packed `CBDevelopFlags__packed0` apply, **Then** `176_vs` and `1865_ps` match L4 `instruction-identical` (`0` delta) and `2967_ps` passes L2 equivalence.
2. **Given** `TDDMaterialStdEstObj:1/:2` paired PS+VS entries, **When** `proven` passes the paired VS entry to PS compilation, **Then** unmatched PS struct fields (`lposition`) stay zero-initialized, clearing all 4 `abi-diff`s (`2230_ps`, `2282_ps`, `2341_ps`, `2939_ps`).

---

### User Story 2 - Safe `.spkg` Entry Synthesis, Shared-Program Forking & `.mfx` Descriptor Editing (Priority: P1)

As a shader modder, I want `shader replace --hlsl --fork` (patching only a targeted `SHADER` or `request_id` without clobbering the dozens of unrelated materials sharing that program, updating `SHADER::params`/`resources`/`desc` when `CTAB` changes), `shader add` (registering brand-new `(request_id -> vs/ps)` entries safely past `tables[0]`/`buckets[0]`), and `shader mfx` (inspecting, JSON round-tripping, and patching typed `.mfx` render states/cbuffer defaults/pass bindings without a fragile AST compiler).

**Why this priority**: Directly closes the custom shader authoring gap: modding one material safely and adding new compiled variants into `root.spkg`.

**Independent Test**: Read-only `sub_12E3200` `param_info` bits `20..32` verification, `ddon-schema` unit tests protecting `tables[0]`/`buckets[0]` invariants and `build_pc_params` reconstruction, plus CLI tests for `shader replace --fork`, `shader add`, and `shader mfx`.

**Acceptance Scenarios**:

1. **Given** a program shared by multiple `SHADER` records in an `.spkg`, **When** `shader replace --hlsl --fork --request-id <hex>` runs with shifted `CTAB` bindings, **Then** it clones the program/shader, rebuilds `resources`/`params`/`param_info`/`desc` from `CTAB` + `.mfx`, and leaves all other `request_id`s untouched.
2. **Given** a new `request_id` (including bucket `0`), **When** `shader add` inserts it into `.spkg`, **Then** `tables[0]` sentinel integrity holds, the new `request_id` resolves cleanly via `Package::shader`, and existing bucket-0 chains stay intact.
3. **Given** `DDOShaderPackage.mfx`, **When** `shader mfx inspect` / `export-json` / `import-json` runs, **Then** typed objects round-trip byte-equivalently and any unsupported `Kept` (non-PC) input is refused cleanly.

---

### User Story 3 - `NativeSpkg` 3D Viewer Phase 1: `playout` Packing, Engine Uniforms, GPU Skinning & Linear HDR (Priority: P1)

As a user inspecting 3D models and stages in `NativeSpkg` mode, I want `ddon-export` and `ddon-render` to bind `SHADER::playout` co-packed vertex streams (unblocking the `93.8%` `BINORMAL0`/`TEXCOORD2+` fallback), feed real engine uniforms (`CBScreen`, `CBViewProjection`, `CBAmbient` SH, `CBFog` zeroing, `CBHDRFactor`, `CBROPTest`, `CBDissolve`, `sLightParam0`/`DL0`), support non-filtering `Rgba32Float` `tMatrixMap` GPU skinning (`CBSkinning`), and decode `encode_targets = 0x5`/`0x6`/`0x7` into a linear HDR target before display blit.

**Why this priority**: Eliminates the ~94% `NativeSpkg` fallback cliff so native DDON forward & co-packed shaders actually render in the 3D viewer.

**Independent Test**: CPU unit tests in `ddon-export` / `ddon-render` for co-packed vertex attribute generation, `NativeEngineUniformSlots`, `FOutputEncode*` linear decode, plus GPU `ddon-render` draw tests for `tMatrixMap` skinning and linear-to-sRGB blit, keeping `Standard`/`TechniqueMapped` and `--no-gpu` CI green.

**Acceptance Scenarios**:

1. **Given** a `.mod`/`.mrl` using `BINORMAL0` or co-packed `S8N`/`OCCLUSION0`/`BLENDINDICES0` `playout` streams, **When** `resolve_spkg_binding_with_textures` runs, **Then** `NativeVertexLayout` maps every SM3 vertex input to packed vertex stream slots instead of falling back.
2. **Given** `encode_targets = 0x6`/`0x5`/`0x7` or skinned `CBSkinning`/`tMatrixMap` shaders in `NativeSpkg` mode, **When** drawn in `ddon-render`, **Then** `Rgba32Float` `tMatrixMap` uploads bone matrices cleanly, linear HDR decode avoids double gamma, and `Standard`/`TechniqueMapped` output stays identical.

---

### User Story 4 - `NativeSpkg` 3D Viewer Phase 2: DDON 3-Stage Light Pre-Pass (`G-Buffer` → `LightAccumulation` → `pass=0`) (Priority: P1)

As a user inspecting DDON deferred world/character materials (`TDDMaterialStdEstObj`, `TDDMaterialStdEstScr`, etc.) in `NativeSpkg` mode, I want `ddon-render` and `ddon-gui` to execute DDON's native 3-stage Light Pre-Pass (`pass=1`/`pass=2` G-Buffer → `deferred_light.wgsl` light accumulation using `FDeferredLightingDecodeNormal` + `FBRDFDeferredLighting` → `pass=0` shading sampling `tLightAccumulationTexture0`), paired cleanly in diagnostics and jump links.

**Why this priority**: `91%` of `Obj` and `62%` of `Scr` `pass=0` materials in `root.spkg` sample `tLightAccumulationTexture0`; supporting DDON's Light Pre-Pass is required for full visual parity across native game materials.

**Independent Test**: Unit tests verifying exact `FDeferredLightingEncode/DecodeNormal`, `log2` depth, and `FBRDFDeferredLighting` math, GPU draw test verifying `G-Buffer` -> `light_accum0` -> `pass=0` pixel output, and GUI `egui_kittest` tests for paired pass resolution & jump links.

**Acceptance Scenarios**:

1. **Given** materials in `NativeSpkg` mode resolved with `Lighting::Deferred`, **When** `ddon-render` renders a frame, **Then** lazy `G-Buffer` + `light_accum0` textures accumulate directional/point lighting and feed `tLightAccumulationTexture0` / `tDepthMap` to `pass=0` shaders.
2. **Given** `rModel` or `rMaterial` shader diagnostics in `ddon-gui`, **When** a material uses Light Pre-Pass, **Then** diagnostics show both `pass=1/2` G-buffer and `pass=0` shading **VS #N** / **PS #N** links.

---

### User Story 5 - Conformance Gates, Manual Docs, `.agents/` Prompt Cleanup & 5-Pillar Closure (Priority: P2)

As a maintainer, I want fast conformance rows validating the Wave 1–4 deliverables, synchronized manual documentation polished by `ddon-editor` + `zensical --strict`, cleaned `.agents/agents/*.md` prompts free of stale reconstructor references, and a full verified 5-pillar retrospective before closing Spec `045`.

**Why this priority**: Keeps CI gates, user docs, and workspace tooling aligned with all newly shipped shader features.

**Independent Test**: Full unfiltered `cargo xtask check`, `cargo xtask doc`, `cargo xtask conformance shader`, `cargo xtask site --data-docs D:\ddon-data-s2\docs`, and `zensical build --strict --clean`.

### Edge Cases

- What if an `.spkg` `request_id` already exists in bucket `0` or another bucket when `shader add` runs? `upsert_request` updates in place unless `--fail-if-exists` is given; inserts never overwrite `tables[0]` sentinel.
- What if a shader's `playout` includes an unsupported/exotic `S16`/stream slot or deferred pass fails WGSL validation? Material falls back gracefully to `TechniqueMapped` with an explicit diagnostic reason, never crashing the renderer.
- What if a GPU is absent (`coverage --no-gpu` in CI)? All pure CPU layout/uniform/math unit tests run everywhere; GPU pixel tests live in `crates/ddon-render/tests/draw/` cleanly isolated per binary.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: `ddon-schema::shader::source` and `ddon-cli` provenance MUST partition `Statement::Switch` by `Case`/`Break` arms (`backward_switch`), emit `int4`/`uint4` for integer-only packed cbuffer slots, and pass paired VS entry semantics to PS bridge generation.
- **FR-002**: `ddon-schema::shader_package` MUST provide pure package mutation & PC param synthesis APIs (`shader_index`, `append_program`, `fork_shader_for_request`, `fork_program`, `upsert_request` preserving `tables[0]`/`buckets[0]`, `build_pc_params`, `add_shader_entry`), verified against `sub_12E3200`.
- **FR-003**: `ddon-cli shader` MUST expose `--fork` (`--shader` / `--request-id` / `--effect`) on `replace`, `shader add`, and `shader mfx {inspect, export-json, import-json}`.
- **FR-004**: `ddon-export` and `ddon-render` MUST resolve `SHADER::playout` co-packed vertices via `NativeVertexLayout`, inject `NativeEngineUniformSlots` (`CBScreen`, `CBViewProjection`, `CBAmbient`, zeroed `CBFog`, `CBHDRFactor`, `CBROPTest`, `CBDissolve`, `CBSkinning`, `sLightParam0`), upload non-filtering `Rgba32Float` `tMatrixMap` skinning textures, and decode `0x5`/`0x6`/`0x7` in linear HDR before display blit without breaking `ddon-render`'s zero-workspace-dep architecture edge.
- **FR-005**: `ddon-render` and `ddon-gui` MUST execute DDON's 3-stage Light Pre-Pass (`G-Buffer` → `light_accum0` → `pass=0` final shading) for deferred `NativeSpkg` materials while preserving `Standard` / `TechniqueMapped` parity.
- **FR-006**: All `.agents/agents/*.md` files MUST be cleaned of legacy reconstructor references, manual docs MUST pass `ddon-editor` + `xtask site` + `zensical --strict`, and unfiltered workspace checks/docs/conformance MUST pass at Spec `045` closure.

### Key Entities

- **`NativeVertexLayout`**: Pure `ddon-render` descriptor mapping SM3 vertex locations (`v0..v9`) from `SHADER::playout` slices and hardware decode transforms (`Identity`, `SignedNormToUnorm`, `JointIndices`, `JointWeights`, `Occlusion`, `Constant`).
- **`NativeEngineUniformSlots`**: CTAB register map and frame packer for engine constant buffers (`CBScreen`, `CBViewProjection`, `CBAmbient`, `CBFog`, `CBHDRFactor`, `CBROPTest`, `CBDissolve`, `CBSkinning`, `CBDynamicLighting`).
- **`NativePassKind` / `LightPrePass`**: Forward vs 3-stage Light Pre-Pass (`pass=1`/`pass=2` G-Buffer + `pass=0` shading) descriptor on `NativeShaderBinding`.
- **`BuiltPcParams`**: Reconstructed `resources`, `params`, `param_info`, and `desc` derived purely from compiled VS+PS `CTAB` and `.mfx` `Effect` metadata.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: `shader programs --proven --tier small --client --ctab-align` reaches **`446/446` (`100.0%`) L2 semantic equivalence** with `0` PS `abi-diff`s (`AllTractable + --client >= 99.5%` L2).
- **SC-002**: `shader replace --hlsl --fork` and `shader add` round-trip modified and brand-new `.spkg` shaders with rebuilt `params`/`resources`/`tables`, passing sentinel/lookup invariants on `root.spkg`.
- **SC-003**: `NativeSpkg` `forward/deferred` compatibility across `root.spkg` 3D Material shaders climbs from `~6.2%` to **`>= 85%`** via `playout` packing, engine uniforms, skinning, linear decode, and Light Pre-Pass rendering in `ddon-render` / `ddon-gui`.
- **SC-004**: Unfiltered `cargo xtask check`, `cargo xtask doc`, `cargo xtask conformance shader`, `cargo xtask site`, and `zensical build --strict --clean` pass cleanly with all `.rs` files `<= 800` lines and `.agents/agents/*.md` hygiene complete.
