# Feature Specification: Domain Abstractions, Deduplication & Architectural Guards

**Feature Branch**: `main`

**Created**: 2026-12-19

**Status**: Active

**Input**: Focused refactoring requested after Spec `046` closure (and before resuming Spec `045` Wave 4) to eliminate semantic and structural code duplication, replace scattered duplicate enums and anemic domain models with rich domain types and generic/trait-level abstractions, centralize shared utilities, enforce clean semantic business API layers, and add principled, non-restrictive architectural unit tests to prevent future drift.

**Prerequisites**: Spec `046` closed (`ffa2857e`); Spec `045` Waves 4–5 pause until Spec `047` lands.

## User Scenarios & Testing *(mandatory)*

### User Story 1 — Principled Architectural Unit Tests (`Wave 1`, Priority: P1)

As a maintainer, I want non-restrictive automated architectural rules protecting library typed errors, `ddon-render-api`'s zero-dependency contract, UI-free logic submodules in `ddon-gui`, single subprocess adapter ownership (`ddon-client-fs`), raw format magic bans in app crates, and automatic `PATHLESS` coverage for all pure crates — each verified with planted-violation must-fail and must-pass cases.

### User Story 2 — Centralized Enums & Zero-Dep Shared Contracts (`Wave 2`, Priority: P1)

As a library consumer, I want canonical domain enums centralized in their owning layer (`SceneLight`, `CompressedFormat`, `BlendFactor`/`BlendOp`/`BlendEquation`, `MaterialTextureSlot` in `ddon-render-api`; `ParamType`/`KeyMode`/`PoolKind`, `KeyframeMode`, `FillMode`/`CullMode`, `ObjCollisionShapeKind` in `ddon-schema`; serde directly on `ddon-render::{Shading, ShadingTier}`), retiring shadow enums, conflicting magic integers, and manual match mappers.

### User Story 3 — Rich Domain Models & Core Pure Abstractions (`Wave 3`, Priority: P1)

As a contributor, I want behavior living on domain types instead of passive bags of fields (`rMaterial`/`Effect` mutation and state-resolution methods, `ParticleRefs` zero-cost composition removing ~1,000–1,200 LOC of repeated base `REFS` tables, `TypedXfs::index()`/`TypedObject` replacing ad-hoc graph walkers across 3 crates, plus centralized `deps` helpers, `sha256_hex`, `PngPixelSidecar`, `GuiDocument` serde/bundle, and `sound::import_resource`).

### User Story 4 — Unified Stage Engine, Generic App Pipelines & Rich `Scene` (`Wave 4`, Priority: P1)

As a maintainer, I want one canonical `ddon-export::stage::{sidecar, import, scene_meshes}` engine shared by `ddon-cli` and `ddon-gui` (removing ~750–850 LOC and fixing skinned bind-pose drift), generic bundle/lookup/loader pipelines in `ddon-gui` and `ddon-cli` (fixing raw `dir.join(uri)` path-traversal inconsistency), co-located `ddon-render::Scene` draws/images with semantic query methods, and a centralized `PipelineSpec` builder.

### User Story 5 — Full Gates, API Snapshots & Closure (`Wave 5`, Priority: P1)

As a maintainer, I want refreshed `public-api` snapshots for intentional enum/type consolidations, passing unfiltered `check`, `doc`, `release-check`, and `conformance`, a retrospective with concrete metrics, and a clean 5-pillar closure before returning to Spec `045` Wave 4.

## Requirements *(mandatory)*

- **FR-001**: All 6 architectural rules (`NO_STRING_ERROR_API`, `ZERO_DEPS`, `GUI_UI_FREE_MODULES`, `PROCESS_ADAPTER_ONLY`, `no-raw-format-magic-in-apps`, auto-`PATHLESS` for `Layer::Pure`) MUST pass with 0 live violations and include planted-violation must-fail and must-pass tests.
- **FR-002**: `ddon-render-api` MUST remain `std`-only with zero normal/build dependencies and no `workspace-hack`.
- **FR-003**: Duplicated enums, magic integer checks, and manual 1-to-1 mappers across `ddon-schema`, `ddon-client`, `ddon-export`, `ddon-render-api`, `ddon-render`, `ddon-cli`, and `ddon-gui` MUST collapse to one canonical owning definition.
- **FR-004**: Pure binary mutation, XFS graph indexing, stage import/foreign-mesh detection, and glTF/sidecar packaging MUST live in `ddon-schema` / `ddon-client` / `ddon-export`, leaving `ddon-cli` and `ddon-gui` as thin generic adapters.
- **FR-005**: Every `.rs` file stays `<= 800` lines, with zero `unsafe`, zero `#[cfg(test)]` in `src/`, zero provenance wording in comments, and all workspace gates green.

## Success Criteria *(mandatory)*

- **SC-001**: All 6 architectural rules pass in `cargo test -p xtask --test it architecture` and `cargo xtask lint` (with aligned `deny.toml` wrappers).
- **SC-002**: Eliminated ~3,000+ LOC of verified semantic/structural duplication (including `ParticleRefs`, `stage` engine, `TypedXfs`, `platform/import*`, `objects`, `export_io`, `archive_input`, and `PipelineSpec`).
- **SC-003**: Active drifts fixed (`ddon-gui` skinned foreign-mesh check parity, `platform/import.rs` safe relative path reads, conflicting `Rasterizer::cull_mode == 1` interpretation).
- **SC-004**: Unfiltered `RUST_TEST_THREADS=1 cargo xtask check`, `cargo xtask doc`, `cargo xtask public-api --check`, `cargo xtask release-check`, and `cargo xtask conformance` pass before Spec `047` closes.
