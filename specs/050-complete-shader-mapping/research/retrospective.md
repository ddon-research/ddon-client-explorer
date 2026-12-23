# Retrospective — Spec `050-complete-shader-mapping`

**Date**: 2026-12-23
**Branch**: `main`
**Range**: `c33962d2` → Wave 6 close commit
**Telemetry snapshot**: `$53.16` theoretical, `9` sessions, `837` turns, `17,021,484` input / `167,795,697` cache read / `959,672` output (`90.8%` cached) via `agy_telemetry.py --markdown` (includes `050` after Wave 6 regex fix).

## Delivery Summary (Waves 0–6)

| Wave | Commit | Scope | Key Outcome |
| --- | --- | --- | --- |
| 0 | `c33962d2` | Bootstrap & hygiene | Cleaned untracked `dhat-heap.json`, initialized `spec.md`/`plan.md`/`tasks.md` |
| 1 | `0b193875` | PC draw-state audit & `shader_reach` (`T002`–`T003`) | [ida-draw-states.md](ida-draw-states.md); added `DrawExtras` & `playout`-indexed `shader_reach` matching |
| 2 | `c42e4ac8` | Inverse solver `shader_solve` (`T004`–`T005`) | Pure `ddon-client::shader_solve`, `shader solve` CLI + `--solved` flag; [shader-solve-report.md](shader-solve-report.md): **`548 / 7,859`** requests proven (`350` enum + `187` reach + `11` solve), `484` full / `512` partial of `6,738` shaders (`140/1,692` VS, `292/1,412` PS) |
| 3 | `e62ca496` | Bridge parity, HLSL liveness, `launcher.spkg`, PS4 `.mfx` (`T006`–`T008`) | `495/495` DX9 bridge L2 Eq, `IF`/`IFC`/`REP` liveness fix, `launcher.spkg` `27/27` L2 Eq ([launcher-spkg-audit.md](launcher-spkg-audit.md)), 64-bit PS4 typed `.mfx` IO ([ps4-mfx-layout.md](ps4-mfx-layout.md)) |
| 4 | `3fcd49ca` | `NativeSpkg` prober, runtime fallback doc, docs sync (`T009`–`T010`) | Hoisted `shader_bind/probe.rs` (`744` lines, **~52× faster**: `44.36s → 0.86s` debug on `wp/wp300015.arc`); propagated `DrawExtras`; [runtime-capture-fallback.md](runtime-capture-fallback.md); Risk R4 & manual docs polished via `ddon-editor` |
| 5 | `5f22cdf9` | Cleanups, `0.2.0` bump, `release-check` (`T011`–`T012`) | Auto-serialized `ddon-render` GPU tests in `xtask`, Q5 edit-ledger non-regression guard (`opaque == 0`, `editable >= 276`), eliminated 67 MB stage JSON round-trip via `assemble_combined`, bumped workspace `0.1.0 → 0.2.0` (`workspace-hack` kept at `0.1.0`), refreshed `rShader2.schema.json` + `public-api` (`+54/+49`, 0 removals), added `shader_solve` conformance row & synthetic `ddon-cli/tests/it/shader_solve.rs` |
| 6 | *(this commit)* | Aggressive harness/agent/hook/skill revamp (`T014`–`T016`) | Tailored `AGENTS.md`, deleted 4 unused `-ida` agent duplicates, rewrote 6 kept agents, fixed `BARE_SPEC_RE` & `agy_hook_bridge.py` (`F1`–`F8` after [wave6-review.md](wave6-review.md)), added `test_agy_hook_bridge.py` (`21/21`), removed obsolete `ddon-backlog-revalidate`, rewrote 3 skills, added 4 repo-native skills |

## Mandatory 5-Pillar Revalidation

### 1. Docs
- `cargo xtask site --data-docs D:\ddon-data-s2\docs`: **PASS** (`131` hover forms of `34` terms, `12` draw.io diagrams paired/fresh/stamped, `0` internals/provenance findings, `148` valid `ddon-data-s2` links).
- `zensical build --strict --clean` (Wave 5 Gate 5): **PASS** (`54/54` pages, `navigation.sections` confirmed).
- Risk R4 (`shader_bind`/runtime fallback) and Risk R5 (Q5 edit-ledger guard) updated with matching paired `architecture-risks.{drawio,svg}`.
- Wave 6 fixed `.agents/skills/ddon-docs-sync/SKILL.md` (`F3`) to instruct `cargo xtask site --export ...` instead of raw `draw.io.exe`, preserving SHA-256 stamps.

### 2. Tests
- Wave 5 Gate 1 (`cargo xtask check` with default test threads — `3m53s`): **PASS** (`schemas`, `hakari`, `lint`, `deny`, `xtask-tests`, `coverage`).
- Workspace coverage: **`84.9%`** (`125,542 / 147,902`): `ddon-cli` `80.5%` (up from `79.0%` after `shader_solve.rs`), `ddon-client` `86.4%`, `ddon-client-api` `98.3%`, `ddon-client-fs` `87.6%`, `ddon-client-test` `88.9%`, `ddon-deflate` `90.4%`, `ddon-export` `83.1%`, `ddon-gui` `82.5%`, `ddon-render` `85.8%`, `ddon-render-api` `94.8%`, `ddon-schema` `88.3%`, `ddon-schema-api` `91.0%`, `ddon-schema-derive` `83.7%`.
- Wave 5 Gate 3 (`cargo xtask conformance shader` — `773.6s`): **PASS** (`ddon-cli` `27/27`, `ddon-export` `2/2`, `0` failed, `2` milestone ignored).
- Fixed flaky `egui_kittest` spinner races (`harness.run()` → `harness.run_steps(...)`) in `ddon-gui/tests/window/{shader_attach_diag.rs,shader_wiring.rs}`.
- Added `.agents/scripts/test_agy_hook_bridge.py`: **`21/21` OK** (`0.030s`), covering hooks, telemetry regex, and safety guards.

### 3. Performance
- `shader_bind/probe.rs` hoisted pre-indexed prober: **`~52×` speedup** (`44.36s → 0.86s` debug for 1 unresolved material `wp/wp300015.arc`).
- `stage.rs` + `scene.rs::assemble_combined`: eliminated the **67 MB** intermediate JSON round-trip during multi-layer stage combination.
- `shader_reach` `playout`-indexed lookup replaces quadratic head pairing.
- All Wave 1–6 builds and tests honored the low-load constraint (`CARGO_BUILD_JOBS=2`, `RUST_TEST_THREADS=1`, `RAYON_NUM_THREADS=2`, sequential execution).

### 4. Tools (`xtask`)
- `xtask/src/{check.rs,coverage.rs,main.rs}` now auto-serializes `ddon-render` GPU test binaries (`GPU_SERIALIZED_CRATES = ["ddon-render"]`) using a 3-command `cargo llvm-cov` merge (`--no-report`, `--no-clean`, `report --doctests`) so `summary.json` retains all 13 crates.
- `cargo xtask lint`: **PASS** (`cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `ast-grep` `16/16` + scan, `800`-line pin).
- `cargo xtask release-check` (Wave 5 Gate 6, dry-run only): **PASS** (`doc`, `public-api --check`, package audits, `publish --dry-run` `71.4s`, MSRV `1.89`, `direct-minimal-versions` `7.0s`; `unavailable: cargo semver-checks`).
- Note: `tools/docs/check.sh --export` and `cargo xtask site --export <drawio>` are the sanctioned diagram export paths; no live `cargo publish` was performed.

### 5. Harness & Hooks (`.agents/` & `AGENTS.md`)
- 8-day audit (`161` conversations, `12,467` turns, `427` pre-tool denials, `97×` `too_many_lines`, `71×` PowerShell `ParserError`) drove targeted, aggressive cleanup:
  - Deleted 4 unused `-ida` duplicate agent files (`ddon-{editor,implementer,planner,reviewer}-ida.md`) and obsolete `.agents/skills/ddon-backlog-revalidate/`.
  - Rewrote all 6 kept `.agents/agents/*.md` exclusively for `ddon-client-explorer` (zero reconstructor residue verified by `rg`); preserved `ddon-researcher-ida.md` `mcpServers` verbatim.
  - Updated `AGENTS.md` with clippy structural budgets (`85` lines/fn, complexity `15`, `7` args, `800` lines/file), `schemas --check`, `--all-features` on `ddon-export`, PowerShell syntax traps, hook-safe command forms, `<spec> <PKG-ID>` role naming, and the 6-agent roster.
  - Fixed `agy_telemetry.py` `BARE_SPEC_RE` (`024`–`099`, hex-safe `xX` lookbehind) so `050+` specs appear in telemetry.
  - Fixed `agy_hook_bridge.py` (`VALID_ROLES`, dynamic latest-spec fallback accepting bare `["050"]`, `_targets_reconstructor` enforcement in `handle_pre_read`, quote-aware `_split_shell_segments` single-file `rg` / `rm -f` / `rm -rf` / `pwsh -c` / `cmd /c` / per-segment `fd` checks, `<= 8_192`-byte tiny log reads, missing-file `task.log` false-positive fix, broadened `SPEC_CLOSED_STATUS_RE`).
  - Added 4 repo-native skills: `ddon-wave-close`, `ddon-ida-audit`, `ddon-docs-sync`, `ddon-enrich-format`; rewrote `ddon-coordinate`, `ddon-docs-review`, and fixed `ddon-progress`.

## Follow-Ups Deferred Outside Spec `050`
- **Spec `051`:** Deep enrichment expansion (`120` unenriched / `116` partially enriched classes) + full `D:\DDON_02030010` support.
- **Runtime capture fallback:** DDON hook library capture of `sShader2::request` / `calcShaderID` → `solved.json` (designed in [runtime-capture-fallback.md](runtime-capture-fallback.md)) for the `6,149` budget-exhausted shaders in `10^16`–`10^89` spaces.
- **`rMotionList` (`R2`)** non-appending import rewrite.
- Live `cargo publish` of `0.2.0` crates (user decision; `release-check` dry-run is green).
- **Pre-existing tiny note (`F6`):** `BARE_SPEC_RE` in `agy_telemetry.py` has zero production callers; either wire it into session attribution or prune it in a future harness cleanup.
