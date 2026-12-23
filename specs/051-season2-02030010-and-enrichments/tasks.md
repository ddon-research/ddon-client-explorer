---

description: "Task list for Spec 051 — Season 2 (02030010) End-to-End Support & Enrichment Expansion"
---

# Tasks: Season 2 (`02030010`) End-to-End Support & Enrichment Expansion

**Input**: Design documents from `/specs/051-season2-02030010-and-enrichments/`

**Prerequisites**: `plan.md`, `spec.md`

## Phase 1: Setup

- [x] T001 Activate Spec `051` in `.specify/active-specs.json` (when ready to execute), verify `D:\DDON_02030010\nativePC` and `D:\ddon-data-s2\docs` are accessible, and confirm baseline `cargo xtask lint` passes.

---

## Phase 2: User Story 1 — `02030010` Client Audit, `verify` & Format/Shader Parity (Wave 1)

- [x] T002 [US1] Run `ddon-client-explorer verify D:\DDON_02030010\nativePC\rom` and diff archive entries, resource class versions, `rShader2` (`.mfx`), and `rShaderPackage` (`root.spkg`, `launcher.spkg`) against `D:\DDON_02030004\nativePC`; record exact counts and deltas in `specs/051-season2-02030010-and-enrichments/research/02030010-audit.md`.
- [x] T003 [US1] Implement any proven `02030010` version/layout fixes in `crates/ddon-schema/src/` (citing `DDO_v2.3.0_unpacked.exe` / `ddon-data-s2` headers or functions), add synthetic byte-for-byte round-trip `rstest` unit tables in `crates/ddon-schema/tests/it/`, run `cargo xtask schemas --check`, and re-verify `02030010` and `02030004`. *(Zero schema/layout/shader deltas required; `verify --entries` passed `294/294` classes and `304,841/304,841` entries with `0` carried/failures.)*

---

## Phase 3: User Story 2 — `catalog export`, `names export`, Export/Import & GUI Parity on `02030010` (Wave 2)

- [x] T004 [US2] Update `BUILD` / `require_build` in `crates/ddon-client/src/server_catalog.rs` and help/behavior in `crates/ddon-cli/src/catalog.rs` to accept Season 2 builds `02030004` and `02030010` (recording the detected build in `manifest.json`, still refusing non-Season-2 builds); update unit tests in `crates/ddon-client/tests/it/` and `crates/ddon-cli/tests/it/`.
- [x] T005 [US2] Run `catalog export --check`, `names export --check`, and representative `export`/`import` round-trips on `D:\DDON_02030010\nativePC` (models, materials, textures, motions, stages, collisions, GUIs, effects, sounds, fonts, texts, tables) and fix any `02030010`-specific regressions found.
- [x] T006 [US2] Replace the silent `"02030004"` fallback when no `versionlist` is recorded in `crates/ddon-gui/src/edit.rs` and add unit/window test coverage in `crates/ddon-gui/tests/window/`.
- [x] T007 [US2] Add fast named `02030010` conformance rows in `crates/ddon-cli/tests/conformance/` (and `crates/ddon-schema/tests/conformance/` if new version variants were added), gated on `DDON_CLIENT_02030010_DIR` and reporting `unavailable` when unset.

---

## Phase 4: User Story 3 — Deep Enrichment Expansion Across Season 2 (Wave 3)

- [x] T008 [US3] Audit all remaining unenriched (`120`) and partially enriched (`116`) Season 2 resource classes in `crates/ddon-export/src/enrich/` and rank high-ROI targets (quests, enemies, items, stages, NPCs, skills, effects) in `specs/051-season2-02030010-and-enrichments/research/enrichment-audit.md`. *(Enrichers live in `crates/ddon-client/src/enrich/`; census across `297` `r*` schemas: `123 → 139` enriched, `174 → 158` unenriched, `5` deepened, `0` missing `cResPath`.)*
- [x] T009 [US3] Implement the highest-ROI enrichers in `crates/ddon-export/src/enrich/` with deterministic `rstest` unit tables in `crates/ddon-export/tests/it/` (present, absent, and out-of-range IDs); verify `cargo test --locked -q -p ddon-export --all-features --test it` and keep `fields_edits_non_regression_guard_has_zero_opaque_and_meets_floor` green (`opaque == 0`, `editable >= 276`). *(Implemented in `crates/ddon-client/src/enrich/` with `xtask enums` `57 → 63`, `PrioThkTargetPartyFlag`, anchored `rZone` paths, `corepoint_type` `-1` sentinel skip, `enrich_season2.rs` unit tables `309/309`, `ddon-export` `595/595`, Q5 guard `1/1`, `lint` PASS, and `conformance enrich` `99/99`.)*

---

## Phase 5: User Story 4 — Docs Sync, Full Gates & 5-Pillar Closure (Wave 4)

- [x] T010 [US4] Update `docs/developers/architecture/runtime-catalogue.md` and affected pages in `docs/manual/` for `02030010` support and expanded enrichments; polish via `ddon-editor` (`ddon-docs-sync`); verify `cargo xtask site --data-docs D:\ddon-data-s2\docs` and `uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml`.
- [x] T011 [US4] Run full closing gates (`cargo xtask check`, `cargo xtask schemas --check`, touched conformance families with `DDON_CLIENT_DIR` and `DDON_CLIENT_02030010_DIR`, `cargo xtask doc`), clean temporary build/export/IDA outputs, write `specs/051-season2-02030010-and-enrichments/research/retrospective.md` revalidating **docs, tests, performance, tools (`xtask`), and harness/hooks (`.agents/`)**, close `spec.md`, clear `.specify/active-specs.json` to `[]`, and sign-commit (`RETRO-051`).

---

## Backlog

- [x] B3001 [high] VERIFY-051 (`specs/051-season2-02030010-and-enrichments/tasks.md#phase-2`, T002): `02030010` `verify` run and resource/shader diff audit vs `02030004`.
- [x] B3002 [high] SCHEMA-DELTA-051 (`specs/051-season2-02030010-and-enrichments/tasks.md#phase-2`, T003): evidence-backed `ddon-schema` fixes and synthetic tests for any `02030010` deltas *(no deltas needed — 0 failures)*.
- [x] B3003 [high] CATALOG-BUILD-051 (`specs/051-season2-02030010-and-enrichments/tasks.md#phase-3`, T004): lift `02030004`-only lock in `server_catalog` / `catalog export` to support `02030004` and `02030010`.
- [x] B3004 [high] EXPORT-SWEEP-051 (`specs/051-season2-02030010-and-enrichments/tasks.md#phase-3`, T005): `catalog export --check`, `names export --check`, and representative `export`/`import` round-trips on `02030010`.
- [x] B3005 [medium] GUI-BUILD-051 (`specs/051-season2-02030010-and-enrichments/tasks.md#phase-3`, T006): remove silent `"02030004"` fallback in `ddon-gui/src/edit.rs`.
- [x] B3006 [medium] CONF-02030010-051 (`specs/051-season2-02030010-and-enrichments/tasks.md#phase-3`, T007): fast named `DDON_CLIENT_02030010_DIR`-gated conformance rows.
- [x] B3007 [medium] ENRICH-AUDIT-051 (`specs/051-season2-02030010-and-enrichments/tasks.md#phase-4`, T008): audit and rank remaining `120` unenriched / `116` partially enriched Season 2 classes.
- [x] B3008 [medium] ENRICH-IMPL-051 (`specs/051-season2-02030010-and-enrichments/tasks.md#phase-4`, T009): implement high-ROI enrichers with `rstest` unit tables and Q5 guard check.
- [x] B3009 [medium] DOCS-051 (`specs/051-season2-02030010-and-enrichments/tasks.md#phase-5`, T010): sync manual and `runtime-catalogue.md`, polish via `ddon-editor`, verify `xtask site` + `zensical`.
- [x] B3010 [medium] RETRO-051 (`specs/051-season2-02030010-and-enrichments/tasks.md#phase-5`, T011): write `research/retrospective.md` and revalidate docs, tests, performance, tools (`xtask`), and harness/hooks (`.agents/`) at spec end.
