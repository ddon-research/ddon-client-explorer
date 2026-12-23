# Spec 051 Retrospective — Season 2 (`02030010`) End-to-End Support & Enrichment Expansion

**Date**: 2026-12-23
**Status**: Closed on `main`

## 1. Wave Summary

| Wave | Scope | Outcome |
| --- | --- | --- |
| Wave 1 (`T002`–`T003`) | `02030010` full `verify --entries` & diff audit vs `02030004` | `36,986 / 36,986` files and `304,841 / 304,841` archive entries round-tripped (`0` carried, `0` failures); shaders (`DDOShaderPackage.mfx`, `sa\DX9\launcher.arc`, `sa\DX9\root.arc`) SHA-256 identical; `0` schema deltas required (`fc2759f0`). |
| Wave 2 (`T004`–`T007`) | Multi-build Season 2 `server_catalog`, live `02030010` sweep, GUI fallback fix, `DDON_CLIENT_02030010_DIR` conformance | `server_catalog::BUILDS = SEASON2` (preserving `BUILD` for `0.2.0` API compatibility); `catalog export --check` (`43/43`) and `names export --check` (`10/10`, `17,118` rows) clean on `02030010`; GUI `manifest_client_version` returns `Result<String, String>` instead of silent `"02030004"`; `client_02030010` conformance (`3/3` set, `unavailable` unset) (`dd3b0d17`). |
| Wave 3 (`T008`–`T009`) | Enrichment audit & high-ROI Season 2 expansion | Census across `297` `r*` schemas: **`123 → 139` enriched (`+16`), `174 → 158` unenriched (`-16`), `5` deepened**, `0` missing `cResPath`. Added 6 generated C++ enums (`xtask enums`: `57 → 63`) + `PrioThkTargetPartyFlag`, anchored `rZone` `ClassData` fallback paths, added `-1` sentinel skip for `CErosionSuperInfoRes.corepoint_type`, `enrich_season2.rs` (`309/309`), and `conformance enrich` (`99/99`) (`19ef35ea`). |
| Wave 4 (`T010`–`T011`) | Docs sync, editor polish, full closing gates, cleanup, 5-pillar revalidation | Updated `runtime-catalogue.md`, `server-catalogue.md`, `build-and-test.md`, `commands.md`; polished via `ddon-editor` (`DOCS-051`); passed `xtask site`, `zensical`, `schemas --check`, `doc`, `check` (`84.9%`), `client_02030010`, and hook tests. |

## 2. Five-Pillar Revalidation

### 2.1 Docs
- Updated `docs/developers/architecture/runtime-catalogue.md`, `docs/developers/how-to/server-catalogue.md`, `docs/developers/how-to/build-and-test.md`, and `docs/manual/reference/commands.md` for `02030004`–`02030010` support and `DDON_CLIENT_02030010_DIR`.
- `ddon-editor` (`DOCS-051`) verified zero provenance wording, zero task/spec IDs/dates/counts, tightened phrasing, and fixed `server_catalog::require_build` vs `manifest.json` attribution.
- `cargo xtask site --data-docs D:\ddon-data-s2\docs`: PASS (`131 hover forms of 34 terms`, `12 diagrams paired`, `no page names a work item, a plan or a date`, `148 links into the client data site`).
- `uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml`: PASS (`54 of 54 pages`, `No issues found`, `2.42s`).

### 2.2 Tests
- `cargo xtask check`: **PASS** (`workspace 84.9%`, `125,640 / 148,014` lines; lowest crate `ddon-cli 80.5%`; `ddon-client 86.4%`, `ddon-export 83.1%`, `ddon-gui 82.6%`, `ddon-render 85.8%`, `ddon-schema 88.3%`).
- `ddon-client` enrich unit tests (`enrich_season2.rs` + existing): `309/309` PASS (`0.20s`).
- `ddon-export --all-features` unit tests: `595/595` PASS (`3.70s`).
- Q5 edit-ledger guard (`fields_edits_non_regression_guard_has_zero_opaque_and_meets_floor`): `1/1` PASS (`0.58s`).
- `conformance enrich` (`DDON_CLIENT_DIR=D:\DDON_02030004\nativePC`): `99/99` PASS (`18.86s`).
- `conformance client_02030010`: `3/3` PASS (`1.41s`) when `DDON_CLIENT_02030010_DIR` is set; `3/3` cleanly print `unavailable (DDON_CLIENT_02030010_DIR is not set)` when unset.
- `02030010` enriched export spot-check: `em_common.arc` (`5` enriched incl. `evaluation.evl`), `EM\EM010100.arc` (`11` incl. `em010100.col`), `armor\aa200000_00.arc` (`aa200000_00.mrl`).

### 2.3 Performance
- Full `02030010` `verify --entries` completed in `3m55s` (`RAYON_NUM_THREADS=2`).
- Fast named `client_02030010` conformance family completes in `1.41s`; `enrich` conformance (`99` rows) completes in `18.86s`.
- Full unfiltered `cargo xtask check` completed in `~30m` under low-load `CARGO_BUILD_JOBS=2` (`coverage` step `1706.9s`, dominated by clean instrumented build of `wgpu`/`ddon-render`/`ddon-gui`).
- Temporary outputs cleaned (`target/llvm-cov-target`, `target/doc`, `target/doc-051.log`, `target/check-051.log`, `target/conf-051*.log`, `target/tmp`, `tools/docs/site`).

### 2.4 Tools (`xtask`)
- `cargo xtask schemas --check`: PASS (`298 files, current`).
- `cargo xtask enums --source D:\ddon-data-s2 --check`: PASS (`63 enums, current`).
- `cargo xtask doc`: PASS (exit `0`, zero rustdoc warnings, `public-api --check` passed; `server_catalog::BUILDS` is strictly additive on `0.2.0`).
- `cargo xtask lint`: PASS (rustfmt, clippy `-D warnings`, ast-grep `16/16` + scan, 800-line pin; max file `crates/ddon-client/src/enrich.rs` at `793` lines).
- `xtask::main` `ClientEnv::Remove` strips both `DDON_CLIENT_DIR` and `DDON_CLIENT_02030010_DIR` during `check`.

### 2.5 Harness & Hooks (`.agents/`)
- `.agents/scripts/test_agy_hook_bridge.py`: **`21/21 OK` (`0.264s`)**.
- Follow-up opportunities noticed during Spec 051:
  - `no-provenance-in-comments` ast-grep rule did not flag `Wave <N>` in Rust doc comments (`WAVE3-REV-051` caught it manually in `enrich_season2.rs:1`); consider adding a rule pattern for `\bWave\s+\d+\b` in the next harness pass.
  - `crates/ddon-client/src/enrich.rs` is at `793/800` lines; split `is_zone_concave_path` / stage helpers into a submodule before adding further rules to `enrich.rs`.
  - Tier 2 enrichers deferred in `research/enrichment-audit.md` (full `OCD_*` UID ranges beyond `OCD_BAD_TYPE`, `rSndPitchLimit`, `rSoundEQ`, `rGUIDogmaOrb`, `rAttackParam` bitfields) remain clean candidates for future IDA-backed enrichment specs.

## 3. Ready Next
- Spec `052-season1-client-support` (`D:\DDON_01010004.7z` + `D:\ddon-data-s1`) is already drafted and ready to activate.
