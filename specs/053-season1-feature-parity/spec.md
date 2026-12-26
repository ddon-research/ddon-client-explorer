# Feature Specification: Season 1 Feature Parity (Stage 3D, Equipment/NPC, Effects, Map/GUI & xtask)

**Feature Branch**: `main`

**Created**: 2026-12-25

**Status**: Closed

**Input**: User description: "Do we still have gaps in supporting all features we support in season 2 for season 1? If yes, create a dedicated spec for it."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Stage 3D Export, Stage Tree/Events/Deps & Map Overlays (Priority: P1)

As a modder or researcher working with a Season 1 (`01010004`–`01020003`) client, I want stage 3D export (`stage export` to glTF), GUI 3D stage placement editing, stage events, stage tree indexing, stage dependency extraction, and field map overlays to work on Season 1 layouts (`rLayout` v82, `rOmParam` v54, `rStageInfo` v74, `rFieldMapData` v9) just as they do on Season 2 (`V117`, `V56`, `V81`, `V18`).

**Why this priority**: Stage inspection, event lookup, map rendering, and 3D export are core Season 2 workflows that currently refuse Season 1 files with `UnsupportedVersion` errors or silently drop stage entries.

**Independent Test**: Run synthetic unit tests for `OmParamTable::V54`, `StageLayout::V82`, `StageInfo::V74`, and `FieldMapData::V9`, plus live `stage export`, `stage events`, `stage deps`, and `map export` against representative `D:\DDON_01010004\nativePC` stages.

**Acceptance Scenarios**:

1. **Given** a Season 1 stage containing `rOmParam` v54 and `rLayout` v82, **When** `stage export` runs, **Then** the stage object table resolves without `ObjectTableError::UnsupportedVersion { version: 54 }` and 3D glTF export succeeds without `StageError::UnsupportedVersion { version: 82 }`.
2. **Given** a Season 1 `rLayout` v82 loaded in the GUI 3D stage view, **When** a user edits placement transforms, **Then** the edit writes back in place preserving version 82.
3. **Given** a Season 1 stage containing `rStageInfo` v74 and `rFieldMapData` v9, **When** stage events, stage tree indexing, stage deps, or `map export` / GUI map overlays run, **Then** `V74` and `V9` are handled alongside `V81` and `V18`.

---

### User Story 2 - `ItemList::V47` Equipment/Model Fields & NPC/Item 3D Parity (Priority: P2)

As a modder inspecting Season 1 items and NPCs, I want `ItemParamV47` equipment/model/color field semantics verified from `PC_01010004` / `D:\ddon-data-s1` (zero guesswork), exposed via additive `ItemList` accessors, and wired into NPC 3D look assembly and GUI item/equipment browsers. I also want `rWarpLocation` v304 `field_04`/`field_08` semantics audited so Season 1 `warp_location` catalogue support is either enabled with evidence or definitively confirmed absent.

**Why this priority**: `ItemList::equipment` and related accessors currently return `None` for Season 1 `V47`, blocking NPC 3D equipment assembly and item/equipment panels in `ddon-gui`.

**Independent Test**: Produce a read-only IDA evidence report under `specs/053-season1-feature-parity/research/`, verify synthetic unit tests for additive `ItemList` accessors and `ddon-export/src/npc/look.rs`, and test GUI/CLI item and NPC lookups on `01010004`.

**Acceptance Scenarios**:

1. **Given** verified `PC_01010004` disassembly for `ItemParamV47` equipment/model/color fields, **When** additive accessors are called on `ItemList::V47`, **Then** they return matching typed equipment data without breaking `0.2.0` public API signatures.
2. **Given** a Season 1 client with `rItemList` v47, **When** `ddon-export` NPC look assembly or `ddon-gui` item/equipment panels read items, **Then** equipment models, icons, and metadata resolve cleanly (after splitting `crates/ddon-gui/src/objects/files.rs` below 800 lines).
3. **Given** verified `PC_01010004` disassembly for `rWarpLocation` v304, **When** evaluating `field_04` and `field_08`, **Then** either `CWarpLocationS1` is updated with evidence to unlock `warp_location` in `server_catalog`, or `warp_location` remains documented as having no key field in v304.

---

### User Story 3 - Effects (`EffectProvider::V16`), Enemies (`CharParamEnemy::V3`), Areas (`AreaInfo::V2S1`) & GUI Build Sync (Priority: P2)

As a GUI or CLI user exploring Season 1 assets, I want `.epv` dependency extraction, effect inspection, 3D effect preview, enemy parameter browsing, area detail lookups, and in-place build switching to work cleanly for Season 1 variants (`EffectProvider::V16`, `CharParamEnemy::V3`, `AreaInfo::V2S1`).

**Why this priority**: These are localized Season 2-only pattern matches across `ddon-client` and `ddon-gui` that silently drop Season 1 data or leave stale catalogue entries after switching builds.

**Independent Test**: Unit tests covering `EffectProvider::V16` deps/inspect/preview, `CharParamEnemy::V3` lookup, `AreaInfo::V2S1` area detail lookup, and `State::sync_build_from_name` catalogue invalidation/reload on committed build change.

**Acceptance Scenarios**:

1. **Given** a Season 1 `rEffectProvider` v16 file, **When** `deps` or the GUI effect inspector / 3D effect preview reads it, **Then** `.efl` and `.e2d` links and preview data resolve cleanly alongside `V20`.
2. **Given** a Season 1 `rCharParamEnemy` v3 or `rAreaInfo` v2 (S1) file, **When** the GUI opens the enemy or area detail panel, **Then** details render without silently dropping the record.
3. **Given** an open client with `BuildShown::Absent`, **When** a user commits a changed build name in the GUI, **Then** `self.game.catalogue` invalidates/reloads cleanly without firing heavy reloads on every keystroke.

---

### User Story 4 - Enrichment Parity, `xtask conformance` Ergonomics & Gated Conformance (Priority: P3)

As a contributor verifying Season 1 changes, I want Season 1 `rTbl2` enrichment rule parity (`CPawnAIActionS1` and audit of remaining S1 record structs), standalone `DDON_CLIENT_S1_DIR` / `DDON_CLIENT_02030010_DIR` execution in `cargo xtask conformance`, and expanded fast named conformance rows in `client_01010004.rs`.

**Why this priority**: Today `cargo xtask conformance client_01010004 season1` refuses to run unless `DDON_CLIENT_DIR` (Season 2) is also set, and `client_01010004.rs` does not yet exercise Season 1 stage export, stage events, `.sti`/`.epv` deps, or NPC/item lookups.

**Independent Test**: Run `cargo xtask conformance client_01010004 season1` with only `DDON_CLIENT_S1_DIR` set (and `DDON_CLIENT_DIR` unset), verifying all new named rows pass and report `unavailable` when `DDON_CLIENT_S1_DIR` is unset.

**Acceptance Scenarios**:

1. **Given** `DDON_CLIENT_S1_DIR` set and `DDON_CLIENT_DIR` unset, **When** `cargo xtask conformance client_01010004 season1` runs, **Then** `xtask` executes those families instead of skipping with `DDON_CLIENT_DIR is not set`.
2. **Given** `DDON_CLIENT_02030010_DIR` set and `DDON_CLIENT_DIR` unset, **When** `cargo xtask conformance client_02030010` runs, **Then** `xtask` executes `client_02030010`.
3. **Given** `DDON_CLIENT_S1_DIR` set, **When** `client_01010004` runs, **Then** fast named rows verify Season 1 `stage export`, `stage events`, `.sti`/`.epv` deps, and NPC/item lookups without any `walked()` call.

---

### User Story 5 - Documentation Sync, Full Gates & 5-Pillar Retrospective (Priority: P3)

As a maintainer closing Spec 053, I want affected documentation synced and polished via `ddon-editor`, all workspace gates green (`schemas --check`, `public-api --check`, `doc`, `check`, conformance), temporary artifacts cleaned, and a 5-pillar retrospective written before closing the spec.

**Why this priority**: Keeps repository docs, API snapshots, test gates, and harness hygiene accurate with Spec 053's changes.

**Independent Test**: `cargo xtask site --data-docs D:\ddon-data-s2\docs`, `uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml`, `cargo xtask check`, `cargo xtask doc`, and `cargo xtask public-api --check` all exit `0`.

**Acceptance Scenarios**:

1. **Given** completed Waves 1–4, **When** `docs/` pages are updated and verified, **Then** `xtask site` and `zensical build --strict --clean` pass with zero broken links or provenance findings.
2. **Given** all gates green, **When** closing Spec 053, **Then** `specs/053-season1-feature-parity/research/retrospective.md` is written before setting `Status: Closed` and clearing `.specify/active-specs.json`.

---

### Edge Cases

- Files nearing the 800-line pin (`crates/ddon-gui/src/objects/files.rs` at 797 lines and `crates/ddon-gui/src/state.rs` at 784 lines) must be split by concept before adding new logic.
- `ItemParamV47` and `CWarpLocationS1` fields must never be renamed or exposed based on guesses; every field mapping requires `PC_01010004` / `D:\ddon-data-s1` evidence.
- Season 1 `rWarpLocation` v304 may genuinely lack a unique `id` field; if so, `server_catalog` must keep refusing it explicitly rather than fabricating keys.
- All Season 2 (`02030004`–`02030010`) behaviors and `0.2.0` public API signatures must remain unchanged (additive changes only).
- Absent Season 1 tables/files (`land_list.lai`, `field_area_list`, `map_spot_data`) remain out of scope because they do not exist in Season 1 client data.
- `cargo xtask conformance` must still strip/honor `unavailable` behavior honestly when the requested client variable is unset.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: System MUST resolve `OmParamTable::V54` in `crates/ddon-client/src/index/stage.rs` and export `StageLayout::V82` in `crates/ddon-export/src/stage.rs` (glTF) without `UnsupportedVersion` errors.
- **FR-002**: GUI 3D stage placement editing (`crates/ddon-gui/src/stage_scene/edit.rs`) MUST support `StageLayout::V82` in place, preserving version 82.
- **FR-003**: Stage events, stage tree indexing, stage deps, and map overlays MUST handle `StageInfo::V74` and `FieldMapData::V9` alongside `V81` and `V18`.
- **FR-004**: `ItemParamV47` equipment/model/color field semantics MUST be verified against `PC_01010004` / `D:\ddon-data-s1` before exposing additive accessors on `ItemList` and wiring them into `ddon-export/src/npc/look.rs` and `ddon-gui` item/equipment views.
- **FR-005**: `rWarpLocation` v304 `field_04`/`field_08` MUST be audited via read-only IDA lookup; update `CWarpLocationS1` only if evidence confirms a key field.
- **FR-006**: `.epv` dependency extraction (`crates/ddon-client/src/deps/effect.rs`) and GUI effect inspector / 3D preview (`crates/ddon-gui/src/handlers/effects.rs`, `effects_3d/asset.rs`) MUST support `EffectProvider::V16`.
- **FR-007**: GUI enemy and area detail lookups MUST handle `CharParamEnemy::V3` and `AreaInfo::V2S1` alongside `V10` and `V2`.
- **FR-008**: `State::sync_build_from_name` MUST invalidate/reload `self.game.catalogue` cleanly when a build change is committed (not on every keystroke).
- **FR-009**: `crates/ddon-client/src/enrich/class_rules.rs` MUST include `CPawnAIActionS1` and cover any other Season 1 `rTbl2` record structs with matching enrichment rules.
- **FR-010**: `cargo xtask conformance` MUST allow running `client_01010004`/`season1` with only `DDON_CLIENT_S1_DIR` set and `client_02030010` with only `DDON_CLIENT_02030010_DIR` set.
- **FR-011**: `crates/ddon-cli/tests/conformance/client_01010004.rs` MUST include fast named rows (zero `walked()`) for Season 1 `stage export`, `stage events`, `.sti`/`.epv` deps, and NPC/item lookups.
- **FR-012**: Every library crate MUST preserve `0.2.0` public API compatibility (strictly additive snapshots).
- **FR-013**: All new multi-version readers, converters, build-range lists, and `xtask` conformance environment tables MUST be structured for season-agnostic extensibility so Season 3 (`03xxxxxx`) can be added without scattering per-version match arms across `ddon-client`, `ddon-export`, `ddon-cli`, `ddon-gui`, or `xtask` (using canonical enum projection methods such as `to_info`, `to_points`, `to_table`, and `to_records`, data-driven build ranges, and a table-driven conformance env map).
- **FR-014**: After Spec 053 implementation completes, run CPU (`cargo xtask profile cpu`) and heap (`cargo xtask profile heap`) profiling passes on representative workloads, compare against prior baselines, record findings in `specs/053-season1-feature-parity/research/retrospective.md`, and remove large temporary `target/profile/` artifacts before closing.

### Key Entities

- **`StageLayout::V82` / `OmParamTable::V54`**: Season 1 stage placement layout and object parameter table used by 3D stage export and placement editing.
- **`StageInfo::V74` / `FieldMapData::V9`**: Season 1 stage metadata and field map overlay data used by stage events, tree indexing, deps, and map export.
- **`ItemList::V47` (`ItemParamV47`)**: Season 1 item catalogue requiring evidence-backed equipment/model/color field mapping.
- **`CWarpLocationS1` (`rWarpLocation` v304)**: Season 1 warp location table currently lacking a named `id` field.
- **`EffectProvider::V16` / `CharParamEnemy::V3` / `AreaInfo::V2S1`**: Season 1 resource variants currently skipped in deps or GUI display panels.
- **`CPawnAIActionS1`**: Season 1 pawn AI action `rTbl2` record struct needing enrichment rule parity.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Zero `UnsupportedVersion` errors when running `stage export` on representative Season 1 stages containing `rOmParam` v54 and `rLayout` v82.
- **SC-002**: `ItemList::V47` equipment accessors and `rWarpLocation` v304 audit cite exact `PC_01010004` functions/offsets with zero guessed fields.
- **SC-003**: `cargo xtask conformance client_01010004 season1` runs and passes cleanly with only `DDON_CLIENT_S1_DIR` set (and reports `unavailable` when unset).
- **SC-004**: No `.rs` file exceeds 800 lines; `cargo xtask check`, `cargo xtask doc`, `cargo xtask public-api --check`, `cargo xtask site`, and `zensical build --strict --clean` all exit `0` with zero API removals.
- **SC-005**: Post-spec CPU (`cargo xtask profile cpu`) and heap (`cargo xtask profile heap`) profiling runs complete cleanly and are documented in `specs/053-season1-feature-parity/research/retrospective.md`.

## Assumptions

- Spec `052-season1-client-support` is closed on `main` (`09fed4d6`), so all Season 1 resource classes already read and write back byte-for-byte (`verify --entries`: `258/258`, `0` findings).
- `D:\DDON_01010004\nativePC` and `D:\ddon-data-s1` remain available locally for read-only IDA verification and live conformance checks.
- No game files, extracted dumps, binaries, or scratch `.rs` files will be committed to the repository.
- Low-CPU/RAM sequential execution caps apply when running builds, tests, and subagents.
- Spec 053 remains `Draft` (`.specify/active-specs.json` stays `[]`) until explicitly activated.
