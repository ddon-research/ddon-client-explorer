# Implementation Plan: `NativeSpkg` Full 3D Rendering, `.spkg` Authoring & 100% Proven Parity

**Branch**: `main` | **Date**: 2026-12-17 | **Spec**: [spec.md](spec.md)

## Summary

Spec `045` builds on Spec `044` (`9839749c`) and [spec-045-forensics.md](research/spec-045-forensics.md) across **5 sequential Hydrogen-orchestrated waves**:

1. **Wave 1 (`T001`–`T003`, `B2976`–`B2977`) — `100%` Proven `.mfx` Parity (`US1`):**
   - Fix `backward_switch` arm isolation, `int4`/`uint4` packed cbuffer emission, and paired-VS semantic filtering on PS struct interpolators (`TDevelop:0` + `TDDMaterialStdEstObj:1/:2`), reaching `446/446` (`100.0%`) L2 on `--tier small --client --ctab-align` and `479/480` on `AllTractable + --client`.
2. **Wave 2 (`T004`–`T006`, `B2978`–`B2979`) — `.spkg` Synthesis, Forking & `.mfx` Editing (`US2`):**
   - Verify `sub_12E3200` `param_info` bits `20..32` & `ShaderInput::crc` via read-only private IDA copy (`T004`).
   - Implement pure `.spkg` mutation & `build_pc_params` APIs in `ddon-schema` protecting `tables[0]`/`buckets[0]` (`T005`), plus CLI `shader replace --hlsl --fork`, `shader add`, and `shader mfx` (`T006`).
3. **Wave 3 (`T007`–`T009`, `B2980`–`B2981`) — `NativeSpkg` Phase 1 (`US3`):**
   - Implement `SHADER::playout`-driven `NativeVertexLayout` + co-packing (`T007`), `NativeEngineUniformSlots`/`NativeFrameUniforms`, non-filtering `Rgba32Float` `tMatrixMap` GPU skinning, linear HDR target/output-encode decode (`T008`), and expanded `DrawState` + uniform wiring in `ddon-gui` (`T009`).
4. **Wave 4 (`T010`–`T011`, `B2982`–`B2983`) — `NativeSpkg` Light Pre-Pass (`US4`):**
   - Implement DDON's 3-stage Light Pre-Pass (`pass=1/2` G-Buffer → `deferred_light.wgsl` → `pass=0` final shading) in `ddon-render` (`T010`) and pair G-buffer + shading passes/jumps in `ddon-gui` (`T011`).
5. **Wave 5 (`T012`–`T014`, `B2984`–`B2985`) — Conformance Gates, Manual Docs, `.agents/` Prompt Hygiene & 5-Pillar Closure (`US5`):**
   - Clean all 10 `.agents/agents/*.md` prompts, add fast conformance gates, sync manual docs + `ddon-editor` + `zensical --strict`, run unfiltered `check`/`doc`/`conformance shader`, write `retrospective.md`, and complete the 5-pillar pass (`T012`–`T014`).

## Technical Context

**Language/Version**: Rust Edition 2024 (workspace MSRV `1.89`, `rust-toolchain.toml`).  
**Primary Dependencies**: `ddon-schema`, `ddon-client`, `ddon-export`, `ddon-render` (`wgpu`, zero workspace crate deps), `ddon-gui`, `ddon-cli`, Windows Kits `10.0.26100.0\x64\fxc.exe`.  
**Storage**: Read-only client assets `D:\DDON_02030004\nativePC`; read-only private IDA copy (`target/ida/<name>/`) deleted immediately after lookup.  
**Testing**: `cargo xtask check`, `cargo xtask doc`, `cargo xtask conformance shader` (`DDON_CLIENT_DIR`), `cargo test --locked -q`.  
**Target Platform**: Windows x64 (`pwsh`).  
**Constraints**: Zero `unsafe`, zero `unwrap()`/`panic!` in libs, `<= 800` lines per `.rs` file, tests exclusively under `crates/*/tests/`, strictly **1 active implementation subagent at a time**, Hydrogen (`Model: "flash"`) subagents, adversarial review before every wave commit, GPG-signed commits (`git commit -S`, zero `Co-Authored-By:` trailers).

## Constitution Check

- **Hexagonal Architecture (`xtask/architecture/{crates,externals}.tsv`):** `ddon-schema` remains strictly pure (byte/AST models, `.spkg` table/param synthesis, DX9 bridge); `ddon-export` computes `NativeVertexLayout` / `NativeEngineUniformSlots` / paired pass descriptors; `ddon-render` keeps **zero workspace crate dependencies**; `ddon-cli` and `ddon-gui` sit cleanly at adapter/app edges.
- **Code Quality & Limits:** All `.rs` files `<= 800` lines, no `#[cfg(test)]` in `src/`, no provenance/spec/task/date wording in Rust comments or `docs/`.

## Project Structure

### Documentation (this feature)

```text
specs/045-native-shader-rendering-and-authoring/
├── spec.md
├── plan.md
├── tasks.md
└── research/
    ├── spec-045-forensics.md
    ├── spkg-param-layout.md       # Wave 2 (T004)
    └── retrospective.md           # Wave 5 (T014)
```

### Source Code Areas Touched Across Waves

```text
crates/
├── ddon-schema/src/shader/source/{bridge_liveness.rs,direct3d9.rs,bridge.rs,bridge_pack.rs}
├── ddon-schema/src/shader_package/{package.rs,shader.rs,table.rs,synth*}
├── ddon-export/src/{shader_bind*,shader/*}
├── ddon-render/src/{gpu.rs,gpu/*,scene/spkg_binding.rs,deferred_light.wgsl,blit.wgsl}
├── ddon-gui/src/handlers/{shader_attach.rs,shader_diag.rs}
├── ddon-cli/src/shader/{replace.rs,add.rs,mfx.rs,source/proven.rs}
└── .agents/agents/*.md
```
