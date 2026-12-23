# Feature Specification: Season 2 (`02030010`) End-to-End Support & Enrichment Expansion

**Feature Branch**: `main`

**Created**: 2026-12-23

**Status**: Active

**Input**: Complete end-to-end verification and support for the newer Season 2 PC client (`02030010` at `D:\DDON_02030010`), lifting the `02030004`-only lock in `catalog export` (`server_catalog`), verifying `verify`/`conformance`/`names export`/export/import/GUI/shader parity against `02030010`, and expanding high-ROI resource enrichments across the remaining `120` unenriched and `116` partially enriched Season 2 classes.

**Deferred Outside Spec 051**:
- Season 1 client support (`01010004` / `01020003`) → Spec `052`.
- Runtime hook library capture fallback for budget-exhausted shaders (`sShader2::request` / `calcShaderID` → `solved.json`).
- `rMotionList` (`R2`) non-appending import rewrite.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - `02030010` Client Audit, `verify` & Format/Shader Parity (Priority: P1)

As a maintainer and modder targeting the final Season 2 PC build (`02030010`), I want a full read/write-back `verify` run and resource/version diff comparing `D:\DDON_02030010\nativePC` against `D:\DDON_02030004\nativePC`, with any newly introduced version words, added records, or changed layouts closed using `DDO_v2.3.0_unpacked.exe` / `ddon-data-s2` evidence and `rShader2`/`rShaderPackage` parity verified, so every `02030010` file round-trips byte-for-byte.

**Why this priority**: Until `02030010` is verified end-to-end, `SEASON2 = 02030004..=02030010` is only an unverified assumption in `ddon-schema-api`.

**Independent Test**: `ddon-client-explorer verify D:\DDON_02030010\nativePC\rom`, `research/02030010-audit.md` diff report, synthetic unit tests for any newly discovered version/layout deltas, and shader command checks on `02030010`'s `root.spkg`, `launcher.spkg`, and `DDOShaderPackage.mfx`.

**Acceptance Scenarios**:

1. **Given** `D:\DDON_02030010\nativePC`, **When** `verify` and a version/layout diff audit run against `02030004`, **Then** every changed, added, or newly versioned archive/resource class and shader package is recorded in `research/02030010-audit.md` with exact counts and byte diffs.
2. **Given** any layout or version delta uncovered in `02030010`, **When** the owning reader/writer in `ddon-schema` is updated with evidence from `DDO_v2.3.0_unpacked.exe` or `ddon-data-s2`, **Then** `verify` passes with zero new failures or unexplained `Uncited` versions on `02030010` and zero regressions on `02030004`.

---

### User Story 2 - `catalog export`, `names export`, Export/Import & GUI Parity on `02030010` (Priority: P1)

As a server developer, modder, or GUI user working with `02030010`, I want `catalog export` to support both `02030004` and `02030010` instead of refusing `02030010`, `names export` and asset `export`/`import` round-trips verified on representative `02030010` files across every major class family, the hardcoded `"02030004"` fallback in the GUI removed/fixed, and fast named `02030010` conformance rows added, so both Season 2 builds are first-class targets.

**Why this priority**: `server_catalog::require_build` currently hard-rejects `02030010`, blocking server catalogue exports from the newer Season 2 client.

**Independent Test**: `catalog export` and `names export` (with `--check`) on both `02030004` and `02030010`, representative `export`/`import` round-trips on `02030010`, GUI fallback unit test, and `DDON_CLIENT_02030010_DIR`-gated conformance rows (reporting `unavailable` when unset).

**Acceptance Scenarios**:

1. **Given** `D:\DDON_02030010\nativePC`, **When** `catalog export` and `names export` run with `--check`, **Then** both succeed cleanly with the recorded build `02030010` in `manifest.json` while `02030004` output remains unchanged and non-Season-2 builds are still explicitly refused.
2. **Given** representative `02030010` models, materials, textures, motions, stages, collisions, GUIs, effects, sounds, fonts, texts, and tables, **When** exported and imported back, **Then** each succeeds cleanly without version or schema errors, and `crates/ddon-gui/src/edit.rs` no longer silently stamps `"02030004"` when no `versionlist` is recorded.
3. **Given** `DDON_CLIENT_02030010_DIR` unset, **When** the `02030010` conformance rows run, **Then** they report `unavailable` (never passed); when set to `D:\DDON_02030010\nativePC`, all fast named rows pass.

---

### User Story 3 - Deep Enrichment Expansion Across Season 2 (Priority: P2)

As a modder and reverse engineer inspecting exported JSON/YAML documents, I want the remaining `120` unenriched and `116` partially enriched Season 2 resource classes audited and prioritized by modding/gameplay ROI, with high-value enrichers implemented for quests, enemies, items, stages, NPCs, skills, and effects, so exported documents show resolved names and cross-references instead of raw numeric IDs.

**Why this priority**: Enrichers lift readability across both `02030004` and `02030010` simultaneously once format parity is confirmed.

**Independent Test**: `research/enrichment-audit.md` census covering all unenriched/partially enriched classes, deterministic `rstest` unit tables in `ddon-export/tests/it/` for every added enricher, and passing `fields_edits_non_regression_guard_has_zero_opaque_and_meets_floor` (`opaque == 0`, `editable >= 276`).

**Acceptance Scenarios**:

1. **Given** the current `ddon-export::enrich` registry, **When** audited against the full Season 2 class catalogue, **Then** `research/enrichment-audit.md` lists every unenriched/partially enriched class, its unresolved ID fields, target lookup table/message source, and priority tier.
2. **Given** each implemented high-ROI enricher, **When** synthetic documents with present, absent, and out-of-range IDs are enriched, **Then** resolved labels appear deterministically, missing references fail softly as unnamed diagnostics, and existing `02030004`/`02030010` exports remain round-trip safe.

---

### User Story 4 - Documentation Sync, Full Gates & 5-Pillar Closure (Priority: P2)

As a maintainer and reader of the manual, I want `docs/developers/architecture/runtime-catalogue.md` and `docs/manual/` updated for `02030010` end-to-end support and expanded enrichments, polished via `ddon-editor`, all workspace checks and doc gates green, and a full 5-pillar retrospective completed before closing Spec `051`.

**Why this priority**: Keeps documentation, schemas, tests, and tooling aligned with shipped behavior.

**Independent Test**: Unfiltered `cargo xtask check`, `cargo xtask schemas --check`, touched conformance families, `cargo xtask site --data-docs D:\ddon-data-s2\docs`, `zensical build --strict --clean`, `cargo xtask doc`, and `research/retrospective.md`.

**Acceptance Scenarios**:

1. **Given** updated manual and developer docs, **When** `xtask site` and `zensical build --strict --clean` run, **Then** zero broken links, stale diagrams, or provenance violations occur.
2. **Given** all Wave 1–3 changes complete, **When** `research/retrospective.md` is written covering docs, tests, performance, `xtask` tools, and `.agents/` harness/hooks, **Then** Spec `051` closes cleanly with `Status: Closed` and `.specify/active-specs.json` cleared.

---

### Edge Cases

- **Unexplained `02030010` layout deltas:** Any resource whose version word matches `02030004` yet differs structurally must be isolated with an explicit `#[builds(...)]` variant backed by binary evidence — never guessed from a sample.
- **`02030010` absent in CI:** Every conformance test reading `D:\DDON_02030010\nativePC` must gate on `DDON_CLIENT_02030010_DIR` and report `unavailable` when unset.
- **Unlisted build in `catalog export`:** Builds outside Season 2 (`02030004` and `02030010`, e.g. Season 1 or Season 3) must remain explicitly refused until parameterized by a later spec.
- **GUI missing `versionlist`:** Never silently invent `"02030004"` when no build number is recorded; propagate an optional/explicit build state instead.
- **Zero game files committed:** All unit tests synthesize fixtures in memory; no extracted files, binaries, or dumps are committed.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: `D:\DDON_02030010\nativePC` MUST be audited via `verify` and diffed against `02030004`, with all deltas recorded in `specs/051-season2-02030010-and-enrichments/research/02030010-audit.md` and every proven `02030010` layout/version change implemented in `ddon-schema`.
- **FR-002**: `ddon-client::server_catalog` and `ddon-cli::catalog` MUST support both `02030004` and `02030010` (recording the actual build in `manifest.json`) while refusing non-Season-2 builds.
- **FR-003**: Representative `02030010` assets across models, materials, textures, motions, stages, collisions, GUIs, effects, sounds, fonts, texts, tables, and shaders MUST pass `export`/`import` and `names export --check` verification.
- **FR-004**: `crates/ddon-gui/src/edit.rs` MUST stop silently defaulting missing build numbers to `"02030004"`.
- **FR-005**: Fast named `02030010` conformance rows MUST gate on `DDON_CLIENT_02030010_DIR`, reporting `unavailable` when unset, with zero `walked()` calls lacking `#[ignore = "milestone: ..."]`.
- **FR-006**: `ddon-export::enrich` MUST be audited (`research/enrichment-audit.md`) and expanded for prioritized high-ROI gameplay/modding classes with deterministic `rstest` unit tables while keeping `fields_edits_non_regression_guard_has_zero_opaque_and_meets_floor` green (`opaque == 0`, `editable >= 276`).
- **FR-007**: `docs/developers/architecture/runtime-catalogue.md` and `docs/manual/` MUST accurately reflect `02030010` support and expanded enrichments with zero provenance wording, passing `ddon-editor`, `xtask site`, and `zensical build --strict --clean`.

### Key Entities

- **Season 2 Supported Builds**: `02030004` and `02030010` within `ddon-schema-api::SEASON2`, with exact per-build verification status in `02030010-audit.md`.
- **Catalogue Build Policy**: Supported build set checked by `server_catalog::require_build` and written into `manifest.json`.
- **Enrichment Audit Tier**: Prioritized list of unenriched/partially enriched classes mapped to lookup tables and message sources.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: `ddon-client-explorer verify D:\DDON_02030010\nativePC\rom` completes with zero unhandled regressions and every `02030010` vs `02030004` delta documented and resolved (or explicitly catalogued as unsupported gap).
- **SC-002**: `catalog export --check` and `names export --check` pass on both `02030004` and `02030010`, while a non-Season-2 build number is still refused.
- **SC-003**: Fast named `02030010` conformance rows pass when `DDON_CLIENT_02030010_DIR` is set and report `unavailable` when unset.
- **SC-004**: Prioritized high-ROI enrichers reduce the count of unenriched/partially enriched Season 2 classes with measurable before/after tallies recorded in `research/enrichment-audit.md` and `research/retrospective.md`, keeping Q5 guard green (`opaque == 0`, `editable >= 276`).
- **SC-005**: `cargo xtask check`, `cargo xtask schemas --check`, `cargo xtask doc`, `cargo xtask site --data-docs D:\ddon-data-s2\docs`, `zensical build --strict --clean`, and `research/retrospective.md` all pass cleanly with every `.rs` file `<= 800` lines.

## Assumptions

- `D:\DDON_02030010` (`nativePC`, `dlinfo/versionlist`, `DDO_v2.3.0_unpacked.exe`), `D:\DDON_02030004\nativePC`, and `D:\ddon-data-s2\docs` are present locally.
- Existing `ddon-schema-api::SEASON2 = 02030004..=02030010` covers both Season 2 PC builds; no intermediate Season 2 builds need separate conformance folders.
- All changes preserve hexagonal architecture boundaries (`xtask/architecture/crates.tsv`), loose caret dependency versions, signed commits, and zero game files committed.
