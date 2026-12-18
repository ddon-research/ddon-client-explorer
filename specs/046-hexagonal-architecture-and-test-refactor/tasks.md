---
description: "Task list for Spec 046: Hexagonal Architecture, DDD Separation & Black-Box Test Refactor"
---

# Tasks: Hexagonal Architecture, DDD & Test Refactoring

**Prerequisites**: `spec.md`, `plan.md`
**Concurrency Rule**: Strictly **ONE `ddon-implementer` at a time** sequentially per wave, with adversarial `ddon-reviewer` (`Model: "inherit"`, Helium) before every wave commit.

---

## Wave A: Zero-Crate-Boundary Domain Extraction & Idiomatic Quick Wins (`US1`)

- [x] T001 [US1] Centralize pure domain helpers (`ddon_schema::texture::header_format`, `Pass::state_indices`, `Effect` lookup/patch/input-layout handles, `Package` stage/fork validation), deduplicate `gpu_to_decoded` in `ddon-gui`, and tighten `crates.tsv` + `ddon-gui/Cargo.toml` (`B2986`)
- [x] T002 [US1] Apply idiomatic Rust & naming quick wins (`probe_spkg_binding`, `BridgeEmitCtx`, shared `ClientFlag` in `ddon-cli`, `ConstantAccumulator`, `HlslCacheKey`, `RegOutput`/`ErrorStats`, `SlotColorSets`) + `WAVEA-REV-1` adversarial review (`B2987`)

## Wave B: `ddon-render-api` + Shared `FxcRunner` & `ddon-export` Consolidation (`US2`)

- [x] T003 [US2] Create `ddon-render-api` (`pure`, `std`-only, 0 ext deps), wire `ddon-export` + `ddon-render` to shared POD types, update `crates.tsv` / `release-check`, and delete `model3d.rs`'s 203-line manual DTO mapper (`B2988`)
- [x] T004 [US2] Extract shared `FxcRunner` adapter into `ddon-client-fs::fxc`, move GLB chunk extraction & `probe_spkg_binding` into `ddon-export`, delete app-layer copies in `ddon-gui`/`ddon-cli`, + `WAVEB-REV-1` review (`B2989`)

## Wave C: Domain Newtypes, Semantic Naming & Typed Library Errors (`US3`)

- [x] T005 [US3] Introduce semantic domain types (`ShaderId`, `ObjectHandle`, `ProgramIndex`, `OutputEncode`, `PassType`, `MatrixRows`, unified `ShaderStage`, `DepthState`, typed `MaterialShaderDiag`) resolving `struct_excessive_bools` and naming collisions (`B2990`)
- [x] T006 [US3] Replace `Result<_, String>` across library crates (`ddon-schema`, `ddon-client`, `ddon-export`, `ddon-render`) with typed `thiserror` error enums + `WAVEC-REV-1` adversarial review (`B2991`)

## Wave D: God-File Separation of Concerns (`US4`)

- [x] T007 [US4] Decompose `ddon-gui` god-files (`shader_diag.rs`, `material.rs`, `table.rs`, `view2d.rs`, `objects_view.rs`, `export_io.rs`, `event_3d.rs`) separating pure logic from egui presentation (`B2992`)
- [x] T008 [US4] Decompose `ddon-render/src/gpu/frame.rs` & `scene/build.rs` into focused submodules + `WAVED-REV-1` adversarial review (`B2993`)

## Wave E: Black-Box Equivalence-Class Tests, Test Kit & 5-Pillar Closure (`US5`)

- [ ] T009 [US5] Consolidate shader/SM3/`CTAB`/`.spkg`/`.mfx`/`mock_fxc` & event/audio fixtures into `ddon-client-test`, delete cross-layer duplicates (~3,500+ LOC), add real-client SPKG→WGSL→GPU conformance row, and reorganize `shader_hlsl.rs` + wave-named `shader_bridge*.rs` into `rstest` equivalence-class tables (`B2994`)
- [ ] T010 [US5] Run `WAVEE-REV-1`, unfiltered `cargo xtask check`, `doc`, `public-api --check`, `release-check`, and `conformance`, complete 5-pillar pass (`docs, tests, performance, tools, harness`) + `research/retrospective.md`, and close Spec `046` (`B2995`)

---

## Backlog

- [x] B2986 [high] ARCH-DOMAIN-LEAKS (`specs/046-hexagonal-architecture-and-test-refactor/tasks.md#wave-a` Wave A, T001): Centralize `TEX\0`, `Pass::states`, `Effect`, `Package` helpers, dedup `gpu_to_decoded`, tighten `crates.tsv`.
- [x] B2987 [high] ARCH-IDIOMS-A (`specs/046-hexagonal-architecture-and-test-refactor/tasks.md#wave-a` Wave A, T002): `BridgeEmitCtx`, `ClientFlag`, `ConstantAccumulator`, `HlslCacheKey`, `probe_spkg_binding`.
- [x] B2988 [high] ARCH-RENDER-API (`specs/046-hexagonal-architecture-and-test-refactor/tasks.md#wave-b` Wave B, T003): `ddon-render-api` shared pure contract eliminating 13 mirrored DTOs & 203-line `model3d.rs` glue.
- [x] B2989 [high] ARCH-ADAPTERS (`specs/046-hexagonal-architecture-and-test-refactor/tasks.md#wave-b` Wave B, T004): Shared `FxcRunner` in `ddon-client-fs`, centralized GLB/`probe_spkg_binding` in `ddon-export`.
- [x] B2990 [high] ARCH-NEWTYPES (`specs/046-hexagonal-architecture-and-test-refactor/tasks.md#wave-c` Wave C, T005): Semantic newtypes/enums & `struct_excessive_bools` elimination.
- [x] B2991 [high] ARCH-TYPED-ERRORS (`specs/046-hexagonal-architecture-and-test-refactor/tasks.md#wave-c` Wave C, T006): Replace library `Result<_, String>` with typed `thiserror` enums.
- [x] B2992 [medium] ARCH-GUI-SPLIT (`specs/046-hexagonal-architecture-and-test-refactor/tasks.md#wave-d` Wave D, T007): Separate pure domain cores from egui views in `ddon-gui` god-files.
- [x] B2993 [medium] ARCH-RENDER-SPLIT (`specs/046-hexagonal-architecture-and-test-refactor/tasks.md#wave-d` Wave D, T008): Decompose `ddon-render/src/gpu/frame.rs` & `scene/build.rs`.
- [ ] B2994 [high] TEST-EQUIV-CONSOL (`specs/046-hexagonal-architecture-and-test-refactor/tasks.md#wave-e` Wave E, T009): `ddon-client-test` shader/event fixtures, real SPKG GPU conformance, `rstest` equivalence-class tables.
- [ ] B2995 [medium] RETRO-046 (`specs/046-hexagonal-architecture-and-test-refactor/tasks.md#wave-e` Wave E, T010): Full gate verification, `research/retrospective.md`, and 5-pillar closure.
