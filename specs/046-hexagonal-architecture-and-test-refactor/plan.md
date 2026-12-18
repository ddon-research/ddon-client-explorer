# Implementation Plan: Hexagonal Architecture, DDD & Test Refactoring

**Branch**: `main` | **Date**: 2026-12-18 | **Spec**: [spec.md](spec.md)

## Summary

Execute **5 sequential Hydrogen-orchestrated waves (`Wave A`–`Wave E`)**, strictly **1 `ddon-implementer` at a time**, with adversarial `ddon-reviewer` before every wave commit and a planner milestone step-back between waves. After `Spec 046` lands, resume and finish `Spec 045` Waves 4–5 on top of the cleanly refactored architecture.

1. **Wave A (`T001`–`T002`, `B2986`–`B2987`) — Zero-Crate-Boundary Domain Extraction & Idiomatic Quick Wins:**
   - Centralize `texture::header_format`, `Pass::state_indices`, `Effect::{find_object, patch_matching_object, resolve_input_layout_handles}`, `Package::{stage_and_index, validate_fork_target}`, deduplicate `gpu_to_decoded`, tighten `crates.tsv` & `ddon-gui/Cargo.toml`, rename `resolve_with_lambert_fallback` -> `probe_spkg_binding`, and collapse `BridgeEmitCtx`, `ClientFlag`, `ConstantAccumulator`, `HlslCacheKey`, `RegOutput`/`ErrorStats`, `SlotColorSets`.
2. **Wave B (`T003`–`T004`, `B2988`–`B2989`) — `ddon-render-api` + Shared `FxcRunner` & `ddon-export` Consolidation:**
   - Add pure `std`-only `ddon-render-api` (`crates/ddon-render-api/`, row in `crates.tsv`), share all 12 POD shader/render descriptors across `ddon-export` & `ddon-render`, remove the 203-line `model3d.rs` mapper; extract shared `FxcRunner` into `ddon-client-fs::fxc`; move `probe_spkg_binding` + GLB chunk extraction into `ddon-export`.
3. **Wave C (`T005`–`T006`, `B2990`–`B2991`) — Domain Newtypes, Semantic Naming & Typed Library Errors:**
   - Introduce `ShaderId`, `ObjectHandle`, `ProgramIndex`, `OutputEncode`, `PassType`, `MatrixRows`, unified `ShaderStage`, typed `MaterialShaderDiag` statuses, `DepthState` / domain enums eliminating `struct_excessive_bools`, and typed `thiserror` errors replacing library `Result<_, String>`.
4. **Wave D (`T007`–`T008`, `B2992`–`B2993`) — God-File Separation of Concerns:**
   - Extract pure inspection/table/export cores from `ddon-gui` (`shader_diag.rs`, `material.rs`, `table.rs`, `view2d.rs`, `objects_view.rs`, `export_io.rs`, `event_3d.rs`) and split `ddon-render/src/gpu/frame.rs`.
5. **Wave E (`T009`–`T010`, `B2994`–`B2995`) — Black-Box Equivalence-Class Tests, `ddon-client-test` Consolidation & Real-Client E2E:**
   - Add `ddon-client-test::fixture::{shader, event}` and retire copy-pasted SM3/`CTAB`/`.spkg`/`.mfx`/`mock_fxc` helpers across 33+ files; add real-client SPKG→WGSL→GPU conformance row in `ddon-cli/tests/conformance/shader/`; prune cross-layer duplicates; collapse `shader_hlsl.rs` + 6 wave-named `shader_bridge*.rs` files into domain equivalence-class `rstest` tables; verify full workspace gates (`check`, `doc`, `release-check`, `conformance`), write `research/retrospective.md`, complete 5-pillar closure, and close `Spec 046`.

## Technical Context

**Language/Version**: Rust Edition 2024 (workspace MSRV `1.89`, `rust-toolchain.toml`).  
**Primary Dependencies**: `ddon-schema`, `ddon-client`, `ddon-client-fs`, `ddon-export`, `ddon-render-api` (Wave B), `ddon-render` (`wgpu`), `ddon-cli`, `ddon-gui` (`eframe`/`egui`), `ddon-client-test`.  
**Testing**: `cargo xtask check`, `cargo xtask doc`, `cargo xtask public-api --check`, `cargo xtask release-check`, `cargo xtask conformance` (`DDON_CLIENT_DIR`), `cargo test --locked -q -p xtask architecture`.  
**Constraints**: Zero `unsafe`, zero `unwrap()`/`panic!` in libs, `<= 800` lines per `.rs` file, tests exclusively under `crates/*/tests/`, no provenance wording in Rust comments or `docs/`.

## Constitution Check

- **Hexagonal Architecture (`xtask/architecture/{crates,externals}.tsv`):** Restores strict separation between `pure` domain crates (`ddon-render-api`, `ddon-schema`, `ddon-client`, `ddon-export`), `adapter` crates (`ddon-client-fs`, `ddon-render`), and `app` composition roots (`ddon-cli`, `ddon-gui`).
- **Workspace-Hack & Publishing Isolation:** `ddon-render-api` uses `std`-only (0 external deps, no `workspace-hack`), preserving `ddon-render`'s `workspace-hack` exclusion and `ddon-export`'s crates.io publishability.

## Project Structure

```text
specs/046-hexagonal-architecture-and-test-refactor/
├── spec.md
├── plan.md
├── tasks.md
└── research/
    └── retrospective.md    # Wave E (T010)
```
