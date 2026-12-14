# Implementation Plan: Deep Enrichment Parity, Complete MFX/SPKG Shader Decompilation, and Technique-Mapped 3D Rendering

**Branch**: `main` | **Date**: 2026-12-13 | **Spec**: [spec.md](spec.md)

## Summary

Spec `042` drives full depth across enrichment parity with `ddon-extractor`, MFX/SPKG shader compilation & decompilation accuracy, and technique-mapped + Native SPKG rendering in `ddon-render` and `ddon-gui`, executed across **9 strictly sequential waves** (**1 active subagent at a time**, debug-only `--changed` / filtered conformance checks during development, full gates at spec end):

1. **Wave 1 (`B2930`–`B2931`) — Core GMD Tables & Cross-Field Enrichment Engine:** Add the 3 missing Season 2 GMD tables (`CLAN_FURNITURE_LAYOUT_NAME`, `PARAMETER`, `EVENT_NAME`) and implement `stage_id`, `rMsgSet` group/message serials, and cross-field `(job_id, skill_no)` lookups in `ddon-client/src/enrich*`.
2. **Wave 2 (`B2932`–`B2933`) — Missing Season 2 Classes & Derived Index/Structural Metadata:** Cover all missing Season 2 classes (`rAIFSM` 16 remaining nodes, `rAbilityList`, `rAIPawn*`, `rAISensor`, `rAreaMasterRankData`, `rMagic*`, `rNavigationMesh`, `rPartnerPawnTalk`, `rWeaponOffset`, clan furniture), remaining partial class fields, and derived inline annotations (`Level`, `ItemIndex`, `EnemyNo`, `StageId`, `PathCRC`, `ResourceName`, `QualityName`, `PitchOrLinearSize`).
3. **Wave 3 (`B2934`–`B2935`) — Fix All `51 / 300` MFX `fxc` Compile Failures & Function-Slot Matching:** Eliminate `X5622`/`X5631`/`X5629`/`X3014`/`X4579`/`X3548`/`X3000`/`X4541`/`X4000`/`X4501` errors in `ddon-schema/src/shader/source/` and add function-slot / draw-state specialization matching against `.spkg`.
4. **Wave 4 (`B2936`–`B2937`) — `.spkg` HLSL `def` Ordering & Algebraic/Intrinsic Idiom Reconstruction:** Cut the `1,749` `the operands of def` diffs and add DX9 `nrm`/`lrp`/`cmp`/`dp3+mad`/`rsq+rcp` reconstruction in `ddon-schema/src/shader_package/hlsl/`.
5. **Wave 4b (`B2947`–`B2948`) — Performance Profiling & Code/Test Optimization:** Run a read-only `ddon-researcher` profiling pass (`research/perf-profile.md`) over runtime hot paths (`enrich`, `shader`, `export`, `render`, `cli`) and `xtask` test/link bottlenecks (pure-CPU `ddon-render` tests split across binaries, redundant conformance parses, subprocess CLI tests, slow inner loops), then land measured code & test optimizations before Waves 5–9.
6. **Wave 5 (`B2938`–`B2939`) — Material State, Technique & Multi-UV Extraction Pipeline:** Propagate MFX technique names, `BlendEquation`, depth test/write, cull flags, `TEXCOORD_1`, terrain vertex-alpha layers, skin SSS, detail/tattoo, and water/grass material states cleanly from `ddon-export` / `ddon-gui` scene builders into `ddon-render::Scene`.
6. **Wave 6 (`B2940`–`B2941`) — Technique-Mapped Multi-Pipeline Renderer (`Tier 1`):** Build explicit `(BlendMode, DepthWrite, CullMode)` + per-family WGSL shaders in `ddon-render` mapping all `70` MFX techniques across all 6 rendering use-case families (filtering shadow/deferred/proxy passes cleanly).
7. **Wave 7 (`B2942`–`B2943`) — Native `.spkg` Naga-WGSL Viewport Pipeline (`Tier 2`):** Wire `sShader2::calcShaderID` + `ddon-export::shader::translate` + DX9 constant/sampler uniform packing + cached `wgpu::RenderPipeline` execution in `ddon-render`, with clean fallback to Tier 1 on multi-target/deferred passes.
8. **Wave 8 (`B2944`) — GUI Use-Case Mapping & Inspector Diagnostics:** Wire `Standard / Technique-Mapped / Native SPKG` selection across `view3d`, `objects`, and `stage_scene`, and expose technique, draw pass, VS/PS `.spkg` indices, and active tier/fallback details in the **Inspector**.
9. **Wave 9 (`B2945`–`B2946`) — Documentation Sync, Retrospective & Final Validation:** Update manual feature/reference docs, run `ddon-editor`, `cargo xtask site`, `zensical build --strict --clean`, `cargo xtask check`, `cargo xtask doc`, and `cargo xtask conformance enrich shader model stage`, then run a full end-of-spec retrospective plus revalidation/improvement pass across docs, tests, performance, tools (`xtask`), and harness/hooks (`.agents/`) before closing Spec `042`.

## Technical Context

- **Language / Toolchain:** Rust Edition 2024 (workspace MSRV `1.89`, `rust-toolchain.toml`), `wgpu` + `naga`, `glam`, `egui`, `fxc.exe` (`Windows Kits\10\bin\10.0.26100.0\x64\fxc.exe`), `zensical` via `uv`.
- **Execution Constraints:**
  - Strictly **1 active subagent at a time**; Gemini 4 Hydrogen (`inherit`) / Neon (`pro`) only.
  - Debug-only builds and `cargo xtask check --changed` / `cargo xtask conformance <family>` during development waves; reserve `--release` strictly for spec-end performance/milestone verification if requested.
  - Worktree builds use `--target-dir C:/Users/morph/.cargo/xtask-<tag>` (cleaned on landing).
  - Never read/write `C:\ddon-dwarf-reconstructor-rust`.

## Constitution Check

- **Hexagonal Architecture (`xtask/architecture/{crates.tsv,externals.tsv}`):** Pure format/decompilation/semantic rules stay in `ddon-schema`; client rule/table enrichment stays in `ddon-client`; scene/glTF extraction & Naga WGSL translation stay in `ddon-export`; GPU pipelines stay in `ddon-render`; UI controls and diagnostics stay in `ddon-gui`. Pass pre-translated WGSL modules and flat constant/sampler descriptors into `ddon-render` so `ddon-render` never acquires a dependency on `ddon-client`.
- **Code Quality & Limits:** Zero `unsafe`, zero `unwrap()`, zero `panic!`, max 800 lines per `.rs` file, tests placed exclusively in `crates/*/tests/it/` and `tests/conformance/` (no `#[cfg(test)]` in `src/`).
- **Documentation & Signing:** British spelling and present-tense prose in `docs/` (zero task/backlog IDs or provenance notes), checked by `xtask site` and `zensical build --strict --clean`. All commits on `main` GPG-signed (`git commit -S`) with zero `Co-Authored-By:` trailers.

## Project Structure

```text
specs/042-enrichment-shader-depth/
├── spec.md
├── plan.md
├── tasks.md
└── research/
    ├── enrichment-inventory.md
    ├── shader-decompile-inventory.md
    └── gui-shader-mapping.md

crates/
├── ddon-client/src/enrich{,.rs,/paths.rs,/rules.rs,/enum_rules.rs,/derived.rs}
├── ddon-schema/src/shader/source/{direct3d9.rs,expression.rs,program.rs,signature.rs}
├── ddon-schema/src/shader_package/hlsl/{,statement.rs,idiom.rs}
├── ddon-export/src/{model/,stage/,shader.rs}
├── ddon-render/src/{gpu.rs,gpu/,plan.rs,plan/,scene.rs,scene/,shader.wgsl,shaders/}
└── ddon-gui/src/{model3d.rs,stage_scene/,objects/,view3d/}
```
