# Implementation Plan: `.mfx` DX9 Parity Closure, HLSL Shader Replacement & GUI Shader Integration

**Branch**: `main` | **Date**: 2026-12-17 | **Spec**: [spec.md](spec.md)

## Summary

Spec `044` builds directly on Spec `043` ([open-gaps-forensics.md](research/open-gaps-forensics.md)) to close every empirically diagnosed `.mfx` -> `root.spkg` bridge gap, ship the end-to-end HLSL shader editing & `.spkg` replacement workflow (`shader replace --hlsl` + GUI), upgrade `shader_reverse` Phase-2 precision, wire Spec `043`/`044` capabilities into the GUI `.spkg` Inspector and 3D viewer, and pay down file-size/manifest/hook tech debt across **5 sequential Hydrogen-orchestrated waves**:

1. **Wave 1 (`T001`–`T004`, `B2964`–`B2966`) — Quick High-ROI PS+VS Bridge Closure (`US1`):**
   - Audit `sub_12E4D50` (`this+134166`) read-only via private copy to map all 14 `FOutputEncode*` indices (`{1,2,3,7,8,11,13}`) + verify CTAB ordering (`T001`).
   - Implement CTAB `.mfx` object-ID ordering, inline `__invsize`, preamble + scalar `fScreenHalfPixelOffset`, pre-order call collection, `INTRINSIC_CLIP = 14`, `float : VFACE < 0.0`, unbound `crc == 0` -> `Texture::values`, `COLOR0` struct-first, `PC_DECODE_MODES` `0x0a` `DEPTH24`, `float4` zero-padded `TEXCOORD#`, and remaining `FOutputEncode*` indices (`T002`–`T004`).
2. **Wave 2 (`T005`–`T007`, `B2967`–`B2969`) — Array Compaction, `playout` Instancing/Joints & CTAB-Aligned `sm3::eval` (`US1`):**
   - Implement `texcoord[N]` live-prefix compaction, pack-before-prune interpolator retention, `enc=0xa` depth bias (`CBROPTest__packed0.z`), `ISI.instance_color` / `VERTEXCOLOR` defaults, `pl=36/69` `POSITION0.w` packed joints, multi-stream `v#`, and optional CTAB-name-aligned `sm3::eval` mode (`T005`–`T007`).
3. **Wave 3 (`T008`–`T010`, `B2970`–`B2971`) — HLSL Shader Replacement Workflow & `.spkg` Polish (`US2`):**
   - Implement `shader replace --hlsl` (CLI) + **Replace with HLSL...** (GUI) gated on L1 ABI compatibility + L2/L3 verification; harden `annot.rs` trailing `\` and add guarded `mul(v, M)` matrix-multiply reconstruction (`T008`–`T010`).
4. **Wave 4 (`T011`–`T013`, `B2972`–`B2973`) — `shader_reverse` Phase 2 & GUI 3D Viewer / Inspector Integration (`US3`):**
   - Upgrade `shader_reverse` (`req_res ∪ best_variant`, separate VS/PS `CTAB`, `encode_target_hints`, SM3 flags); wire `decompile_with_effect` + `shader_reverse` into `.spkg` Inspector; wire `resolve_spkg_binding_with_textures`, skinning weights, `fScreenHalfPixelOffset` zeroing, and program jumps into `ddon-gui` / `ddon-render` (`T011`–`T013`).
5. **Wave 5 (`T014`–`T016`, `B2974`–`B2975`) — Conformance Gates, Manual Docs, Cleanups & 5-Pillar Closure (`US4`):**
   - Split `conformance/shader/mod.rs` (`795/800`) and `shader_reach.rs` (`785/800`), add proven/`replace --hlsl`/`NativeSpkg` conformance rows, update manual docs + `ddon-editor` + `zensical --strict`, silence `workspace-hack` unused-dep warnings, clean `.agents/` hooks, run full `check`/`doc`/`conformance shader`, write `retrospective.md`, and complete the 5-pillar pass (`T014`–`T016`).

## Technical Context

**Language/Version**: Rust Edition 2024 (workspace MSRV `1.89`, `rust-toolchain.toml`).  
**Primary Dependencies**: `ddon-schema` (pure: `glam`, `thiserror`), `ddon-client`, `ddon-export`, `ddon-render` (`wgpu`), `ddon-gui`, `ddon-cli`, Windows Kits `10.0.26100.0\x64\fxc.exe`, `zensical` via `uv`.  
**Storage**: Read-only client assets `D:\DDON_02030004\nativePC`; external references `D:\research\{HlslDecompiler,hlsl-docs}`.  
**Testing**: `cargo xtask check` (no client dir), `cargo xtask doc`, `cargo xtask conformance shader` (`DDON_CLIENT_DIR`), `cargo test --locked -q`.  
**Target Platform**: Windows x64 (`pwsh` / Git Bash).  
**Project Type**: Multi-crate Rust workspace (hexagonal architecture).  
**Constraints**: Zero `unsafe`, zero `unwrap()`/`panic!` in libs, `<= 800` lines per `.rs` file, tests exclusively under `crates/*/tests/`, strictly **1 active implementation subagent at a time**, Hydrogen (`Model: "flash"`) subagents, adversarial review before every wave commit, GPG-signed commits (`git commit -S`, no `-n`, no `Co-Authored-By:`).

## Constitution Check

- **Hexagonal Architecture (`xtask/architecture/{crates,externals}.tsv`):** Pure bridge/eval/decompiler changes stay in `ddon-schema`; `shader_reverse` Phase-2 stays in `ddon-client`; `fxc` execution & file IO stay in `ddon-cli` / `ddon-gui` handlers; GPU pipeline & shader bindings stay in `ddon-render`.
- **Code Quality & Limits:** `unsafe_code = "forbid"`, no `unwrap`/`panic!` in library crates, `<= 800` lines per `.rs` file (proactively split `conformance/shader/mod.rs` and `shader_reach.rs`), `#[cfg(test)]` forbidden in `src/`.
- **Documentation & Signing:** No provenance/history/dates in `docs/` or code comments; signed commits (`git commit -S`, zero `Co-Authored-By:`); private-copy-only IDA access.

## Project Structure

### Documentation (this feature)

```text
specs/044-mfx-parity-and-shader-workflows/
├── spec.md
├── plan.md
├── tasks.md
└── research/
    ├── open-gaps-forensics.md
    └── retrospective.md
```

### Source Code Areas Touched Across Waves

```text
crates/
├── ddon-schema/src/shader/source/{direct3d9.rs,program.rs,bridge*.rs,expression.rs}
├── ddon-schema/src/shader_package/{sm3/eval*,hlsl/{annot.rs,dag.rs,rounding.rs}}
├── ddon-client/src/{shader_reverse/*,shader_reach/*}
├── ddon-render/src/scene/spkg_binding.rs
├── ddon-gui/src/{handlers/shader.rs,handlers/shader_diag.rs,export_io/shader_io.rs}
├── ddon-cli/src/shader/{replace.rs,source/proven.rs}
└── ddon-cli/tests/conformance/shader/
```
