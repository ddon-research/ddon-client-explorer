# Feature Specification: Hexagonal Architecture, DDD Separation & Black-Box Equivalence-Class Test Refactor

**Feature Branch**: `main`

**Created**: 2026-12-18

**Status**: Active

**Input**: Aggressive architectural and test-suite refactoring requested after Spec 045 Wave 3 to eliminate domain leaks into `app` crates (`ddon-gui`, `ddon-cli`), eliminate the 13 mirrored DTOs across `ddon-export`/`ddon-render`/`ddon-gui`, decompose god-files, reduce `#[expect]` and stringly-typed error debt, and overhaul the test suite around black-box equivalence-class `rstest` tables, shared `ddon-client-test` fixtures, real-flow integration tests, and real-client GPU/E2E conformance.

**Prerequisites**: Spec `045` Waves 1–3 (`7fe0a8f0`, `5a190e20`, `ae567efc`); Spec `045` Wave 4 (Light Pre-Pass) pauses until Spec `046` lands so Wave 4 builds cleanly on the refactored architecture.

## User Scenarios & Testing *(mandatory)*

### User Story 1 — Zero-Crate-Boundary Domain Extraction & Idiomatic Quick Wins (`Wave A`, Priority: P1)

As a maintainer, I want duplicated domain parsers (`rTexture` header format, `mfx::Pass::states`, `Effect` object lookup/patching, `Package` fork target validation, `gpu_to_decoded`), stale manifest edges, and mechanical `#[expect]` hotspots (`bridge.rs` context, shared CLI `--client` flag, `constants.rs` accumulator, `proven.rs` key struct) cleaned up in place with zero public API breaks.

### User Story 2 — Shared Pure Rendering Contract (`ddon-render-api`) & Adapter Consolidation (`Wave B`, Priority: P1)

As a workspace architect, I want a tiny `std`-only pure crate (`ddon-render-api`) holding shared shader/render POD value objects (eliminating all 12+1 mirrored DTOs between `ddon-export` and `ddon-render` and ~203 lines of `ddon-gui/src/model3d.rs` conversion glue while keeping `ddon-render` free of `workspace-hack` and heavy deps), alongside one shared `FxcRunner` adapter in `ddon-client-fs` and centralized GLB/`probe_spkg_binding` extraction in `ddon-export`.

### User Story 3 — Domain Newtypes, Semantic Naming & Typed Library Errors (`Wave C`, Priority: P1)

As a library consumer, I want domain concepts modeled as semantic newtypes/enums (`ShaderId`, `ObjectHandle`, `ProgramIndex`, `OutputEncode`, `PassType`, unified `ShaderStage`, `MatrixRows`, `DepthState`) instead of bare primitives and `Option<String>`/`&'static str` status fields, and typed `thiserror` errors replacing `Result<_, String>` across library crates.

### User Story 4 — God-File Separation of Concerns (`Wave D`, Priority: P2)

As a contributor, I want pure domain/inspection logic cleanly separated from egui/GPU presentation inside oversized files (`shader_diag.rs`, `material.rs`, `table.rs`, `view2d.rs`, `objects_view.rs`, `export_io.rs`, `event_3d.rs`, `ddon-render/src/gpu/frame.rs`) so each module owns one cohesive responsibility well below the 800-line ceiling.

### User Story 5 — Black-Box Equivalence-Class Tests, Shared Test Kit & Real-Client E2E (`Wave E`, Priority: P1)

As a maintainer, I want shared shader/MFX/SPKG/SM3/CTAB/`mock_fxc` and event/audio fixture builders consolidated into `ddon-client-test`, superfluous cross-layer duplicates pruned, wave-fragmented/non-parameterized tests collapsed into `rstest` black-box equivalence-class tables, brittle `Debug`-string UI assertions replaced with typed state checks, and a real-client SPKG→WGSL→GPU conformance test added in `ddon-cli/tests/conformance/` replacing synthetic-WGSL drift.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Pure binary format logic (`rTexture` header format, `mfx::Pass::states`, `Effect` object lookup/patching, `Package` stage/fork validation) MUST live exclusively in `ddon-schema` / `ddon-export` with zero copies in `ddon-gui` or `ddon-cli`.
- **FR-002**: Shared shader/render POD descriptors (`ddon-export` ↔ `ddon-render`) MUST live in a `std`-only pure crate (`ddon-render-api`) with zero external dependencies, keeping `ddon-render` free of `workspace-hack` and deleting manual field-by-field mapping in `ddon-gui/src/model3d.rs`.
- **FR-003**: External tool execution (`fxc.exe`) and GLB chunk extraction MUST each have one canonical implementation (`ddon-client-fs::fxc` and `ddon-export::gltf_read`), with zero duplicates in `ddon-gui` or `ddon-cli`.
- **FR-004**: Core domain concepts (shader IDs, `SO_HANDLE`, program/shader indices, output encode modes, draw/pass types, depth/bool states, library error enums) MUST use semantic newtypes/enums and typed `thiserror` errors rather than bare integers or `Result<_, String>`.
- **FR-005**: Test fixtures (SM3 assembler, CTAB builder, `.spkg`/`.mfx`/`mock_fxc`, event/audio builders) MUST live in `ddon-client-test`, cross-layer duplicates MUST be pruned, unit tests MUST use black-box `rstest` equivalence tables, and real-client GPU SPKG execution MUST be covered by conformance tests under `DDON_CLIENT_DIR`.

### Key Entities

- **`ddon-render-api`**: Pure, `std`-only shared shader/render binding contract crate.
- **`FxcRunner`**: Single OS subprocess adapter in `ddon-client-fs` used by both `ddon-cli` and `ddon-gui`.
- **`ddon-client-test::fixture::{shader, event}`**: Shared deterministic test fixture builders across all test suites.

## Success Criteria *(mandatory)*

- **SC-001 (Zero App-Layer Binary Parsers & Single `fxc` Runner)**: `ddon-gui` contains zero `TEX\0`, GLB chunk, `Pass::states`, or duplicate `fxc.exe` implementations, and zero duplicate `gpu_to_decoded`.
- **SC-002 (DTO Consolidation)**: `ddon-export` and `ddon-render` share canonical pure value objects via `ddon-render-api`, eliminating the 203-line manual mapper in `model3d.rs`, with `cargo test -p xtask architecture` 100% green.
- **SC-003 (Code Hygiene & API Safety)**: Substantial reduction in `too_many_arguments`, `option_option`, `struct_excessive_bools`, and library `Result<_, String>`; every `.rs` file `<= 800` lines; `cargo xtask check`, `cargo xtask doc`, `cargo xtask public-api --check` (or explicit snapshots), and `cargo xtask conformance` all pass.
- **SC-004 (Black-Box Test Discipline)**: Duplicated fixture builders across 33+ test files consolidated into `ddon-client-test`, wave-named shader test files reorganized into equivalence-class `rstest` tables, and at least one real-client SPKG→WGSL→GPU draw conformance row green under `DDON_CLIENT_DIR`.
