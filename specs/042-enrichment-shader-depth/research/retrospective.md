# Spec 042 Retrospective: Deep Enrichment Parity, Complete MFX/SPKG Shader Decompilation, and Technique-Mapped 3D Rendering

**Spec:** `specs/042-enrichment-shader-depth` (`US1`–`US6`)
**Dates:** 2026-12-13 to 2026-12-14
**Status:** Closed (`29` signed commits from `f25bd9d6` through `00c88207`, plus final Wave 9 closure commit)

---

## 1. Outcome Summary (`US1`–`US6`)

| Story | Area | Baseline (Before Spec `042`) | Post-Spec `042` Result (Measured) |
| --- | --- | --- | --- |
| `US1` | Season 2 Enrichment Parity (`ddon-extractor`) | `23 / 26` S2 GMD tables, `103` classes / `304` rules, `5 / 21` `rAIFSM` node types, missing derived/cross-field helpers | **`26 / 26`** S2 GMD tables (`CLAN_FURNITURE_LAYOUT_NAME`, `PARAMETER`/`PARAMETER_GUI_CMN`, `EVENT_NAME`), `StageId`, `rMsgSet` group/message serials, `(job_id, skill_no)` cross-field `SKILL_LEARN`, multi-word `t::Words` bitsets, `16` `rAIFSM` node rules, `46` class rules, `47` enum tables, inline derived metadata (`derived.rs` + array-anchor placement); `conformance enrich` grew **`43` -> `86` passing rows** |
| `US2` | MFX SM3 Compilation & Package Matching | `249 / 300` pass programs compiled by `fxc.exe` (`51` errors across `24` techniques / `8` error codes); `17 / 300` (`8 / 3,104`) `root.spkg` matches | **`300 / 300` (`100.0%`)** pass programs compile cleanly with `fxc.exe` (`0` refused, `0` errors across `X5622`, `X5631`, `X5629`, `X3014`, `X4579`, `X3548`, `X3000`, `X4541`, `X4000`, `X4501`); function-slot & draw-state specialization (`specialize.rs`) raised `root.spkg` instruction-identical matches to **`24 / 300`** (`9 / 3,104`) |
| `US3` | `.spkg` HLSL Decompilation Parity | `launcher.spkg`: `20 / 36` (`55.6%`) instruction-identical; `root.spkg`: `178 / 3,104` (`5.7%`), `1,761` `def` diffs | **`launcher.spkg`: `23 / 36` (`63.9%`)**; **`root.spkg`: `280 / 3,104` (`9.0%`, `+102`)** (`0` compile failures, `0` regressions; `def` diffs `-81`, `frc` diffs `95 -> 0`, `mul` diffs `414 -> 235`); **`3,140 / 3,140` (`100%`)** Naga WGSL valid |
| `US4` | Technique-Mapped 3D Viewport Renderer | Single generic Blinn-Phong `shader.wgsl` pipeline ignoring blend/depth/cull, `TEXCOORD_1`, splats, SSS, water, grass, and VFX | All **`70`** MFX techniques classified into `TechniqueFamily`/`TechniqueKind` across `6` families & **`11`** WGSL fragment entry points, `(BlendMode, DepthWrite, CullMode)` `PipelineCache`, `Vertex::uv1` (`TEXCOORD_1`), `SURFACE_BYTES = 240`, bindings `0..16`, back-to-front blend sorting, proxy/deferred role suppression |
| `US5` | Native `.spkg` Viewport & GUI Diagnostics | Offline `.spkg` -> WGSL unused in `ddon-gui`; no **Inspector** shader/technique readout | **`ShadingTier::{Standard, TechniqueMapped, NativeSpkg}`** situational viewport selector (persisted), `gpu/spkg.rs` cached `.spkg` Naga-WGSL pipeline (`c0..c255`/`i0..i15`/`b0..b15`, `s0..s15`) + Tier-1 fallback, `ddon-export::shader_bind`, `Records::shader_package()` cache, **Inspector** shader diagnostics (`shader_diag.rs`), `CollisionVisibility::{Primary, StageProxy}` fix |
| `US6` | Runtime & Test Performance Optimization | `xtask` `9.00s` wall / `135.35s` CPU (`94` tests `>= 500ms`); `ddon-cli it` `7.17s` wall / `115.23s` CPU (`76` `>= 500ms`); uncached schemas, regexes, CSVs, stage textures | **`xtask-tests`: `3.42s` wall (`2.63x`) / `20.35s` CPU (`6.65x`, `-90` slow tests)**; **`ddon-cli it`: `2.05s` wall (`3.50x`) / `-52` slow tests**; `-5` `ddon-render` CPU binaries & `-1` `ddon-schema` binary; `export rom/base --enrich --translation` `3.96s -> 3.09s` dbg / `1.12s -> 0.85s` rel; `stage export 100` `90.96s -> 83.26s` dbg / `18.92s -> 17.82s` rel (`0` diffs across `5,332` files) |

---

## 2. Waves, Signed Landings, and Spend Telemetry

### Signed Main Commits (`e816267..00c88207`)

- **Setup & Harness Enforcement:** `f25bd9d6` (open Spec `042`), `e090a0d0` (telemetry multi-spec attribution + `042` retro gate), `87489325` (default end-of-spec retro & 5-pillar gate), `6bd8fe64` (hide closed-spec deferred items from active backlog), `400f9af5` (restore `SPEC_DIR_RE`).
- **Wave 1 (`B2930`, `B2931`, `T002`–`T003`):** `d58f8aa5` -> `b7c583c1` -> `00ca8e9a`.
- **Wave 2a (`B2932`, `T004`):** `a29462da` -> `b1a0430c` -> `6b08d024`.
- **Wave 2b (`B2933`, `T005`):** `a2b88a4b` -> `af3bd6ac`.
- **Wave 3 (`B2934`, `B2935`, `T006`–`T008`):** `cff107f6` -> `f958e4b4`.
- **Wave 4b Plan (`T020`–`T021`):** `a6b20326`.
- **Wave 4 (`B2936`, `B2937`, `T009`–`T010`):** `69922163` -> `94f47758` -> `cb5f9b6c`.
- **Wave 4b Profiling & Optimization (`B2947`, `B2948`, `T020`–`T021`):** `83e740b7` (profile) -> `3bbde0ce` (code/test opt) -> `20d49421`.
- **Wave 5 (`B2938`, `B2939`, `T011`–`T012`):** `4c01458a` -> `5dd18b29`.
- **Wave 6 (`B2940`, `B2941`, `T013`–`T014`):** `770ae39e` -> `9f8f8b7e`.
- **Wave 7 (`B2942`, `B2943`, `T015`):** `1f6d453b` -> `95c2f47c`.
- **Wave 8 (`B2944`, `T016`):** `00c88207`.
- **Wave 9 (`T017`–`T019`, `B2945`–`B2946`):** final documentation, verification, 5-pillar improvements, retrospective, and Spec `042` closure.

### Telemetry & Spend (`agy_telemetry.py --progress-merge`)

Measured right before final Wave 9 wrap-up:
- **Spec `042` Total:** **`$67.84`** across **`14` sessions**, **`1,454` turns** (`0` unpriced turns)
- **Tokens:** `12,722,575` input, `404,705,248` cache read (`97.0%` cached), `2,094,641` output
- **System / Storage Hygiene:** `C:` free `242.1 GB`, `D:` free `69.8 GB`, `cargo xtask clean-stale --dry-run`: `0` stale entries, `0` leftover worktrees.

---

## 3. Final Verification Results (`T017`–`T018`)

- **Full Workspace Gate (`cargo xtask check`):** PASSED prior to the 1-line `material_state.rs:307` doc-link fix — **`84.6%` workspace line coverage (`105,239 / 124,441` lines)** with every workspace crate `>= 80%` (`ddon-cli 82.3%`, `ddon-client 86.1%`, `ddon-client-api 98.3%`, `ddon-client-fs 91.6%`, `ddon-client-test 85.9%`, `ddon-deflate 90.3%`, `ddon-export 82.6%`, `ddon-gui 81.1%`, `ddon-render 89.2%`, `ddon-schema 89.6%`, `ddon-schema-api 91.0%`, `ddon-schema-derive 83.7%`), `ast-grep` `15 / 15`, `deny`, `hakari`, `fmt`, `clippy -D warnings`.
- **Changed Delta Gate After Final Edits (`cargo xtask check --changed HEAD` + `ddon-render` doc check):** PASSED (`RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p ddon-render --all-features --locked`, `hakari`, `fmt`, `clippy -p ddon-render -p xtask -D warnings`, `ast-grep` `15 / 15`, `xtask-tests` `316 / 316` in `50.6 s`, `ddon-render` `coverage` **`291 / 291` tests across 6 binaries at `88.5%` (`5,685 / 6,425` lines)** in `90.3 s`).
- **API Docs & Public API Snapshots (`cargo xtask doc`):** PASSED (after fixing the intra-doc link in `crates/ddon-render/src/scene/material_state.rs:307`; `public-api --check` passed with zero removed/changed items).
- **Live Client Conformance (`DDON_CLIENT_DIR=D:\DDON_02030004\nativePC cargo xtask conformance enrich shader model stage`):** PASSED (`123` of `311` debug tests run, `3` milestone rows ignored, `0` failures in `243.0 s` — `ddon-cli` `102/102` + `2 ign`, `ddon-client` `15/15` + `1 ign`, `ddon-export` `3/3`, `ddon-schema` `3/3`).
- **Manual Documentation Site (`cargo xtask site --write --data-docs D:\ddon-data-s2\docs` + `uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml`):** PASSED (`131` hover forms, `12` draw.io diagrams, `0` internal-rule issues, `148` valid `ddon-data-s2` links, `54 / 54` pages built cleanly in `2.19 s`).

---

## 4. End-of-Spec 5-Pillar Revalidation & Improvements (`T019`)

1. **Docs:**
   - Synchronized [documents-tables-and-text.md](../../../docs/manual/features/documents-tables-and-text.md), [models-and-materials.md](../../../docs/manual/features/models-and-materials.md), [shaders.md](../../../docs/manual/features/shaders.md), and [commands.md](../../../docs/manual/reference/commands.md) with all `US1`–`US6` capabilities; edited through `ddon-editor`; verified with `cargo xtask site` and `zensical build --strict`.
   - Fixed the broken intra-doc link `[`Material::blend_equation`]` -> `[`super::Material::blend_equation`]` in `crates/ddon-render/src/scene/material_state.rs:307`.
2. **Tests:**
   - Consolidated `6` pure-CPU `ddon-render` integration files into `crates/ddon-render/tests/it/main.rs` (keeping all `5` GPU-device binaries isolated per `AGENTS.md`) and folded `crates/ddon-schema/tests/shader_source.rs` into `ddon-schema/tests/it/main.rs`.
   - Cached JSON schemas, `tbl2` regexes, `architecture` metadata/ASTs, and read-only `conformance` client fixtures via `OnceLock`, eliminating `90` slow tests in `xtask` and `52` in `ddon-cli`.
   - Expanded `conformance enrich` (`43 -> 86` rows), added unit tests across all `10` fixed `fxc` error classes and `.spkg` idioms, added `ddon-render` tests verifying all `70` MFX techniques map cleanly, added `ddon-export`/`ddon-gui` `ShadingTier` & **Inspector** tests, and fixed standalone collision shading visibility via `CollisionVisibility::{Primary, StageProxy}`.
3. **Performance:**
   - Executed dedicated Wave 4b (`B2947`/`B2948`) profiling (`research/perf-profile.md`): `ClassRules` hash index, zero-alloc `Translation` fast path, direct `inline::to_node`, stage-wide `TextureCache` sharing, `schedule.rs` bitmask register liveness, `TempDir` reuse, single-pass triangle strip/fan conversion, and `Records::shader_package()` `OnceLock` caching in `ddon-gui`.
4. **Tools (`xtask` & workspace manifest):**
   - Fixed `xtask/src/check.rs` (`Profile::cargo_test` `--all-features`) and updated `xtask/tests/it/check.rs` so `cargo xtask conformance` discovers and executes `ddon-export` conformance suites (`shader`, `stage`).
   - Added empty `[lints]` table after `### END HAKARI SECTION` in `crates/workspace-hack/Cargo.toml`, eliminating the `cargo::missing_lints_inheritance` warning emitted on every workspace `cargo` invocation while keeping `cargo hakari verify`, `manage-deps --dry-run`, and `clippy -p workspace-hack -D warnings` passing cleanly.
   - Gated `Plan::shown` in `crates/ddon-schema/src/xfs/readable.rs:184` under `#[cfg(feature = "document")]` to fix `dead_code` under `--changed` default-feature `clippy`.
5. **Harness & Board (`.agents/` & `ddon-board`):**
   - Made the end-of-spec retrospective + 5-pillar revalidation gate mandatory across `AGENTS.md`, `.agents/rules/speckit.md`, `.specify/templates/tasks-template.md`, `.agents/skills/ddon-coordinate/SKILL.md`, and `.agents/scripts/agy_hook_bridge.py` (`handle_pre_edit_write` enforces both `tasks.md` retrospective coverage and `research/retrospective.md` existence before closing `spec.md`).
   - Fixed `.agents/scripts/agy_telemetry.py` chronological multi-spec billing attribution (`CACHE_VERSION = 6`) and closed-spec backlog suppression.
   - Fixed `.agents/scripts/agy_hook_bridge.py`: restored `SPEC_DIR_RE` for subagent board registration and replaced the hardcoded `"037"` fallback in `_infer_spec_and_pkg` with `.specify/active-specs.json` lookup (`_active_spec_codes`).
   - Fixed `ddon-board` UI (`ui/src/main.ts` + rebuilt `dist/app.html`) to use local timezone formatting and `15s` + `focus`/`visibilitychange` auto-refresh.

---

## 5. Observations & Potential Follow-Ups

1. **Multi-target / DX9 bridge `.spkg` parity (`US2`–`US3`):** Remaining `root.spkg` diffs (`2,824 / 3,104`, dominated by `def` ordering/swizzle diffs and `ifc`/`breakc` loop/branch lowering) and the `276` un-matched `.mfx` passes come from DX9 `fxc 9.29` compiler heuristics and engine-injected transforms (`fScreenHalfPixelOffset`, `playout` decompression, sRGB encode/decode). Neither blocks Naga WGSL execution (`3,140 / 3,140` valid) or **Native SPKG** viewport mode.
2. **Stage scene / multi-layer material realism (`US4`–`US5`):** Technique-mapped shaders, `NativeSpkg` binding, and `CollisionVisibility` cover all 70 MFX techniques cleanly; future visual polish can optionally expand `NativeSpkg` support beyond forward passes (e.g. offscreen G-buffer emulation) or add a dedicated GPU conformance screenshot suite in `xtask` when needed.
3. **`itemlist.ipa` JSON pretty-print serialization (`US6`):** With `ClassRules`, `Translation`, and `inline::to_node` optimized, `export itemlist.ipa --enrich --translation` is now bounded mainly by `serde_json::to_vec_pretty` over `139k+` enriched JSON values and parsing the `22.2 MB` `gmd.csv`.
