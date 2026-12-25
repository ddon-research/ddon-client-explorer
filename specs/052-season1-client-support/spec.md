# Feature Specification: Season 1 Client Support (`01010004` / `01020003`)

**Feature Branch**: `main`

**Created**: 2026-12-23

**Status**: Closed

**Input**: Add build-aware support for the Dragon's Dogma Online Season 1 client (`D:\DDON_01010004.7z` plus existing research assets in `D:\ddon-data-s1`: `PC_01010004`, `PC_Benchmark`, `PS4_00020004`, `PS4_01000006`, `PS4_01020003`, `client/01010004*.csv`, and `research/01020003/r<Type>-pattern.cpp`), covering container/key verification, `SEASON1` `BuildRange`, DTI/`rTbl2` alignment, evidence-backed schema version variants, export/import & shader adapters, optional multi-season `server_catalog`/`names`, and gated conformance tests.

**Deferred Outside Spec 052**:
- Season 2 (`02030010`) end-to-end verification & enrichment expansion → Spec `051`.
- Season 3 client support (`03040008`).
- Full PS4 Season 1 extraction/verification beyond schema-level alignment unless a Season 1 PS4 dump is supplied.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Season 1 Extraction, Container/Key Audit & Resource Census (Priority: P1)

As a reverse engineer exploring Season 1 assets, I want `D:\DDON_01010004.7z` extracted outside the repository, its `.arc` container `DATA_VERSION` and Blowfish key verified against `D:\ddon-data-s1\binaries\PC_01010004`, and a full read/round-trip census cross-checked with `D:\ddon-data-s1\client\01010004*.csv`, so we know exactly which resource classes already work unchanged, which carry older version words, and which changed layout under the same version word.

**Why this priority**: Every schema, shader, and exporter decision depends on an accurate census rather than guesses.

**Independent Test**: `specs/052-season1-client-support/research/season1-census.md` classifying 100% of Season 1 extensions/classes and verifying `.arc` decryption/readback (plus synthetic container unit tests if a Season 1 key or header version differs).

**Acceptance Scenarios**:

1. **Given** `D:\DDON_01010004.7z` extracted locally outside the repository, **When** container headers and Blowfish cipher keys are tested against `D:\ddon-data-s1\binaries\PC_01010004`, **Then** archives open cleanly (or a build-selected cipher/version path is added with unit tests).
2. **Given** all Season 1 archives and `D:\ddon-data-s1\client\01010004*.csv`, **When** the read/round-trip census runs, **Then** every class is classified into (a) unchanged layout, (b) older version word (`VersionStatus::Uncited`), or (c) same version word with differing layout, with exact counts recorded in `research/season1-census.md`.

---

### User Story 2 - `SEASON1` `BuildRange`, DTI/`rTbl2` Alignment & Core Schema Variants (Priority: P1)

As a library consumer reading Season 1 files through `ddon-schema`, I want a `SEASON1` `BuildRange`, widened `#[builds(...)]` annotations on classes proven unchanged across Seasons 1 and 2, aligned DTI class hashes and `rTbl2` schemas, and evidence-backed Season 1 version enum variants (never guessed from samples), so Season 1 files read and write back byte-for-byte without spurious `OtherBuild` or `Uncited` outcomes.

**Why this priority**: Clean typed parsing and byte-for-byte round-trips in `ddon-schema` unlock all downstream export, GUI, and catalogue workflows.

**Independent Test**: Synthetic `rstest` unit tables in `ddon-schema-api/tests/it/` and `ddon-schema/tests/it/` testing `SEASON1` build ranges, `VersionStatus`, and byte-for-byte round-trips for every added Season 1 version variant, plus `cargo xtask tbl2 --check` / `cargo xtask dti --check` where applicable and zero Season 2 regressions.

**Acceptance Scenarios**:

1. **Given** classes proven identical in layout between Season 1 and Season 2, **When** `SEASON1` is added to `ddon-schema-api/src/build.rs` and `#[builds(...)]` is widened, **Then** reading those classes with a Season 1 `ClientBuild` returns `VersionStatus::Expected` instead of `OtherBuild`.
2. **Given** classes whose Season 1 layout differs (citing `PC_01010004` binaries or `D:\ddon-data-s1\research\01020003/r<Type>-pattern.cpp`), **When** typed Season 1 version variants are added, **Then** every variant round-trips byte-for-byte in synthetic `rstest` tables and leaves Season 2 variants unchanged.

---

### User Story 3 - Season 1 Export/Import Adapters & Shader Pipeline (Priority: P1)

As a modder and graphics researcher exporting Season 1 assets, I want `ddon-export` (`model`, `material`, `texture`, `motion`, `stage`, `zone`, `collision`, `gui`, `effect`, `sound`, `font`, `document`) and the shader pipeline (`rShader2`, `rShaderPackage`, `shader_bind`/`shader_reach`/`shader_solve`) extended for Season 1 version variants, so representative Season 1 files export and import cleanly.

**Why this priority**: Unlocks practical editing, 3D viewing, and shader inspection of Season 1 assets.

**Independent Test**: Synthetic unit tests in `ddon-export/tests/it/` and `ddon-client/tests/it/` for every newly added Season 1 match arm and shader version, plus end-to-end export → import verification on representative Season 1 assets.

**Acceptance Scenarios**:

1. **Given** each newly added Season 1 version variant in `ddon-schema`, **When** exported and imported through `ddon-export`, **Then** every exporter handles it cleanly without falling through to panics or unsupported-version errors.
2. **Given** Season 1 `.mfx` and `.spkg` files, **When** read and written back (and inspected via `shader` commands where applicable), **Then** earlier shader package/effect version variants are parsed accurately with Season 2 `V33`/`V36` behavior unchanged.

---

### User Story 4 - Multi-Season `server_catalog`, `names export` & Gated Conformance (Priority: P2)

As a Season 1 server or tooling developer, I want `server_catalog` and `names export` extended (building on Spec `051`) to support Season 1 tables/names where compatible, plus fast named conformance rows gated on `DDON_CLIENT_S1_DIR`, so Season 1 stays continuously verifiable without slowing CI or requiring game files in git.

**Why this priority**: Prevents Season 1 regressions once initial support lands.

**Independent Test**: Unit tests for Season 1 catalogue/names build selection and `DDON_CLIENT_S1_DIR`-gated conformance rows (reporting `unavailable` when unset, passing when set).

**Acceptance Scenarios**:

1. **Given** a Season 1 client folder, **When** `names export` and compatible `catalog export` tables run, **Then** they produce deterministic output stamped with the Season 1 build number (unsupported Season-1-only/changed tables explicitly reported).
2. **Given** `DDON_CLIENT_S1_DIR` unset, **When** Season 1 conformance rows run, **Then** they report `unavailable` (never passed); when set to the extracted `01010004` folder, all fast named rows pass.

---

### User Story 5 - Documentation Sync, Full Gates & 5-Pillar Closure (Priority: P2)

As a user and maintainer, I want `docs/developers/architecture/{context.md,runtime-catalogue.md}` and `docs/manual/` updated to document Season 1 support scope and known differences, polished via `ddon-editor`, all workspace checks and doc gates green, and a full 5-pillar retrospective before closing Spec `052`.

**Why this priority**: Clearly communicates Season 1 support boundaries to users and verifies workspace hygiene.

**Independent Test**: Unfiltered `cargo xtask check`, `cargo xtask schemas --check`, `cargo xtask doc`, touched conformance families, `cargo xtask site --data-docs D:\ddon-data-s2\docs`, `zensical build --strict --clean`, and `research/retrospective.md`.

**Acceptance Scenarios**:

1. **Given** updated docs and diagrams, **When** `xtask site` and `zensical build --strict --clean` run, **Then** zero errors, stale diagrams, or provenance strings appear.
2. **Given** all Waves 1–4 complete, **When** `research/retrospective.md` is written covering docs, tests, performance, `xtask` tools, and `.agents/` harness/hooks, **Then** Spec `052` closes cleanly with `Status: Closed` and `.specify/active-specs.json` cleared.

---

### Edge Cases

- **Same version word, different binary layout:** Never silently overwrite Season 2's layout — disambiguate explicitly by build range (`#[builds(...)]`) backed by `PC_01010004` / `ddon-data-s1` evidence.
- **Different Blowfish key or `.arc` header version:** Keep Season 2 `Cipher::pc()` intact and add explicit build/season selection only if proven necessary by `PC_01010004`.
- **Missing Season 1 client in CI:** Conformance rows gate strictly on `DDON_CLIENT_S1_DIR` and report `unavailable` when unset.
- **Zero game files committed:** Extracted `01010004` files stay strictly outside `d:\ddon-client-explorer`; tests write synthetic fixtures only.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: `D:\DDON_01010004.7z` MUST be extracted outside the repository, its `.arc` `DATA_VERSION` and cipher key verified against `D:\ddon-data-s1\binaries\PC_01010004`, and every resource class classified in `specs/052-season1-client-support/research/season1-census.md`.
- **FR-002**: `ddon-schema-api::build` MUST define a `SEASON1` `BuildRange`, and unchanged classes in `ddon-schema` MUST widen `#[builds(...)]` so Season 1 reads return `VersionStatus::Expected`.
- **FR-003**: Every Season 1 format/shader variant added in `ddon-schema` MUST cite Season 1 binary or `D:\ddon-data-s1` pattern evidence, preserve Season 2 byte-for-byte round-trips, and ship synthetic `rstest` round-trip unit tables in `tests/it/`.
- **FR-004**: `ddon-schema/src/dti_names.rs` and `rTbl2` schemas (`xtask/src/tbl2.rs`) MUST be checked and aligned against `D:\ddon-data-s1` without breaking Season 2 definitions.
- **FR-005**: `ddon-export` exporters and `ddon-client::shader_*` MUST handle newly added Season 1 version variants cleanly.
- **FR-006**: `ddon-client::server_catalog` and `names` MUST support Season 1 where compatible (building on Spec `051`'s multi-build catalogue work), and fast named Season 1 conformance rows MUST gate on `DDON_CLIENT_S1_DIR` (no `walked()` without `#[ignore = "milestone: ..."]`).
- **FR-007**: `docs/` MUST document Season 1 support boundaries with zero provenance wording, passing `ddon-editor`, `xtask site`, and `zensical build --strict --clean`.

### Key Entities

- **`SEASON1` (`BuildRange`)**: Season 1 build range covering `01010004` through `01020003` (verified against `dlinfo/versionlist` during Wave 1).
- **Season 1 Census (`season1-census.md`)**: Per-class classification into unchanged, older version word, or changed layout under the same version word.
- **Build-Gated Conformance Row**: Named conformance test reading `DDON_CLIENT_S1_DIR` and reporting `unavailable` when unset.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: `research/season1-census.md` classifies 100% of resource classes/extensions in `01010004`, with exact before/after read and byte-for-byte round-trip counts.
- **SC-002**: Unchanged classes return `VersionStatus::Expected` under `SEASON1`, and every implemented Season 1 version variant passes synthetic byte-for-byte round-trip tests with zero Season 2 regressions.
- **SC-003**: Representative Season 1 models, materials, textures, motions, stages, collisions, GUIs, effects, sounds, fonts, texts, tables, and shaders export and import cleanly.
- **SC-004**: Fast named Season 1 conformance rows pass when `DDON_CLIENT_S1_DIR` is set and report `unavailable` when unset.
- **SC-005**: `cargo xtask check`, `cargo xtask schemas --check`, `cargo xtask doc`, `cargo xtask site --data-docs D:\ddon-data-s2\docs`, `zensical build --strict --clean`, and `research/retrospective.md` all pass cleanly with every `.rs` file `<= 800` lines.

## Assumptions

- `D:\DDON_01010004.7z` and `D:\ddon-data-s1` (`binaries/PC_01010004`, `client/01010004*.csv`, `research/01020003/`) are available locally.
- Spec `051` should land first (or its multi-build `server_catalog` design should be reused) to avoid conflicting edits in `crates/ddon-client/src/server_catalog.rs`.
- Existing hexagonal architecture boundaries, loose caret versions, signed commits, and zero-game-files-in-git invariants apply throughout.
