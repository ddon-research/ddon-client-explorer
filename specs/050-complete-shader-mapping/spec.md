# Feature Specification: Complete Shader Mapping, PS4 `.mfx` Typed Parsing, Explorer Cleanups & `0.2.0` Release Readiness

**Feature Branch**: `main`

**Created**: 2026-12-23

**Status**: Closed

**Input**: Complete PC `root.spkg` cryptographic mapping back to `DDOShaderPackage.mfx` (IDA draw-state audit, `shader_reach` expansion, per-shader inverse constraint solver `shader_solve`), full-corpus DX9 bridge parity + `hlsl` `IF`/`IFC`/`REP` liveness fix + `launcher.spkg` audit, PS4 `.mfx` full typed parsing, `NativeSpkg` client coverage sweep, runtime capture fallback design doc, stale Risk R4 & manual docs sync, Wave 5 cleanups (`xtask` GPU test auto-serialization, Q5 edit-ledger non-regression guard, `stage::combine_scenes` streaming), and crates.io `0.2.0` `release-check` readiness (`B2161`).

**Deferred Outside Spec 050**:
- Spec `051`: Deep Enrichment Expansion (120 unenriched / 116 partially enriched classes) + full `D:\DDON_02030010` support (`catalog export`, `names export`, conformance, `verify`).
- Later separate spec: `rMotionList` (`R2`) non-appending import rewrite.
- No live `cargo publish` (dry-run verification only via `cargo xtask release-check`).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Engine Draw-State Audit & `shader_reach` Expansion (Priority: P1)

As a reverse engineer and graphics developer, I want every runtime draw-state rule that `DDO.exe` applies before calling `sShader2::request` audited and modelled in `DrawState` and `shader_reach`, with `playout`-indexed hash matching, so real-client material reachability climbs significantly above the `177 / 7,859` baseline.

**Why this priority**: Unlocks exact runtime-proven shader request IDs across deferred, light-mask, morph, two-sided, and non-material passes, directly improving both `shader solve` coverage and `NativeSpkg` 3D viewer resolution.

**Independent Test**: Unit tests in `ddon-schema` and `ddon-client` for the new `DrawState` dimensions and `playout`-indexed matching, plus live `shader_reach` counts measured on `D:\DDON_02030004\nativePC`.

**Acceptance Scenarios**:

1. **Given** `DDO.exe` (`02030004.expanded.pe.i64`) read-only private copy, **When** `uBaseModel::setPrimState`, `uBaseModel::setCommonState`, `setDeferredLightingState`, `DDMaterialStd::setDrawState`, `sub_11E4F70`, and non-material `sShader2::request` callers are audited, **Then** every proven rule is recorded in `research/ida-draw-states.md` with exact addresses and constants.
2. **Given** updated `DrawState` and `shader_reach`, **When** `reach_package` runs against `D:\DDON_02030004\nativePC`, **Then** all previously reached IDs remain matched, `match_requests` uses `playout`-indexed lookup, and exact before/after counts are recorded.

---

### User Story 2 - Per-Shader Inverse Constraint Solver (`shader_solve` / `shader solve`) (Priority: P1)

As a shader researcher, I want a memory-bounded, per-shader inverse constraint solver that uses each `SHADER` record's `playout`, `SHADER::resources`, `CTAB`, `SHADER::desc`, and decoded SM3 bytecode to prune `.mfx` function-slot branches and texture CRC domains, verifying every hit cryptographically against the 64-bit `(JAMCRC, FNV-1)` `request_id` in `Package::tables`.

**Why this priority**: Blind forward enumeration hits $10^{17}$–$10^{89}$ on the 22 largest techniques; per-shader inversion turns the problem around using the exact metadata already stored in `root.spkg`.

**Independent Test**: Pure unit tests in `ddon-client/tests/it/shader_solve.rs` covering SM3 fingerprinting, branch pruning, cryptographic round-trip, and planted 1-bit-flip negative tests (`0` hits), plus live `shader solve` output on `root.spkg` + `DDOShaderPackage.mfx`.

**Acceptance Scenarios**:

1. **Given** a `SHADER` record with decoded VS/PS SM3 bytecode, `resources`, and `playout`, **When** `shader_solve` evaluates compatible `(technique, pass)` candidates, **Then** it fixes `head.layouts` to `playout`, prunes branches contradicting `resources`/`CTAB`/SM3 predicates, narrows active texture CRC sets from SM3 fetch consumers, and confirms every hit via `request_words` + `shader_id` (zero false positives).
2. **Given** `ddon-client-explorer shader solve <spkg> --effect <mfx> [--client] -o <dir>`, **When** run on `root.spkg` + `DDOShaderPackage.mfx`, **Then** it writes unified `solved.json` combining `shader_enum`, `shader_reach`, and `shader_solve` hits plus residual diagnostics for unsolved shaders.

---

### User Story 3 - Full-Corpus DX9 Bridge Parity, `hlsl` Liveness Fix, `launcher.spkg` Audit & PS4 `.mfx` Typed Parsing (Priority: P1)

As a maintainer of the shader pipeline across PC and PS4, I want `--solved <solved.json>` wired into `shader programs --proven` and `shader reverse`, newly uncovered DX9 bridge gaps and the preexisting `IF`/`IFC`/`REP` liveness bug fixed, `launcher.spkg` audited against `DDOShaderPackage.mfx`, and PS4 `.mfx` object kinds parsed and written field by field using `DDOORBIS.elf.i64` layouts.

**Why this priority**: Exercises the DX9 bridge over thousands of previously unverified shaders, fixes a known SM3 decompiler liveness defect, documents `launcher.spkg` provenance, and lifts the `PC_ALONE_IN_PS4` limitation on `.mfx` files.

**Independent Test**: Unit tests for DX9 bridge fixes, `IF`/`IFC`/`REP` liveness, and synthetic 64-bit PS4 round-trips of every newly typed `.mfx` object kind; fast conformance row for `launcher.spkg`.

**Acceptance Scenarios**:

1. **Given** `shader programs --proven --solved solved.json --ctab-align --fxc`, **When** run over the expanded ground-truth corpus, **Then** newly uncovered bridge gaps (including any newly observed `PC_DECODE_MODES`) are fixed and verified.
2. **Given** `schedule.rs` and `dag_live.rs`, **When** analysing `IF`/`IFC`/`REP` instructions, **Then** condition operand temps are marked live before pushing the scope.
3. **Given** PS4 `DDOORBIS.elf.i64` `rShader2::load` layouts, **When** reading and writing PS4 `.mfx` objects (`Texture`, `Sampler`, `SamplerCmp`, `Rasterizer`, `Structure`, `Technique`, `Function`), **Then** each round-trips byte-for-byte in synthetic 64-bit tests without breaking PC `.mfx` output.

---

### User Story 4 - `NativeSpkg` Coverage Sweep, Runtime Fallback Doc & Documentation Sync (Priority: P2)

As a user of the 3D viewer and reader of the manual, I want recovered `DrawState` rules propagated into `ddon-export::shader_bind`, a clear design doc for the post-Spec-050 DDON hook library runtime capture fallback, stale Risk R4 fixed, and manual pages updated for `shader solve`, `--solved`, and PS4 `.mfx` typed parsing.

**Why this priority**: Turns Wave 1–3 shader discoveries into visible 3D viewer hit-rate improvements and accurate documentation.

**Independent Test**: Regression tests in `ddon-export`, `ddon-editor` review, `cargo xtask site --data-docs D:\ddon-data-s2\docs`, and `zensical build --strict --clean`.

**Acceptance Scenarios**:

1. **Given** representative client models, NPCs, enemies, and stages, **When** `shader_bind` applies Wave 1's `DrawState` rules, **Then** before/after `NativeSpkg` hit rates and top remaining fallback reasons are measured and the highest-ROI buckets addressed.
2. **Given** updated `docs/developers/architecture/risks.md` and `docs/manual/**`, **When** built with `xtask site` and `zensical build --strict --clean`, **Then** zero errors or provenance violations occur.

---

### User Story 5 - Explorer Cleanups, `0.2.0` Release Readiness (`B2161`) & 5-Pillar Closure (Priority: P2)

As a maintainer, I want `cargo xtask check` to auto-serialize `ddon-render` GPU drawing tests, a Q5 non-regression guard keeping the edit ledger at `0` opaque classes, streaming `stage::combine_scenes` without the 67 MB intermediate JSON round-trip, workspace crates bumped to `0.2.0` passing `cargo xtask release-check`, and a full 5-pillar retrospective before closing Spec `050`.

**Why this priority**: Eliminates recurring workflow friction, drops `stage export` peak RAM further, ensures crates.io publishing readiness (`B2161`), and closes the spec cleanly.

**Independent Test**: Unfiltered `cargo xtask check` (without manual `RUST_TEST_THREADS=1`), `cargo xtask doc`, `cargo xtask conformance shader`, `cargo xtask release-check`, and `research/retrospective.md`.

**Acceptance Scenarios**:

1. **Given** `cargo xtask check` invoked with default test threads, **When** `ddon-render` GPU draw tests run, **Then** `xtask` runs them with `--test-threads=1` automatically without hanging.
2. **Given** workspace crates bumped to `0.2.0` (loose caret requirements, no exact pins), **When** `cargo xtask release-check` runs, **Then** `doc`, file audit, `cargo publish --dry-run` in dependency order, MSRV, and minimal-versions checks all pass.

---

### User Story 6 - Aggressive Harness, Agent, Hook & Skill Revamp for `ddon-client-explorer` (Priority: P2)

As the repository owner, I want `AGENTS.md`, `.agents/agents/`, `.agents/scripts/`, and `.agents/skills/` aggressively refactored and tailored specifically to `ddon-client-explorer` — stripping obsolete `ddon-dwarf-reconstructor-rust` residue, trimming unused `-ida` role duplicates, fixing telemetry/hook bugs identified in the 8-day audit, adding focused unit tests for `agy_hook_bridge.py`, and adding repo-native reusable skills — so future specs run faster with fewer retries, lower context bloat, and higher accuracy.

**Why this priority**: The 8-day audit (`161` conversations, `12,467` turns) surfaced `427` pre-tool hook denials (many false positives on single-file `rg`, `fd -d 1`, and `<8 KB` logs), `97×` `clippy::too_many_lines` retries, `71×` PowerShell `ParserError`s, `BARE_SPEC_RE` dropping `050+`, stale reconstructor instructions across agents and skills, and 4 unused `-ida` agent duplicates.

**Independent Test**: `python -X utf8 -I -m unittest .agents/scripts/test_agy_hook_bridge.py`, `python -X utf8 -I .agents/scripts/agy_telemetry.py --markdown`, `cargo xtask lint`, `cargo xtask site --data-docs D:\ddon-data-s2\docs`, and an adversarial `ddon-reviewer` pass on the Wave 6 diff.

**Acceptance Scenarios**:

1. **Given** `AGENTS.md` and `.agents/agents/`, **When** Wave 6 completes, **Then** the 4 unused `-ida` duplicate definitions are deleted, the 6 remaining `ddon-*` agent definitions describe `ddon-client-explorer` cleanly with zero reconstructor residue, and `AGENTS.md` documents the `85`-line fn / `15` complexity clippy limits, `schemas --check`, hook-safe shell forms, PowerShell syntax traps, and `<spec> <PKG-ID>` role naming.
2. **Given** `.agents/scripts/{agy_hook_bridge.py,agy_telemetry.py}` and `.agents/skills/`, **When** Wave 6 completes, **Then** `BARE_SPEC_RE` covers `050+`, `VALID_ROLES` matches the streamlined roster, single-file `rg`, `fd -d 1`, and `<= 8_192`-byte logs are allowed, PowerShell-breaking `rm -f`/`rm -rf` is denied with `Remove-Item -Force` guidance, `test_agy_hook_bridge.py` covers all changed rules and critical guards, obsolete `ddon-backlog-revalidate` is removed, `ddon-coordinate`/`ddon-docs-review`/`ddon-progress` are tailored cleanly, and 4 new repo-native skills (`ddon-wave-close`, `ddon-ida-audit`, `ddon-docs-sync`, `ddon-enrich-format`) are added.

---

### Edge Cases

- **CPU/RAM budget constraint:** All builds/tests run sequentially with `CARGO_BUILD_JOBS=2`, `RUST_TEST_THREADS=1`, and `RAYON_NUM_THREADS=2`; `shader_solve` keeps per-shader memory bounded (no 512 MiB unfiltered bitset by default).
- **Zero false positives in `shader_solve`:** Every candidate hit must pass `request_words` + `shader_id` exact 64-bit equality against `Package::tables`.
- **PS4 `.mfx` unknown/kept objects:** Stream/patch kinds or malformed object bodies remain safely `Kept` rather than crashing or losing bytes.
- **Unmapped `launcher.spkg`:** If `launcher.spkg`'s `shader_version` or resource indices do not match `DDOShaderPackage.mfx`, document it cleanly as standalone without fabricating matches.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: `ddon-schema::shader_package::key` and `ddon-client::shader_reach` MUST model newly proven `DDO.exe` draw-state dimensions using typed enums and perform `playout`-indexed hash matching.
- **FR-002**: `ddon-client::shader_solve` MUST provide SM3 fingerprinting, `.mfx` branch/texture pruning, budget-capped GF(2)+FNV-1 search, cryptographic `shader_id` verification, and residual diagnostics for unsolved shaders.
- **FR-003**: `ddon-cli shader` MUST expose `shader solve <spkg> --effect <mfx> [--client [<dir>]] [--tier <tier>] [--budget <n>] -o <dir>` and `--solved <solved.json>` on `shader programs --proven` and `shader reverse`.
- **FR-004**: `ddon-schema::shader_package::hlsl::{schedule,dag_live}` MUST mark `IF`/`IFC`/`REP` condition operand temps live before pushing scopes.
- **FR-005**: `ddon-schema::shader` MUST support 64-bit PS4 typed read/write for object kinds proven from `DDOORBIS.elf.i64` `rShader2::load` without breaking PC round-trips or published public APIs.
- **FR-006**: `ddon-export::shader_bind` MUST propagate Wave 1's recovered `DrawState` rules; `docs/developers/architecture/risks.md` Risk R4 and `docs/manual/**` MUST reflect current `NativeSpkg`, `shader solve`, and PS4 `.mfx` capabilities.
- **FR-007**: `specs/050-complete-shader-mapping/research/runtime-capture-fallback.md` MUST document hooking `sShader2::request` (`0x12e59a0`) / `calcShaderID` (`0x12e2330`) via the DDON hook library into `solved.json`.
- **FR-008**: `xtask/src/check.rs` MUST auto-serialize `ddon-render` GPU test binaries, edit-ledger tests MUST guard `0` opaque classes (Q5), `ddon-export::stage::combine_scenes` MUST avoid the intermediate JSON round-trip, and workspace crates MUST bump to `0.2.0` passing `cargo xtask release-check`.
- **FR-009**: `AGENTS.md`, `.agents/agents/`, `.agents/scripts/`, and `.agents/skills/` MUST be refactored exclusively for `ddon-client-explorer` (zero `ddon-dwarf-reconstructor-rust` residue), with unit tests covering `agy_hook_bridge.py` and `agy_telemetry.py` while keeping all Spec Kit, IDA private-copy, signing, and anti-cross-repo guards intact.

### Key Entities

- **`SolveConfig` / `SolveReport`**: Per-shader inverse solver configuration, cryptographically proven hit records (`solved.json`), summary counts, and unsolved residual diagnostics.
- **`Sm3Fingerprint`**: Decoded VS/PS SM3 structural predicates, `encode_targets` candidates, and per-sampler `texture_crc` candidate sets.
- **PS4 `rShader2` Object Layouts**: 64-bit `Texture`, `Sampler`, `SamplerCmp`, `Rasterizer`, `Structure`, `Technique`, and `Function` layouts cited from `rShader2::load`.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: `shader_reach` and `shader_solve` substantially expand cryptographically verified `root.spkg` request/shader coverage over the `~530–600 / 7,859` baseline, with `0` false positives.
- **SC-002**: `shader programs --proven --solved solved.json --ctab-align --fxc` verifies the expanded corpus and records exact L1–L4 pass rates; `IF`/`IFC`/`REP` liveness regression tests pass; `launcher.spkg` audit is documented with a fast conformance row.
- **SC-003**: PS4 `.mfx` synthetic 64-bit round-trip tests pass for every newly typed object kind with zero PC `.mfx` regressions.
- **SC-004**: `NativeSpkg` real-client sweep demonstrates improved hit rate (or explicitly documents residual buckets); Risk R4 and manual docs pass `ddon-editor`, `xtask site`, and `zensical build --strict --clean`.
- **SC-005**: `cargo xtask check` (default test threads), `cargo xtask doc`, `cargo xtask conformance shader`, `cargo xtask release-check` (`0.2.0`), and `research/retrospective.md` all pass cleanly with every `.rs` file `<= 800` lines.
- **SC-006**: `test_agy_hook_bridge.py`, `agy_telemetry.py --markdown`, `cargo xtask lint`, and `cargo xtask site --data-docs D:\ddon-data-s2\docs` all pass cleanly after the Wave 6 revamp, with `ddon-reviewer` sign-off and zero reconstructor residue in `.agents/`.

## Assumptions

- Read-only private copies of `02030004.expanded.pe.i64` and `DDOORBIS.elf.i64` are available locally under `D:\research\DDON-binaries\`.
- `D:\DDON_02030004\nativePC` and Windows Kits `fxc.exe` are available for conformance and bridge measurements.
- User workloads share this machine during Spec `050`, so `CARGO_BUILD_JOBS=2`, `RUST_TEST_THREADS=1`, and `RAYON_NUM_THREADS=2` are mandatory throughout.
