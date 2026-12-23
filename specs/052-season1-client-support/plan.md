# Implementation Plan: Season 1 Client Support (`01010004` / `01020003`)

**Branch**: `main` | **Date**: 2026-12-23 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/052-season1-client-support/spec.md`

## Summary

Extend `ddon-client-explorer` — reusing its existing `BuildNumber`, `BuildRange`, `#[builds(...)]`, `VersionStatus`, and version-enum architecture with no rewrite — to support the Dragon's Dogma Online Season 1 client (`01010004` from `D:\DDON_01010004.7z` plus `D:\ddon-data-s1` research covering `01010004`/`01020003`): (1) extract and verify container version/Blowfish key and run a full resource census, (2) add `SEASON1` `BuildRange`, widen `#[builds(...)]` on unchanged classes, align DTI/`rTbl2`, and implement evidence-backed Season 1 schema version variants, (3) extend `ddon-export` and shader readers/writers for Season 1 variants, (4) extend `server_catalog`/`names` (building on Spec `051`) and add `DDON_CLIENT_S1_DIR`-gated conformance rows, and (5) sync docs, run full verification gates, and close with a 5-pillar retrospective.

## Technical Context

**Language/Version**: Rust Edition 2024 (dated nightly in `rust-toolchain.toml`, workspace `rust-version`)

**Primary Dependencies**: Existing workspace crates only (`ddon-schema-api`, `ddon-schema`, `ddon-schema-derive`, `ddon-client`, `ddon-client-fs`, `ddon-export`, `ddon-cli`, `xtask`; zero new third-party dependencies planned)

**Storage**: Extracted `01010004` client outside the repository (e.g. `D:\DDON_01010004`), existing `D:\ddon-data-s1` (`binaries/PC_01010004`, `client/01010004*.csv`, `research/01020003/`), `D:\DDON_02030004\nativePC` for regression checks

**Testing**: `cargo xtask check` (includes `schemas --check`, `hakari`, `lint`, `deny`, `xtask-tests`, `coverage`), `cargo xtask conformance <families>`, `cargo xtask doc`, `cargo xtask site --data-docs D:\ddon-data-s2\docs`, `zensical build --strict --clean`

**Target Platform**: Windows first (pure Rust, no WSL)

**Project Type**: Multi-crate Rust library, CLI, GUI, and `xtask` workspace

**Performance Goals**: Keep fast named Season 1 conformance rows under a few seconds each; zero overhead on Season 2 hot paths.

**Constraints**: Pure domain crates touch no `std::fs`/`env`/`process`/`net`; no `unsafe`/`unwrap`/`panic!`/`unreachable!`; `<= 800` lines/file, `<= 85` lines/fn, cognitive complexity `<= 15`; signed commits (`git commit -S`, never `--no-verify`, no `Co-Authored-By:`); never commit extracted Season 1 files, dumps, binaries, or scratch `.rs` files.

**Scale/Scope**: Full `01010004` archive corpus, `SEASON1` `BuildRange`, all differing resource/shader versions backed by `D:\ddon-data-s1` evidence, plus compatible `server_catalog`/`names` tables.

## Constitution Check

- **Hexagonal Architecture**: Container cipher/header versioning stays in pure `ddon-client`; `SEASON1` and format variants stay in pure `ddon-schema-api` / `ddon-schema`; export adapters stay in pure `ddon-export`; `DDON_CLIENT_S1_DIR` env lookup stays at CLI/test boundaries.
- **Test Placement**: Unit tests live in `tests/it/` (no `#[cfg(test)]` in `src/`); conformance rows live in `tests/conformance/` and report `unavailable` without `DDON_CLIENT_S1_DIR`.
- **Evidence & Writing**: Every Season 1 layout cites `PC_01010004` functions or `D:\ddon-data-s1\research\01020003/r<Type>-pattern.cpp` headers — never guessed from samples; zero provenance wording in Rust comments or `docs/`.
- **Mandatory Retrospective Gate**: Wave 5 writes `specs/052-season1-client-support/research/retrospective.md` and revalidates docs, tests, performance, `xtask` tools, and `.agents/` harness/hooks before closing `spec.md`.

## Project Structure

### Documentation (this feature)

```text
specs/052-season1-client-support/
├── spec.md
├── plan.md
├── tasks.md
└── research/
    ├── season1-census.md
    └── retrospective.md
```

### Source Code Areas Touched

```text
crates/ddon-client/src/container/            # Verify/extend DATA_VERSION & Blowfish key if needed
crates/ddon-schema-api/src/build.rs          # Add SEASON1 BuildRange
crates/ddon-schema/src/dti_names.rs          # Verify/align Season 1 DTI class hashes
crates/ddon-schema/src/                      # Widen #[builds(...)] & add Season 1 version variants
crates/ddon-schema/src/shader/               # Earlier Season 1 rShader2 (.mfx) layout if changed
crates/ddon-schema/src/shader_package/       # Earlier Season 1 rShaderPackage (.spkg) layout if changed
crates/ddon-export/src/                      # Match arms for new Season 1 version variants
crates/ddon-client/src/server_catalog.rs     # Multi-season table selection (reusing Spec 051 design)
crates/ddon-client/src/names.rs              # Season 1 names export verification/arms
crates/ddon-cli/tests/conformance/           # DDON_CLIENT_S1_DIR-gated fast named rows
crates/ddon-schema/tests/conformance/        # Season 1 named class conformance rows
xtask/src/tbl2.rs                            # Check/align rTbl2 schemas if needed
docs/developers/architecture/context.md
docs/developers/architecture/runtime-catalogue.md
docs/manual/
```

## Wave Dependencies

1. **Wave 1** (extract `01010004`, container/key check, full resource census) — no prerequisites.
2. **Wave 2** (`SEASON1` `BuildRange`, widen `#[builds(...)]`, DTI/`rTbl2` alignment, Season 1 schema version variants + synthetic unit tests) — consumes Wave 1 census.
3. **Wave 3** (`ddon-export` adapters + Season 1 `.mfx`/`.spkg` shader pipeline) — consumes Wave 2 schema variants.
4. **Wave 4** (multi-season `server_catalog`/`names` reusing Spec `051` + `DDON_CLIENT_S1_DIR` conformance rows) — consumes Waves 2–3 (and ideally Spec `051` Wave 2).
5. **Wave 5** (docs sync + `ddon-editor`, schema/public-api refresh, full gates, 5-pillar retrospective & closure) — consumes Waves 1–4.

## Complexity Tracking

No constitution violations required. If `01010004` shares a version word with Season 2 for a class whose binary layout changed, stop and confirm the `#[builds(...)]` disambiguation design in `ddon-schema-derive` before editing multiple classes.
