# Implementation Plan: Season 2 (`02030010`) End-to-End Support & Enrichment Expansion

**Branch**: `main` | **Date**: 2026-12-23 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/051-season2-02030010-and-enrichments/spec.md`

## Summary

Verify and complete end-to-end support for the final Season 2 PC client (`02030010` at `D:\DDON_02030010`) alongside `02030004`: (1) run `verify`, diff every archive/resource/shader delta against `02030004`, and close any proven format/version gaps, (2) lift the `02030004`-only lock in `server_catalog` / `catalog export`, verify `names export`, asset `export`/`import`, fix the GUI missing-build fallback, and add `DDON_CLIENT_02030010_DIR`-gated conformance rows, (3) audit and expand high-ROI enrichers across the remaining `120` unenriched and `116` partially enriched Season 2 classes while keeping the Q5 edit-ledger guard green, and (4) sync docs, run full verification gates, and close with a 5-pillar retrospective.

## Technical Context

**Language/Version**: Rust Edition 2024 (dated nightly in `rust-toolchain.toml`, workspace `rust-version`)

**Primary Dependencies**: Existing workspace crates only (`ddon-schema-api`, `ddon-schema`, `ddon-client`, `ddon-client-fs`, `ddon-export`, `ddon-gui`, `ddon-cli`, `xtask`; zero new third-party dependencies planned)

**Storage**: Local client folders (`D:\DDON_02030004\nativePC`, `D:\DDON_02030010\nativePC`), local data docs (`D:\ddon-data-s2\docs`), optional JSON audit reports under `specs/051-season2-02030010-and-enrichments/research/` (no game files or dumps committed)

**Testing**: `cargo xtask check` (includes `schemas --check`, `hakari`, `lint`, `deny`, `xtask-tests`, `coverage`), `cargo xtask conformance <families>`, `cargo xtask doc`, `cargo xtask site --data-docs D:\ddon-data-s2\docs`, `zensical build --strict --clean`

**Target Platform**: Windows first (pure Rust, no WSL)

**Project Type**: Multi-crate Rust library, CLI, GUI, and `xtask` workspace

**Performance Goals**: Keep fast named `02030010` conformance rows under a few seconds each; preserve existing streaming/hoisted `export` and `shader_bind` performance.

**Constraints**: Pure domain crates (`ddon-schema`, `ddon-client`, `ddon-export`) touch no `std::fs`/`env`/`process`/`net`; no `unsafe`/`unwrap`/`panic!`/`unreachable!`; `<= 800` lines/file, `<= 85` lines/fn, cognitive complexity `<= 15`; signed commits (`git commit -S`, never `--no-verify`, no `Co-Authored-By:`); no game files committed; delete temporary build/IDA/export outputs after verification.

**Scale/Scope**: Full `D:\DDON_02030010\nativePC` archive set, `server_catalog` tables, `names.tsv`, representative exports across all major class families, and prioritized subset of `120` unenriched / `116` partially enriched Season 2 classes.

## Constitution Check

- **Hexagonal Architecture**: Format/version deltas stay in pure `ddon-schema`; `server_catalog` build gating stays in pure `ddon-client`; enrichers stay in pure `ddon-export`; env var gating (`DDON_CLIENT_02030010_DIR`) and filesystem reads stay in CLI/test adapters.
- **Test Placement**: All new unit tests live in `tests/it/` (no `#[cfg(test)]` in `src/`); conformance rows live in `tests/conformance/` and report `unavailable` without `DDON_CLIENT_02030010_DIR`.
- **Evidence & Writing**: Every layout/version variant cites its defining header/function (`DDO_v2.3.0_unpacked.exe` / `ddon-data-s2`); zero provenance markers in Rust comments or `docs/`.
- **Mandatory Retrospective Gate**: Wave 4 writes `specs/051-season2-02030010-and-enrichments/research/retrospective.md` and revalidates docs, tests, performance, `xtask` tools, and `.agents/` harness/hooks before closing `spec.md`.

## Project Structure

### Documentation (this feature)

```text
specs/051-season2-02030010-and-enrichments/
├── spec.md
├── plan.md
├── tasks.md
└── research/
    ├── 02030010-audit.md
    ├── enrichment-audit.md
    └── retrospective.md
```

### Source Code Areas Touched

```text
crates/ddon-schema-api/src/build.rs          # Verify SEASON2 range covers 02030004..=02030010
crates/ddon-schema/src/                      # Any newly discovered 02030010 version/layout deltas
crates/ddon-client/src/server_catalog.rs     # Multi-build Season 2 support (02030004 & 02030010)
crates/ddon-cli/src/catalog.rs               # Update CLI doc & multi-build refusal behavior
crates/ddon-gui/src/edit.rs                  # Remove silent "02030004" missing-versionlist fallback
crates/ddon-export/src/enrich/               # High-ROI Season 2 enrichers
crates/ddon-cli/tests/conformance/           # DDON_CLIENT_02030010_DIR-gated fast named rows
crates/ddon-schema/tests/conformance/        # Optional 02030010 named resource checks
docs/developers/architecture/runtime-catalogue.md
docs/manual/
```

## Wave Dependencies

1. **Wave 1** (`02030010` `verify`, version/layout/shader diff audit, and schema fixes) — no prerequisites.
2. **Wave 2** (`server_catalog` / `catalog export` multi-build Season 2 support, `names export`, `export`/`import` sweep, GUI fallback fix, `DDON_CLIENT_02030010_DIR` conformance rows) — consumes Wave 1 schema parity.
3. **Wave 3** (audit & expand high-ROI enrichers in `ddon-export::enrich` with `rstest` tables and Q5 guard check) — independent of Wave 2 GUI/catalog changes, benefits from Wave 1 format parity.
4. **Wave 4** (docs sync + `ddon-editor`, full verification gates, 5-pillar retrospective & closure) — consumes Waves 1–3.

## Complexity Tracking

No constitution violations required. If `02030010` reveals breaking schema differences affecting `xtask/public-api/` snapshots or JSON schemas, document the exact diff and update snapshots deliberately via `cargo xtask public-api` / `cargo xtask schemas`.
