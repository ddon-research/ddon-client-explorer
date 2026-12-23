# Implementation Plan: Complete Shader Mapping, PS4 `.mfx` Typed Parsing, Explorer Cleanups & `0.2.0` Release Readiness

**Branch**: `main` | **Date**: 2026-12-23 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/050-complete-shader-mapping/spec.md`

## Summary

Close the remaining cryptographic `.mfx` → `root.spkg` shader-mapping gap (~92% currently unhashed) via (1) a read-only `DDO.exe` draw-state audit and `playout`-indexed `shader_reach` expansion, (2) a memory-bounded per-shader inverse constraint solver (`ddon-client::shader_solve` + `shader solve` CLI), (3) full-corpus DX9 bridge verification (`--solved`), `hlsl` `IF`/`IFC`/`REP` liveness fix, `launcher.spkg` audit, and PS4 `.mfx` 64-bit typed parsing, (4) `NativeSpkg` client coverage sweep, runtime-hook fallback design doc, stale Risk R4 & manual docs sync, (5) Wave 5 cleanups (`xtask` GPU test serialization, Q5 edit-ledger guard, `stage::combine_scenes` streaming) and `0.2.0` workspace version bump + `release-check` readiness (`B2161`), and (6) Wave 6 aggressive harness, agent, hook, and skill revamp tailored to `ddon-client-explorer`, followed by full 5-pillar retrospective closure.

## Technical Context

**Language/Version**: Rust Edition 2024 (dated nightly in `rust-toolchain.toml`, workspace `rust-version`)

**Primary Dependencies**: Existing workspace crates only (`ddon-schema`, `ddon-client`, `ddon-export`, `ddon-render`, `ddon-cli`, `xtask`; zero new third-party dependencies planned)

**Storage**: Local client files (`D:\DDON_02030004\nativePC`), JSON reports (`solved.json`, `proven.json`, `reverse.json`)

**Testing**: `cargo xtask check` (unit + coverage >= 80% + `lint` + `deny` + `hakari` + `schemas` + `xtask-tests`), `cargo xtask conformance shader`, `cargo xtask doc`, `cargo xtask release-check`, `cargo xtask site` + `zensical build --strict --clean`

**Target Platform**: Windows first (pure Rust, no WSL)

**Project Type**: Multi-crate Rust library, CLI, GUI, and `xtask` workspace

**Performance Goals**: `shader_reach` `playout`-indexed matching (~75× fewer head pairs); memory-bounded per-shader `shader_solve` (no 512 MiB unfiltered bitset by default)

**Constraints**: Minimize CPU/RAM load (`CARGO_BUILD_JOBS=2`, `RUST_TEST_THREADS=1`, `RAYON_NUM_THREADS=2`, sequential execution); no `unsafe`/`unwrap`/`panic!`; `<= 800` lines per `.rs` file; pure domain crates free of `std::fs`/`env`/`process`/`net`; signed commits; no game files committed; delete IDA private copies, `target/llvm-cov-target`, and `target/doc` promptly.

**Scale/Scope**: `root.spkg` (`6,738` shaders, `7,859` requests, `3,104` programs), `launcher.spkg` (`25` shaders, `36` programs), `DDOShaderPackage.mfx` (`70` techniques, `2,905` objects), PS4 `rShader2` object layouts, workspace `0.1.0 -> 0.2.0`.

## Constitution Check

- **Hexagonal Architecture**: `shader_solve` lives in pure `ddon-client` (zero I/O); CLI wiring stays in `ddon-cli`; PS4 `.mfx` and `DrawState` stay in pure `ddon-schema`; `shader_bind` stays in pure `ddon-export`.
- **Test Placement**: All new tests live in `tests/it/` and `tests/conformance/` (no `#[cfg(test)]` in `src/`).
- **Evidence & Writing**: Layouts cite exact headers/functions (`rShader2::load`, `sShader2::request`, etc.); zero provenance markers in code/docs.
- **No Unnecessary Crates / Dependencies**: Zero new crates, zero new third-party dependencies.
- **Mandatory Retrospective Gate**: Wave 5 writes `specs/050-complete-shader-mapping/research/retrospective.md` and revalidates docs, tests, performance, `xtask` tools, and `.agents/` harness/hooks before closing `spec.md`.

## Project Structure

### Documentation (this feature)

```text
specs/050-complete-shader-mapping/
├── spec.md
├── plan.md
├── tasks.md
└── research/
    ├── ida-draw-states.md
    ├── shader-solve-report.md
    ├── launcher-spkg-audit.md
    ├── ps4-mfx-layout.md
    ├── runtime-capture-fallback.md
    └── retrospective.md
```

### Source Code Areas Touched

```text
crates/ddon-schema/src/shader/          # PS4 typed read/write (Wave 3)
crates/ddon-schema/src/shader/source/   # DX9 bridge parity fixes (Wave 3)
crates/ddon-schema/src/shader_package/  # DrawState (Wave 1), hlsl IF/IFC/REP liveness (Wave 3)
crates/ddon-client/src/shader_reach/    # Recovered draw-state rules + playout index (Wave 1)
crates/ddon-client/src/shader_solve/    # NEW: sm3_fingerprint, constraints, search (Wave 2)
crates/ddon-cli/src/shader/             # shader solve + --solved flag (Wave 2)
crates/ddon-export/src/shader_bind/     # DrawState propagation (Wave 4)
crates/ddon-export/src/stage/           # combine_scenes streaming (Wave 5)
xtask/src/check.rs                      # GPU test auto-serialization (Wave 5)
docs/developers/architecture/risks.md   # Risk R4 update (Wave 4)
docs/manual/                            # Shaders manual sync (Wave 4)
Cargo.toml + crates/*/Cargo.toml        # 0.2.0 bump (Wave 5)
AGENTS.md                               # Clippy/PowerShell/hook-safe rules & 6-agent roster (Wave 6)
.agents/agents/                         # Remove 4 unused -ida duplicates, rewrite 6 kept roles (Wave 6)
.agents/scripts/                        # Fix telemetry regex & hook false positives + unittest (Wave 6)
.agents/skills/                         # Remove obsolete skill, rewrite 3, add 4 repo-native skills (Wave 6)
```

## Wave Dependencies

1. **Wave 1** (IDA draw-state audit → `DrawState` + `shader_reach`) — no prerequisites.
2. **Wave 2** (`shader_solve` + `shader solve` CLI + `--solved`) — consumes Wave 1 `DrawState` and `shader_reach`.
3. **Wave 3** (DX9 bridge sweep, `hlsl` liveness fix, `launcher.spkg` audit, PS4 `.mfx` typed parsing) — bridge sweep consumes Wave 2 `solved.json`; liveness/launcher/PS4 are independent.
4. **Wave 4** (`NativeSpkg` coverage sweep, runtime-hook fallback doc, Risk R4 & manual docs + `ddon-editor`) — consumes Waves 1–3.
5. **Wave 5** (GPU test serialization, Q5 guard, `combine_scenes` streaming, `0.2.0` `release-check`, conformance rows, full gates) — consumes Waves 1–4.
6. **Wave 6** (aggressive `AGENTS.md`, `.agents/agents/`, `.agents/scripts/`, and `.agents/skills/` revamp, unit tests, review, retrospective & Spec `050` closure) — consumes Wave 5.

## Complexity Tracking

No constitution violations required. If PS4 `DDOORBIS.elf.i64` reveals layouts incompatible with `ObjectBody` public APIs, stop and re-plan before altering `ddon-schema::shader`.
