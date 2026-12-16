# Implementation Plan: HLSL Compatibility, Semantic Equivalence, and DX9 Bridge Parity

**Branch**: `main` | **Date**: 2026-12-16 | **Spec**: [spec.md](spec.md)

## Summary

Spec `043` takes a disciplined, verification-first approach to HLSL compatibility and recompilation accuracy across both `.spkg` SM3 decompilation (`ddon-schema::shader_package::hlsl`) and `.mfx` DX9 bridge lowering (`ddon-schema::shader::source`), centering **L1 (Compile/ABI) + L2 (100% Semantic Output Equivalence) + L3 (Canonical Multi-Diff / Zero Spurious Bloat)** as primary success metrics (tracking L4 raw instruction parity strictly as informational) in service of **full `.spkg` shader replacement/enhancement** and **GUI 3D viewer shader usage mapping**. Rather than chasing `fxc` register/scheduler noise or blind 24-preset `.mfx` guessing, work executes sequentially across **7 waves** (Wave 0 research evaluations first, then Waves 1–4 implementation & closure):

1. **Wave 0 (Research & External Reference Evaluation — `B2949`–`B2950`):**
   - Clone `AndresTraks/HlslDecompiler` to `D:\research\HlslDecompiler` and evaluate its per-component SSA/DAG, idiom matchers, and SM3 control flow (`research/hlsl-decompiler-eval.md`).
   - Audit the newly recovered March `02030004` PC 2.3 IDA database (`D:\research\DDON-binaries\IDA9.5\PC_DDON_2.3_recovery_2026-12-15\02030004\expanded\02030004.expanded.pe.i64`) read-only via a private copy to determine whether any of the 2,140 newly recovered functions expose `sShader2` HLSL writer code or draw-time slot rules (`research/pc-ida-shader-audit.md`).
2. **Wave 1 (`B2951`–`B2953`) — 4-Layer Verification & Baseline Sweep (`US1`):**
   - Implement `sm3::canonical` (fix `predicated` omission, split ABI/`def`/body, inline `def` values, normalize commutative ops & temp/channel alpha-renaming, emit multi-diff buckets + `instr_delta`) and `sm3::eval` (pure-Rust 2×2-quad SM3 VM + analytic mock sampler + seeded differential oracle).
   - Wire L1–L4 reporting + `CTAB.creator`/`CTAB.flags` into `ddon-cli shader hlsl` (`hlsl.json`) and run a full `launcher.spkg` + `root.spkg` baseline sweep to surface any real L2 semantic bugs.
3. **Wave 2a (`B2954`–`B2955`) — High-ROI `.spkg` Bug & Idiom Fixes (`US2`):**
   - Fix all L2 semantic divergences surfaced by Wave 1, plus empirically verified fixes: `breakc` compound loop headers (`659/3,104` shaders), multi-use `rcp`→`/` folding (`~19%` of `root.spkg`), fused-multiplier `sincos` + paired `sincos(v, s, c)`, `mova` rounding, `break`/`breakc` liveness in `temps_dead_after`, unrestricted `normalize`, `class == 2` matrix arrays, and gradient-safe `[branch]`/`[loop]`.
4. **Wave 2b (`B2956`–`B2957`) — Per-Block Def-Use DAG & `.mfx` Comment Enrichment (`US2`):**
   - Introduce a per-basic-block def-use DAG inside `ddon-schema/src/shader_package/hlsl/` (adapting proven ideas from `HlslDecompiler`) so interleaved idioms (`normalize`, `length`, `sqrt`, `div`, `trunc`, `floor`, `sincos`, `pow`, `mul(v, M)`) match cleanly with 0 L2 regressions.
   - Add optional `--effect <DDOShaderPackage.mfx>` comment enrichment to `shader hlsl` (`CB*__packedN.xyzw` field names, `SS*__t*` sampler/texture splits, `playout` `vN` labels).
5. **Wave 3a–3b (`B2958`–`B2959`) — Table-Proven `.mfx` Harness & DX9 Bridge Transforms (`US3`):**
   - Feed `shader_reach` (`177` hits) + `shader_enum` (`370+` hits) directly into `shader programs --package` for exact `(technique, pass, States, RequestHead) -> (vs_idx, ps_idx)` differential testing.
   - Empirically derive and implement Capcom's 6 DX9 bridge transforms (`VPOS + 0.5`, `fScreenHalfPixelOffset`, `texture_crc` decode, `encode_targets` RT encode, `playout` `IEF_*` vertex decode, and VS→PS interpolator packing + `SQ_SYSTEM` / `CBUFFER` defaults).
6. **Wave 3c (`B2960`, optional/integrated) — CTAB + `SHADER::resources` Reverse Mapping & Recovered Draw Rules (`US3`):**
   - Map unhashed `root.spkg` programs back to `.mfx` candidates using `CTAB` globals/samplers + `SHADER::resources` handles (plus any newly recovered PC draw-state slot rules from Wave 0).
7. **Wave 4 (`B2961`–`B2962`) — Conformance Gates, Documentation, Retrospective & 5-Pillar Closure (`US4`):**
   - Add fast non-milestone conformance tests asserting L1+L2 on `launcher.spkg` + stratified `root.spkg` sample, update `docs/manual/{features/shaders.md,reference/commands.md}` via `ddon-editor` + `xtask site` + `zensical build --strict --clean`, run `cargo xtask check` + `cargo xtask doc` + `cargo xtask conformance shader`, write `research/retrospective.md`, and complete the 5-pillar revalidation & improvement pass.

## Technical Context

**Language/Version**: Rust Edition 2024 (workspace MSRV `1.89`, `rust-toolchain.toml`).  
**Primary Dependencies**: `ddon-schema` (pure crate: `glam`, `thiserror`), `ddon-client`, `ddon-cli` (`rayon`, `which`, `serde_json`), Windows Kits `10.0.26100.0\x64\fxc.exe` (fast default) & DirectX SDK June 2010 `9.29.952.3111\x64\fxc.exe` (exact CTAB oracle), `zensical` via `uv`.  
**Storage**: Read-only client files under `D:\DDON_02030004\nativePC`; external reference clone at `D:\research\HlslDecompiler`.  
**Testing**: `cargo xtask check` (unit/coverage/lint/deny/hakari/architecture, no client dir), `cargo xtask doc`, `cargo xtask conformance shader` (`DDON_CLIENT_DIR=D:\DDON_02030004\nativePC`).  
**Target Platform**: Windows x64 (`pwsh` / Git Bash).  
**Project Type**: Multi-crate Rust workspace (hexagonal architecture).  
**Performance Goals**: `sm3::eval` + `sm3::canonical` full `root.spkg` (`3,104` programs) sweep in `< 3s`; non-milestone conformance shader suite `< 15s`.  
**Constraints**: Zero `unsafe`, zero `unwrap()`/`panic!` in libs, max 800 lines per `.rs` file, tests exclusively under `crates/*/tests/`, strictly **1 active implementation subagent at a time**, debug-only inner-loop verification, worktree `--target-dir C:/Users/morph/.cargo/xtask-<tag>`.  
**Scale/Scope**: `36` programs in `launcher.spkg`, `3,104` programs in `root.spkg`, `70` techniques / `300` pass programs in `DDOShaderPackage.mfx`.

## Constitution Check

- **Hexagonal Architecture (`xtask/architecture/{crates,externals}.tsv`):** Pure SM3 evaluator (`sm3::eval`), canonicalizer (`sm3::canonical`), decompiler DAG (`shader_package::hlsl`), and `.mfx` DX9 bridge lowering (`shader::source`) live in `ddon-schema` (zero `std::fs`/`std::env`/`std::process`, zero new crates). CLI `fxc` orchestration, `--effect` loading, and `shader_reach`/`shader_enum` wiring stay in `ddon-cli` / `ddon-client`.
- **Code Quality & Limits:** `unsafe_code = "forbid"`, no `unwrap`/`panic!` in library code, `<= 800` lines per `.rs` file (split `eval`, `canonical`, `dag` cleanly into focused modules), `#[cfg(test)]` forbidden in `src/`.
- **Documentation & Signing:** No provenance/research-log wording in `docs/` or code comments; signed commits (`git commit -S`, zero `Co-Authored-By:` trailers); private-copy-only IDA access.

## Project Structure

### Documentation (this feature)

```text
specs/043-hlsl-recompilation-accuracy/
├── spec.md
├── plan.md
├── tasks.md
└── research/
    ├── baseline-forensics.md
    ├── hlsl-decompiler-eval.md
    ├── pc-ida-shader-audit.md
    └── retrospective.md
```

### Source Code (repository root)

```text
crates/
├── ddon-schema/src/shader_package/
│   ├── sm3.rs                  # fix Instruction::predicated equality
│   ├── sm3/canonical.rs        # L3 section-split ABI/def/body canonical multi-diff
│   ├── sm3/eval.rs             # L2 pure-Rust 2x2-quad SM3 VM + differential oracle
│   ├── sm3/eval/ops.rs         # L2 opcode execution table (~52 SM3 ops + mock sampler)
│   └── hlsl/{,dag.rs,idiom.rs,rounding.rs,schedule.rs,statement.rs}
├── ddon-schema/src/shader/source/
│   └── {direct3d9.rs,expression.rs,program.rs,signature.rs,vertex_wrap.rs,wrapper.rs}
├── ddon-schema/tests/it/
│   └── {shader_hlsl.rs,shader_verify.rs,shader_d3d9_lowering.rs}
├── ddon-cli/src/shader/
│   └── {disasm.rs,hlsl.rs,source.rs,source/specialize.rs}
└── ddon-cli/tests/conformance/shader.rs
```
