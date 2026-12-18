---
description: "Task list for Spec 045: NativeSpkg Full 3D Rendering, .spkg Authoring & 100% Proven Parity"
---

# Tasks: `NativeSpkg` Full 3D Rendering, `.spkg` Authoring & 100% Proven Parity

**Input**: Design documents from `/specs/045-native-shader-rendering-and-authoring/`
**Prerequisites**: `spec.md`, `plan.md`, `research/spec-045-forensics.md`
**Concurrency Rule**: Read-only `ddon-researcher` tasks may run in parallel; execute **strictly ONE `ddon-implementer` at a time** sequentially across waves, with adversarial `ddon-reviewer` before every wave commit.

---

## Phase 1 (Wave 1): `100%` `--tier small --client` Proven `.mfx` Parity (`US1`)

- [x] T001 [US1] Fix `backward_switch` arm/break isolation in `crates/ddon-schema/src/shader/source/bridge_liveness.rs` and `int4`/`uint4` packed cbuffer declarations in `direct3d9.rs` / `bridge_encode.rs` (`TDevelop:0` `176_vs`, `1865_ps`, `2967_ps`) (`B2976`)
- [x] T002 [US1] Pass `paired_entry` (VS entry) for `Stage::Pixel` in `crates/ddon-cli/src/shader/source/proven.rs` and filter PS struct interpolators to exported VS semantics in `bridge.rs` / `bridge_pack.rs` (`TDDMaterialStdEstObj:1/:2` `2230_ps`, `2282_ps`, `2341_ps`, `2939_ps`) (`B2977`)
- [x] T003 [US1] Add unit tests in `crates/ddon-schema/tests/it/`, run `WAVE1-REV-1` adversarial review, and verify `446/446` (`100%`) on `--tier small --client --ctab-align` + `AllTractable` parity (`B2976`, `B2977`)

---

## Phase 2 (Wave 2): `.spkg` Synthesis, Shared-Program Forking & `.mfx` Editing (`US2`)

- [x] T004 [P] [US2] Audit `sub_12E3200` (`02030004.expanded.pe.i64` private copy, deleted afterward) read-only via `idalib` to verify PC `param_info` bits `20..32` and `ShaderInput::crc`, documenting findings in `research/spkg-param-layout.md` (`B2978`)
- [x] T005 [US2] Implement pure `.spkg` mutation & PC param synthesis APIs in `crates/ddon-schema/src/shader_package/` (`shader_index`, `append_program`, `fork_shader_for_request`, `fork_program`, sentinel-safe `upsert_request`, `build_pc_params`, `add_shader_entry`) with unit tests (`B2978`)
- [x] T006 [US2] Implement CLI `shader replace --hlsl --fork` (`--shader` / `--request-id` / `--effect`), `shader add`, and `shader mfx {inspect, export-json, import-json}` with unit tests + `WAVE2-REV-1` adversarial review (`B2979`)

---

## Phase 3 (Wave 3): `NativeSpkg` 3D Viewer Phase 1 — `playout`, Engine Uniforms, Skinning & Linear HDR (`US3`)

- [x] T007 [US3] Replace 6-semantic `map_vertex_attr` with `SHADER::playout`-driven `NativeVertexLayout` in `crates/ddon-export/src/shader_bind.rs` and vertex co-packing in `crates/ddon-render/` (`B2980`)
- [x] T008 [US3] Add `NativeEngineUniformSlots` / `NativeFrameUniforms` (`CBScreen`, `CBViewProjection`, `CBAmbient` SH, `CBFog` zeroing, `CBHDRFactor`, `CBROPTest`, `CBDissolve`, `sLightParam0`), non-filtering `Rgba32Float` `tMatrixMap` GPU skinning (`CBSkinning` + `Renderer::update_pose`), and linear HDR `0x5`/`0x6`/`0x7` decode in `crates/ddon-render/` (`B2980`, `B2981`)
- [x] T009 [US3] Upgrade `crates/ddon-gui/src/handlers/{shader_attach.rs,shader_diag.rs}` (`DrawState` resolution order `0x6->0x0->0x5->0x7`, `Dissolve::Texture->Own`, `Lighting::Deferred->Forward`, frame uniforms + skinning wiring) + `WAVE3-REV-1` adversarial review (`B2981`)

---

## Phase 4 (Wave 4): `NativeSpkg` 3D Viewer Phase 2 — DDON 3-Stage Light Pre-Pass (`US4`)

- [ ] T010 [US4] Implement lazy 3-stage Light Pre-Pass in `crates/ddon-render/` (`pass=1/2` G-buffer pass -> `deferred_light.wgsl` using `FDeferredLightingDecodeNormal` + `FBRDFDeferredLighting` -> `light_accum0` feeding `tLightAccumulationTexture0`/`tDepthMap` into `pass=0` shading) with CPU + GPU pixel tests (`B2982`)
- [ ] T011 [US4] Pair G-buffer (`pass=1/2`) and shading (`pass=0`) bindings in `ddon-export` & `ddon-gui` (`shader_attach.rs`, `shader_diag.rs`) with dual-pass **VS #N** / **PS #N** jumps + `WAVE4-REV-1` adversarial review (`B2983`)

---

## Phase 5 (Wave 5): Conformance Gates, Docs, `.agents/` Hygiene & 5-Pillar Closure (`US5`)

- [ ] T012 [P] [US5] Clean stale reconstructor references from all 10 `.agents/agents/*.md` prompts; add fast non-milestone conformance rows (`TDevelop:0` + `TDDMaterialStdEstObj`, `shader replace --fork` + `shader add`, `NativeSpkg` `playout` + Light Pre-Pass resolution); update manual docs (`shaders.md`, `commands.md`, `inspect-and-translate-shaders.md`, `window.md`) (`B2984`)
- [ ] T013 [P] [US5] Polish updated manual docs via `ddon-editor` (`DOCS-ED-045`), run `cargo xtask site --data-docs D:\ddon-data-s2\docs` and `zensical build --strict --clean` (`B2984`)
- [ ] T014 [US5] Run unfiltered `cargo xtask check`, `cargo xtask doc`, and `cargo xtask conformance shader`; complete mandatory 5-pillar revalidation & improvement pass across **docs, tests, performance, tools (`xtask`), and harness/hooks (`.agents/`)** and write `research/retrospective.md` before closing Spec `045` (`B2985`)

---

## Backlog

- [x] B2976 [high] MFX-SWITCH-INT4 (`specs/045-native-shader-rendering-and-authoring/tasks.md#phase-1` Wave 1, T001, T003): `backward_switch` arm isolation + `int4`/`uint4` packed cbuffer slots.
- [x] B2977 [high] MFX-PS-VS-LINK (`specs/045-native-shader-rendering-and-authoring/tasks.md#phase-1` Wave 1, T002, T003): paired-VS semantic filtering on PS struct interpolators (`446/446` `100%` `small+client`).
- [x] B2978 [high] SPKG-SYNTH-CORE (`specs/045-native-shader-rendering-and-authoring/tasks.md#phase-2` Wave 2, T004–T005): `sub_12E3200` audit + pure `.spkg` fork/add/`build_pc_params`/sentinel-safe table upsert.
- [x] B2979 [high] SPKG-CLI-MFX (`specs/045-native-shader-rendering-and-authoring/tasks.md#phase-2` Wave 2, T006): `shader replace --fork`, `shader add`, and `shader mfx` CLI workflows.
- [x] B2980 [high] RENDER-PLAYOUT (`specs/045-native-shader-rendering-and-authoring/tasks.md#phase-3` Wave 3, T007–T008): `SHADER::playout` `NativeVertexLayout` co-packing + engine uniform injection.
- [x] B2981 [high] RENDER-SKIN-HDR (`specs/045-native-shader-rendering-and-authoring/tasks.md#phase-3` Wave 3, T008–T009): `tMatrixMap` `Rgba32Float` GPU skinning + linear HDR decode + GUI `DrawState` resolution.
- [ ] B2982 [high] RENDER-LPP-CORE (`specs/045-native-shader-rendering-and-authoring/tasks.md#phase-4` Wave 4, T010): 3-stage Light Pre-Pass (`G-Buffer` -> `light_accum0` -> `pass=0`) in `ddon-render`.
- [ ] B2983 [medium] GUI-LPP-DIAG (`specs/045-native-shader-rendering-and-authoring/tasks.md#phase-4` Wave 4, T011): paired `pass=1/2` + `pass=0` binding and diagnostics in `ddon-gui`.
- [ ] B2984 [medium] GATES-DOCS-AGENTS (`specs/045-native-shader-rendering-and-authoring/tasks.md#phase-5` Wave 5, T012–T013): fast conformance gates, `.agents/agents/*.md` cleanup, manual doc sync + `ddon-editor` + `zensical --strict`.
- [ ] B2985 [medium] RETRO-045 (`specs/045-native-shader-rendering-and-authoring/tasks.md#phase-5` Wave 5, T014): full verification, `research/retrospective.md`, and 5-pillar closure (`docs, tests, performance, tools, harness`).
