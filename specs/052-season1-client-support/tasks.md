---

description: "Task list for Spec 052 — Season 1 Client Support (01010004 / 01020003)"
---

# Tasks: Season 1 Client Support (`01010004` / `01020003`)

**Input**: Design documents from `/specs/052-season1-client-support/`

**Prerequisites**: `plan.md`, `spec.md`

## Phase 1: Setup

- [x] T001 Activate Spec `052` in `.specify/active-specs.json` (when ready to execute), extract `D:\DDON_01010004.7z` outside the repository (e.g. `D:\DDON_01010004`), and confirm `D:\ddon-data-s1` assets are readable.

---

## Phase 2: User Story 1 — Extraction, Container/Key Audit & Resource Census (Wave 1)

- [x] T002 [US1] Verify `.arc` `DATA_VERSION` and Blowfish key in `crates/ddon-client/src/container/{archive.rs,cipher.rs,cipher_key.rs}` against `D:\DDON_01010004` and `D:\ddon-data-s1\binaries\PC_01010004`; add build-selected container handling and synthetic unit tests in `crates/ddon-client/tests/it/` only if Season 1 differs.
- [x] T003 [US1] Run a full read/round-trip census over extracted `01010004` cross-checked with `D:\ddon-data-s1\client\01010004*.csv`, classifying every resource class into unchanged layout, older version word (`VersionStatus::Uncited`), or same version word with differing layout in `specs/052-season1-client-support/research/season1-census.md`.

---

## Phase 3: User Story 2 — `SEASON1` `BuildRange`, DTI/`rTbl2` Alignment & Core Schema Variants (Wave 2)

- [x] T004 [US2] Add `SEASON1` `BuildRange` in `crates/ddon-schema-api/src/build.rs` (re-exporting in `crates/ddon-schema/src/lib.rs` if needed) and widen `#[builds(...)]` on classes proven unchanged across Season 1 and Season 2 so Season 1 reads return `VersionStatus::Expected`; add unit tests in `crates/ddon-schema-api/tests/it/`.
- [x] T005 [US2] Audit and align DTI class hashes (`crates/ddon-schema/src/dti_names.rs`) and `rTbl2` schemas (`xtask/src/tbl2.rs`) against `D:\ddon-data-s1`, preserving all Season 2 entries and verifying `cargo xtask tbl2 --check` / `cargo xtask dti --check` where applicable.
- [x] T006 [US2] Implement evidence-backed Season 1 version enum variants in `crates/ddon-schema/src/` (citing `PC_01010004` functions or `D:\ddon-data-s1\research\01020003/r<Type>-pattern.cpp`) with synthetic byte-for-byte round-trip `rstest` unit tables in `crates/ddon-schema/tests/it/`.

---

## Phase 4: User Story 3 — Season 1 Export/Import Adapters & Shader Pipeline (Wave 3)

- [ ] T007 [US3] Extend `crates/ddon-export/src/` (`model`, `material`, `texture`, `motion`, `stage`, `zone`, `collision`, `gui`, `effect`, `sound`, `font`, `document`) for all newly added Season 1 version variants with synthetic unit tests in `crates/ddon-export/tests/it/`.
- [ ] T008 [US3] Audit and add Season 1 `.mfx` (`rShader2`) and `.spkg` (`rShaderPackage`) versions in `crates/ddon-schema/src/{shader,shader_package}` and wire `shader_bind`/`shader_reach`/`shader_solve` adapters in `crates/ddon-client/src/` and `crates/ddon-export/src/shader_bind/` where applicable, keeping Season 2 `V33`/`V36` unchanged.
- [ ] T009 [US3] Verify round-trip `export` → `import` on representative Season 1 assets across all major class families (no extracted files committed) and record results in `specs/052-season1-client-support/research/season1-census.md`.

---

## Phase 5: User Story 4 — Multi-Season `server_catalog`, `names export` & Gated Conformance (Wave 4)

- [ ] T010 [US4] Extend `crates/ddon-client/src/server_catalog.rs` and `crates/ddon-client/src/names.rs` (reusing Spec `051`'s multi-build catalogue design) to support Season 1 tables and ID names where compatible, explicitly reporting any Season-1-incompatible tables.
- [ ] T011 [US4] Add fast named Season 1 conformance rows in `crates/ddon-cli/tests/conformance/` and `crates/ddon-schema/tests/conformance/` gated on `DDON_CLIENT_S1_DIR` (reporting `unavailable` when unset; zero `walked()` without `#[ignore = "milestone: ..."]`).

---

## Phase 6: User Story 5 — Documentation Sync, Full Gates & 5-Pillar Closure (Wave 5)

- [ ] T012 [US5] Update `docs/developers/architecture/{context.md,runtime-catalogue.md}` and affected `docs/manual/` pages for Season 1 support boundaries; polish via `ddon-editor` (`ddon-docs-sync`); verify `cargo xtask site --data-docs D:\ddon-data-s2\docs` and `uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml`.
- [ ] T013 [US5] Refresh `cargo xtask schemas` / `xtask/public-api/` if changed, run full gates (`cargo xtask check`, `cargo xtask doc`, touched conformance families with `DDON_CLIENT_DIR` and `DDON_CLIENT_S1_DIR`), clean temporary build/IDA/export outputs, write `specs/052-season1-client-support/research/retrospective.md` revalidating **docs, tests, performance, tools (`xtask`), and harness/hooks (`.agents/`)**, close `spec.md`, clear `.specify/active-specs.json` to `[]`, and sign-commit (`RETRO-052`).

---

## Backlog

- [x] B3011 [high] S1-CONTAINER-052 (`specs/052-season1-client-support/tasks.md#phase-2`, T002): verify `.arc` `DATA_VERSION` and Blowfish key on `01010004` vs `PC_01010004`.
- [x] B3012 [high] S1-CENSUS-052 (`specs/052-season1-client-support/tasks.md#phase-2`, T003): full read/round-trip census cross-checked with `ddon-data-s1` into `research/season1-census.md`.
- [x] B3013 [high] S1-RANGE-052 (`specs/052-season1-client-support/tasks.md#phase-3`, T004): add `SEASON1` `BuildRange` and widen `#[builds(...)]` on unchanged classes.
- [x] B3014 [medium] S1-DTI-TBL2-052 (`specs/052-season1-client-support/tasks.md#phase-3`, T005): align `dti_names.rs` and `rTbl2` schemas against `ddon-data-s1`.
- [x] B3015 [high] S1-SCHEMA-052 (`specs/052-season1-client-support/tasks.md#phase-3`, T006): evidence-backed Season 1 version variants with synthetic byte-for-byte round-trip tests.
- [ ] B3016 [high] S1-EXPORT-052 (`specs/052-season1-client-support/tasks.md#phase-4`, T007): extend `ddon-export` match arms for all Season 1 version variants.
- [ ] B3017 [high] S1-SHADER-052 (`specs/052-season1-client-support/tasks.md#phase-4`, T008): Season 1 `.mfx`/`.spkg` support and shader pipeline wiring.
- [ ] B3018 [medium] S1-ROUNDTRIP-052 (`specs/052-season1-client-support/tasks.md#phase-4`, T009): representative Season 1 `export` → `import` verification.
- [ ] B3019 [medium] S1-CATALOG-052 (`specs/052-season1-client-support/tasks.md#phase-5`, T010): multi-season `server_catalog` and `names export` compatibility.
- [ ] B3020 [medium] S1-CONF-052 (`specs/052-season1-client-support/tasks.md#phase-5`, T011): fast named `DDON_CLIENT_S1_DIR`-gated conformance rows.
- [ ] B3021 [medium] DOCS-052 (`specs/052-season1-client-support/tasks.md#phase-6`, T012): sync `context.md`, `runtime-catalogue.md`, and manual docs, polish via `ddon-editor`.
- [ ] B3022 [medium] RETRO-052 (`specs/052-season1-client-support/tasks.md#phase-6`, T013): write `research/retrospective.md` and revalidate docs, tests, performance, tools (`xtask`), and harness/hooks (`.agents/`) at spec end.
