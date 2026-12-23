---

description: "Task list for Spec 050 — Complete Shader Mapping, PS4 .mfx Typed Parsing, Explorer Cleanups & 0.2.0 Release Readiness"
---

# Tasks: Complete Shader Mapping, PS4 `.mfx` Typed Parsing, Explorer Cleanups & `0.2.0` Release Readiness

**Input**: Design documents from `/specs/050-complete-shader-mapping/`

**Prerequisites**: `plan.md`, `spec.md`

**Execution Constraint**: Sequential execution only, `CARGO_BUILD_JOBS=2`, `RUST_TEST_THREADS=1`, `RAYON_NUM_THREADS=2`.

## Phase 1: Setup (Bootstrap & Repo Hygiene)

- [x] T001 Clean untracked `dhat-heap.json`, create `specs/050-complete-shader-mapping/{spec.md,plan.md,tasks.md}`, set `.specify/active-specs.json` to `["050"]`, and sign-commit bootstrap.

---

## Phase 2: User Story 1 — Engine Draw-State Audit & `shader_reach` Expansion (Wave 1)

- [x] T002 [US1] Audit `02030004.expanded.pe.i64` (private copy via `bash .agents/tools/ida/private_copy.sh`, deleted after) for all remaining `sShader2::request` (`0x12e59a0`) callers and state writers (`setPrimState`, `setCommonState`, `setDeferredLightingState`, `DDMaterialStd::setDrawState`, `sub_11E4F70`, `sub_12AF6E0`, `sub_12B0270`, `sub_12B3C50`, `sub_8E22E0`, non-material callers) and write `specs/050-complete-shader-mapping/research/ida-draw-states.md`.
- [x] T003 [US1] Extend `DrawState` in `crates/ddon-schema/src/shader_package/key.rs` with typed enums for newly proven dimensions; wire recovered rules and `playout`-indexed matching in `crates/ddon-client/src/shader_reach/{collect.rs,draw_writes.rs,report.rs}`; add unit tests in `crates/ddon-schema/tests/it/` and `crates/ddon-client/tests/it/`; measure live `shader_reach` delta on `D:\DDON_02030004\nativePC` and review/verify/commit.

---

## Phase 3: User Story 2 — Per-Shader Inverse Constraint Solver (Wave 2)

- [x] T004 [US2] Implement `crates/ddon-client/src/shader_solve/{mod.rs,sm3_fingerprint.rs,constraints.rs,search.rs}` (SM3 fingerprinting, resource/CTAB/SM3 branch pruning, memory-bounded GF(2) CRC-32 + FNV-1 verification, `request_words` + `shader_id` proof, residual diagnostics) and export `pub mod shader_solve;` from `crates/ddon-client/src/lib.rs`.
- [x] T005 [US2] Expose `shader solve <spkg> --effect <mfx> [--client [<dir>]] [--tier <tier>] [--budget <n>] -o <dir>` in `crates/ddon-cli/src/shader/` writing `solved.json`, add `--solved <solved.json>` to `shader programs --proven` and `shader reverse`, add unit tests in `crates/ddon-client/tests/it/shader_solve.rs` (including 1-bit-flip negative tests), run live `root.spkg` sweep into `specs/050-complete-shader-mapping/research/shader-solve-report.md`, and review/verify/commit.

---

## Phase 4: User Story 3 — Full-Corpus DX9 Bridge Parity, `hlsl` Liveness Fix, `launcher.spkg` Audit & PS4 `.mfx` Typed Parsing (Wave 3)

- [x] T006 [US3] Run `shader programs --proven --solved solved.json --ctab-align --fxc` on `DDOShaderPackage.mfx` + `root.spkg`, fix newly uncovered DX9 bridge gaps in `crates/ddon-schema/src/shader/source/` (including any newly observed `PC_DECODE_MODES`), and fix `IF`/`IFC`/`REP` operand liveness in `crates/ddon-schema/src/shader_package/hlsl/{schedule.rs,dag_live.rs}` with regression unit tests.
- [x] T007 [US3] Audit `launcher.spkg` (`25` shaders, `36` programs, `9` `ia_list`) against `DDOShaderPackage.mfx`, document findings in `specs/050-complete-shader-mapping/research/launcher-spkg-audit.md`, and add a fast conformance row in `crates/ddon-cli/tests/conformance/shader/`.
- [x] T008 [US3] Audit PS4 `DDOORBIS.elf.i64` (private copy, deleted after) for 64-bit `rShader2::load` layouts of `Texture`, `Sampler`, `SamplerCmp`, `Rasterizer`, `Structure`, `Technique`, and `Function` into `specs/050-complete-shader-mapping/research/ps4-mfx-layout.md`, implement typed PS4 read/write in `crates/ddon-schema/src/shader/{flat,structure,technique,function,object}.rs`, add synthetic 64-bit round-trip unit tests in `crates/ddon-schema/tests/it/`, and review/verify/commit.

---

## Phase 5: User Story 4 — `NativeSpkg` Coverage Sweep, Runtime Fallback Doc & Documentation Sync (Wave 4)

- [x] T009 [US4] Propagate Wave 1 `DrawState` rules into `crates/ddon-export/src/shader_bind/{attach.rs,constants.rs,playout.rs,uniforms.rs}`, measure before/after `NativeSpkg` hit rate over representative client models/NPCs/enemies/stages, close top ROI fallback buckets with unit tests.
- [x] T010 [US4] Write `specs/050-complete-shader-mapping/research/runtime-capture-fallback.md` (DDON hook library design for `sShader2::request` / `calcShaderID` → `solved.json`), update stale Risk R4 in `docs/developers/architecture/risks.md` and manual pages `docs/manual/{features/shaders.md,how-to/inspect-and-translate-shaders.md,reference/commands.md}`, polish via `ddon-editor`, verify `cargo xtask site --data-docs D:\ddon-data-s2\docs` + `zensical build --strict --clean`, and review/commit.

---

## Phase 6: User Story 5 — Explorer Cleanups, `0.2.0` Release Readiness (`B2161`) & 5-Pillar Closure (Wave 5)

- [x] T011 [US5] Auto-serialize `ddon-render` GPU drawing test binaries in `xtask/src/check.rs` (+ test in `xtask/tests/it/check.rs`), add Q5 edit-ledger non-regression guard (`0` opaque classes, `classes editable >= 276`), and stream `stage::combine_scenes` in `crates/ddon-export/src/stage/` to remove the 67 MB intermediate JSON round-trip.
- [x] T012 [US5] Bump workspace crates from `0.1.0` to `0.2.0` (loose caret requirements, no exact pins), refresh `hakari` and `xtask/public-api/*.txt`, add fast `shader_solve` conformance row, and verify `cargo xtask release-check` passes (dry-run only; no live publish).
- [x] T013 [US5] Run full unfiltered low-load gates (`cargo xtask check`, `cargo xtask doc`, `cargo xtask conformance shader`, `cargo xtask site --data-docs D:\ddon-data-s2\docs`, `zensical build --strict --clean`, `cargo xtask release-check`), delete `target/{llvm-cov-target,doc,release-check}` and logs, write `specs/050-complete-shader-mapping/research/retrospective.md` with full 5-pillar revalidation across **docs, tests, performance, tools (`xtask`), and harness/hooks (`.agents/`)**, close `spec.md`, clear `.specify/active-specs.json` to `[]`, and sign-commit (`RETRO-050`).

---

## Phase 7: User Story 6 — Aggressive Harness, Agent, Hook & Skill Revamp (Wave 6)

- [x] T014 [US6] Update `AGENTS.md` (clippy `85`-line fn / `15` complexity / `800`-line file limits, `schemas --check`, hook-safe shell forms, PowerShell syntax traps, `<spec> <PKG-ID>` role naming, streamlined 6-agent roster), delete the 4 unused `-ida` agent duplicates, and rewrite the 6 remaining `.agents/agents/*.md` files exclusively for `ddon-client-explorer`.
- [x] T015 [US6] Fix `BARE_SPEC_RE` in `.agents/scripts/agy_telemetry.py`, tighten/relax `.agents/scripts/agy_hook_bridge.py` (`VALID_ROLES`, dynamic latest-spec fallback, single-file `rg`, `fd -d 1`, `<= 8_192`-byte logs, deny `rm -f`/`rm -rf`), add `.agents/scripts/test_agy_hook_bridge.py`, remove obsolete `.agents/skills/ddon-backlog-revalidate/`, rewrite `.agents/skills/{ddon-coordinate,ddon-docs-review,ddon-progress}/SKILL.md`, and add `.agents/skills/{ddon-wave-close,ddon-ida-audit,ddon-docs-sync,ddon-enrich-format}/SKILL.md`.
- [x] T016 [US6] Verify Wave 6 (`test_agy_hook_bridge.py`, `agy_telemetry.py --markdown`, `cargo xtask lint`, `cargo xtask site --data-docs D:\ddon-data-s2\docs`), run revamped `ddon-reviewer` (`WAVE6-REV-050`), fix any reproduced findings, and complete Spec `050` closure (`T013`).

---

## Backlog

- [x] B2986 [high] DRAWSTATES-050 (`specs/050-complete-shader-mapping/tasks.md#phase-2`, T002): read-only IDA audit of `DDO.exe` draw-state setters & `sShader2::request` callers into `research/ida-draw-states.md`.
- [x] B2987 [high] REACH-050 (`specs/050-complete-shader-mapping/tasks.md#phase-2`, T003): extend `DrawState` + `shader_reach` with recovered rules and `playout`-indexed matching.
- [x] B2988 [high] SOLVE-LIB-050 (`specs/050-complete-shader-mapping/tasks.md#phase-3`, T004): pure `ddon-client::shader_solve` SM3 fingerprinting, pruning, and cryptographic GF(2)+FNV-1 solver.
- [x] B2989 [high] SOLVE-CLI-050 (`specs/050-complete-shader-mapping/tasks.md#phase-3`, T005): `shader solve` CLI, `--solved` flag on `programs`/`reverse`, unit tests, and live `root.spkg` report.
- [x] B2990 [high] BRIDGE-LIVE-050 (`specs/050-complete-shader-mapping/tasks.md#phase-4`, T006): full-corpus DX9 bridge sweep & fixes + `IF`/`IFC`/`REP` operand liveness fix.
- [x] B2991 [medium] LAUNCHER-050 (`specs/050-complete-shader-mapping/tasks.md#phase-4`, T007): `launcher.spkg` audit & conformance row.
- [x] B2992 [high] PS4-MFX-050 (`specs/050-complete-shader-mapping/tasks.md#phase-4`, T008): PS4 `DDOORBIS.elf.i64` `rShader2::load` layout audit & 64-bit typed `.mfx` read/write.
- [x] B2993 [medium] NATIVESPKG-050 (`specs/050-complete-shader-mapping/tasks.md#phase-5`, T009): `shader_bind` Wave 1 `DrawState` propagation & real-client hit-rate sweep.
- [x] B2994 [medium] DOCS-050 (`specs/050-complete-shader-mapping/tasks.md#phase-5`, T010): runtime capture fallback doc, Risk R4 fix, manual docs sync & `ddon-editor` polish.
- [x] B2995 [medium] CLEANUP-050 (`specs/050-complete-shader-mapping/tasks.md#phase-6`, T011): GPU test auto-serialization, Q5 edit-ledger guard, `stage::combine_scenes` streaming.
- [x] B2996 [medium] RELEASE-050 (`specs/050-complete-shader-mapping/tasks.md#phase-6`, T012 / `B2161`): `0.2.0` workspace bump, `public-api` refresh, `release-check` dry-run pass.
- [x] B2997 [medium] RETRO-050 (`specs/050-complete-shader-mapping/tasks.md#phase-6`, T013): write `research/retrospective.md` and revalidate docs, tests, performance, tools (`xtask`), and harness/hooks (`.agents/`) at spec end.
- [x] B2998 [high] HARNESS-AGENTS-050 (`specs/050-complete-shader-mapping/tasks.md#phase-7`, T014): update `AGENTS.md`, remove 4 unused `-ida` agent duplicates, rewrite 6 kept `.agents/agents/*.md` for `ddon-client-explorer`.
- [x] B2999 [high] HARNESS-HOOKS-SKILLS-050 (`specs/050-complete-shader-mapping/tasks.md#phase-7`, T015): fix `agy_telemetry.py` + `agy_hook_bridge.py`, add `test_agy_hook_bridge.py`, revamp `.agents/skills/` (delete obsolete, rewrite 3, add 4).
- [x] B3000 [medium] HARNESS-VERIFY-050 (`specs/050-complete-shader-mapping/tasks.md#phase-7`, T016): verify Wave 6 unit tests/telemetry/`lint`/`site`, run `WAVE6-REV-050` review, fix findings.
