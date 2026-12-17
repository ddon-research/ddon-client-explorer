---
description: "Task list for Spec 044: MFX DX9 Parity Closure, HLSL Replacement & GUI Integration"
---

# Tasks: `.mfx` DX9 Parity Closure, HLSL Shader Replacement & GUI Shader Integration

**Input**: Design documents from `/specs/044-mfx-parity-and-shader-workflows/`
**Prerequisites**: `spec.md`, `plan.md`, `research/open-gaps-forensics.md`
**Concurrency Rule**: Read-only `ddon-researcher` tasks may run in parallel; execute **strictly ONE `ddon-implementer` at a time** sequentially across waves.

## Phase 1 (Wave 1): Quick High-ROI PS+VS Bridge Closure (`US1`)

- [x] T001 [P] [US1] Audit `sub_12E4D50` (`02030004.expanded.pe.i64` private copy, deleted afterward) read-only via `idalib` to map all 14 `FOutputEncode*` indices (`{1,2,3,7,8,11,13}`) and confirm CTAB global ordering rules (`B2964`)
- [x] T002 [US1] Fix CTAB global ordering in `crates/ddon-schema/src/shader/source/` (`direct3d9.rs` object-ID order, keep `__invsize` inline, preamble-first + scalar `fScreenHalfPixelOffset`, pre-order call collection) (`B2965`)
- [x] T003 [US1] Fix PS+VS bridge bugs (`INTRINSIC_CLIP = 14`, `float : VFACE < 0.0`, unbound `crc == 0` -> `Texture::values`, `COLOR0` first in `__BRIDGE_PS_*`, `PC_DECODE_MODES` `0x0a` `DEPTH24`, `float4` zero-padded `TEXCOORD#` VS outputs, remaining `FOutputEncode*` indices from `T001`) with unit tests + adversarial review (`B2966`)
- [x] T004 [US1] Re-measure `--proven --tier {small,tier1}` and `--tier small --client` and record Wave 1 delta in `research/open-gaps-forensics.md` (`B2966`)

---

## Phase 2 (Wave 2): Array Compaction, `playout` Instancing/Joints & CTAB-Aligned `sm3::eval` (`US1`)

- [x] T005 [US1] Implement `texcoord[N]` live-prefix compaction (`TRadialBlurFilter:0/1`), pack-before-prune interpolator retention (`TGUI:0`, `TImagePlaneFilter:0`, `1477_vs`/`1721_ps`), and `enc=0xa` dead PS return + `CBROPTest__packed0.z` bias (`B2967`)
- [x] T006 [US1] Fix `playout` VS input defaults (`ISI.instance_color = float4(1,1,1,1)`, `VERTEXCOLOR = float3(0,0,0)`), `pl=36/69` `POSITION0.w` packed joint (`floor(v0.w * 32768.0)`), and semantic-order multi-stream `v#` handling (`B2968`)
- [x] T007 [US1] Add optional `CTAB`-name-aligned binding mode (`BindingMode::ByCtabName`) to `crates/ddon-schema/src/shader_package/sm3/eval.rs` and `shader programs --proven`, run adversarial review, and record Wave 2 scorecard (`B2969`)

---

## Phase 3 (Wave 3): End-to-End HLSL Shader Replacement & `.spkg` Polish (`US2`)

- [ ] T008 [US2] Implement `shader replace --hlsl` (and `shader compile` verification helper) in `crates/ddon-cli/src/shader/` compiling edited `.hlsl` with original `CTAB.flags` / `/Zpr`, enforcing L1 ABI parity (`--force` override), reporting L2 semantic + L3 canonical diffs, and patching `.spkg` (`B2970`)
- [ ] T009 [US2] Wire `Replace with HLSL...` (async compile + L1/L2 verification preview) into `crates/ddon-gui/src/handlers/shader.rs` (`B2970`)
- [ ] T010 [US2] Harden `annot.rs` against trailing-`\` Phase-2 line-splicing and add guarded `mul(v, M)` matrix-multiply reconstruction in `hlsl/dag.rs` (gated on `3,140/3,140` 100% L1+L2 across `launcher.spkg` + `root.spkg`), followed by adversarial review (`B2971`)

---

## Phase 4 (Wave 4): `shader_reverse` Phase 2 & GUI 3D Viewer / Inspector Integration (`US3`)

- [ ] T011 [US3] Upgrade `crates/ddon-client/src/shader_reverse/` scoring (`req_res ∪ best_variant`, separate VS/PS `CTAB`, `encode_target_hints`, SM3 semantic/opcode flags) and verify Top-1/Top-3/MRR gain (`B2972`)
- [ ] T012 [US3] Wire `decompile_with_effect` (enriched HLSL when `.mfx` is loaded) and `shader_reverse` candidate techniques/passes/slots into `ddon-gui` `.spkg` Inspector (`B2973`)
- [ ] T013 [US3] Upgrade 3D Viewer `NativeSpkg` resolution & diagnostics in `crates/ddon-gui/src/handlers/shader_diag.rs` and `crates/ddon-render/` (`resolve_spkg_binding_with_textures`, real skinning weights, `fScreenHalfPixelOffset` zeroing, jump-to-program links) + adversarial review (`B2973`)

---

## Phase 5 (Wave 5): Conformance Gates, Manual Docs, Cleanups & 5-Pillar Closure (`US4`)

- [ ] T014 [P] [US4] Split `conformance/shader/mod.rs` (`795/800`) and `shader_reach.rs` (`785/800`); add fast conformance rows for proven `.mfx` parity, `shader replace --hlsl` round-trip, and `NativeSpkg` texture resolution (`B2974`)
- [ ] T015 [P] [US4] Update manual docs (`shaders.md`, `commands.md`, `inspect-and-translate-shaders.md`, `window.md` as needed), polish via `ddon-editor`, build site + `zensical --strict`, silence `workspace-hack` unused-dep warnings, and apply safe `.agents/` hook fixes (`B2974`, `B2975`)
- [ ] T016 [US4] Run full verification (`cargo xtask check`, `cargo xtask doc`, `cargo xtask conformance shader`), write `specs/044-mfx-parity-and-shader-workflows/research/retrospective.md`, and complete the mandatory end-of-spec revalidation, check, and improvement pass across **docs, tests, performance, tools (`xtask`), and harness/hooks (`.agents/`)** before closing Spec `044` (`B2975`)

---

## Backlog

- [x] B2964 [medium] MFX-IDA-ENC (`specs/044-mfx-parity-and-shader-workflows/tasks.md#phase-1` Wave 1, T001): read-only `sub_12E4D50` audit for remaining 7 `FOutputEncode*` indices.
- [x] B2965 [high] MFX-CTAB-ORD (`specs/044-mfx-parity-and-shader-workflows/{spec.md#us1,tasks.md#phase-1}` Wave 1, T002): object-ID global order, inline `__invsize`, preamble + scalar `fScreenHalfPixelOffset`.
- [x] B2966 [high] MFX-PS-QUICK (`specs/044-mfx-parity-and-shader-workflows/{spec.md#us1,tasks.md#phase-1}` Wave 1, T003–T004): `INTRINSIC_CLIP = 14`, `float : VFACE`, `Texture::values`, `COLOR0` struct-first, `DEPTH24` `0x0a`, `float4` `TEXCOORD#`, remaining `encode_targets`.
- [x] B2967 [high] MFX-PACK-LIVENESS (`specs/044-mfx-parity-and-shader-workflows/{spec.md#us1,tasks.md#phase-2}` Wave 2, T005): `texcoord[N]` compaction, pack-before-prune, `enc=0xa` depth bias.
- [x] B2968 [high] MFX-PLAYOUT-INST (`specs/044-mfx-parity-and-shader-workflows/{spec.md#us1,tasks.md#phase-2}` Wave 2, T006): `ISI.instance_color`/`VERTEXCOLOR` defaults, `pl=36/69` `POSITION0.w` joint unpack, multi-stream `v#`.
- [x] B2969 [medium] SM3-EVAL-CTAB (`specs/044-mfx-parity-and-shader-workflows/{spec.md#us1,tasks.md#phase-2}` Wave 2, T007): CTAB-name-aligned `sm3::eval` mode + Wave 2 scorecard.
- [ ] B2970 [high] HLSL-REPLACE-1 (`specs/044-mfx-parity-and-shader-workflows/{spec.md#us2,tasks.md#phase-3}` Wave 3, T008–T009): `shader replace --hlsl` CLI + GUI HLSL compile/verify/patch workflow.
- [ ] B2971 [medium] SPKG-POLISH-1 (`specs/044-mfx-parity-and-shader-workflows/{spec.md#us2,tasks.md#phase-3}` Wave 3, T010): `annot.rs` trailing-`\` hardening + `mul(v, M)` idiom recovery at `100%` L1+L2.
- [ ] B2972 [high] REVERSE-PHASE2 (`specs/044-mfx-parity-and-shader-workflows/{spec.md#us3,tasks.md#phase-4}` Wave 4, T011): `req_res ∪ best_variant` + per-stage CTAB + `encode_targets`/SM3 scoring.
- [ ] B2973 [high] GUI-SHADER-WIRE (`specs/044-mfx-parity-and-shader-workflows/{spec.md#us3,tasks.md#phase-4}` Wave 4, T012–T013): `decompile_with_effect` + `shader_reverse` in Inspector; `resolve_spkg_binding_with_textures` + skinning weights + `fScreenHalfPixelOffset` + program jump in 3D viewer.
- [ ] B2974 [medium] GATES-DOCS-044 (`specs/044-mfx-parity-and-shader-workflows/{spec.md#us4,tasks.md#phase-5}` Wave 5, T014–T015): file splits, fast conformance rows, manual doc sync + `zensical --strict`.
- [ ] B2975 [medium] RETRO-044 (`specs/044-mfx-parity-and-shader-workflows/tasks.md#phase-5` Wave 5, T015–T016): write `research/retrospective.md` and revalidate, check, and improve docs, tests, performance, tools (`xtask`), and harness/hooks (`.agents/`) before closing Spec `044`.
