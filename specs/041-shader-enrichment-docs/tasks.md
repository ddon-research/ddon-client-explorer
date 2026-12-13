---
description: "Task list for Spec 041: Shader Compilation Fidelity, Inline Enrichment, and Documentation"
---

# Tasks: Shader Compilation Fidelity, Inline Meta-Information Enrichment, and Documentation Completeness

**Input**: Design documents from `/specs/041-shader-enrichment-docs/`
**Prerequisites**: `spec.md`, `plan.md`
**Concurrency Rule**: Execute **strictly ONE subagent at a time** sequentially across waves.

## Phase 1: Setup & Baseline Capture

**Purpose**: Verify baseline counts (`fxc.exe` path, shader match rates, enrichment conformance, Zensical strict build) cleanly before code changes.

- [x] T001 Confirm `fxc.exe` location (`Windows Kits\10\bin\...\x64\fxc.exe`) and verify Spec `041` scaffold in `.specify/{active-specs,feature}.json`

---

## Phase 2: User Story 1 - Trimmed MFX Pass Programs & SM3 Semantic Compilation (Priority: P1) 🎯 MVP

**Goal**: Make every `.mfx` pass program concise via transitive dependency closure (`SH1`) and map custom MFX semantics to SM3 semantics (`SH3`) so refused pass programs compile cleanly with `fxc.exe`.

**Independent Test**: Unit tests in `crates/ddon-schema/tests/it/` + `shader programs` with `fxc.exe` on `D:\DDON_02030004\nativePC\usershader\DDOShaderPackage.mfx`.

- [x] T002 [US1] Implement transitive struct, constant buffer/global, sampler, and helper function dependency closure in `crates/ddon-schema/src/shader/source/program.rs` (`SH1`) while keeping `Effect::effect_source` full-package (`B2920`)
- [x] T003 [US1] Add unit tests in `crates/ddon-schema/tests/it/shader_source.rs` (or module under `crates/ddon-schema/tests/it/`) verifying trimmed pass program closure, absence of unrelated structs, and preserved `effect_source` full output (`SH1`, `B2920`)
- [x] T004 [US1] Map MFX custom effect semantics (`ScreenPosition`, `UV_Primary`, etc.) to SM3 semantics verified against `root.spkg` in `crates/ddon-schema/src/shader/source/direct3d9.rs` (`SH3`, `B2922`)
- [x] T005 [US1] Add unit/conformance coverage verifying semantic rewriting compiles previously refused pass programs in `crates/ddon-schema/tests/it/` and `crates/ddon-cli/tests/conformance/shader.rs` (`SH3`, `B2922`)

---

## Phase 3: User Story 3 - Clean Game-Native Shader Export Outputs (Priority: P2)

**Goal**: Keep `.err`/compiler scratch clutter out of `-o <dir>` (`SH5`) and keep dump/export paths strictly on game-native HLSL + `.asm` (`SH4`).

**Independent Test**: `crates/ddon-cli/tests/it/` verifying zero `.hlsl.err` files in `-o` with/without `--log <dir>`, and code audit confirming Naga WGSL runs only in GUI viewer and explicit `shader naga`.

- [x] T006 [US3] Refactor `Disassembler` and `shader hlsl` / `shader source` (`crates/ddon-cli/src/shader/{disasm,hlsl,source}.rs`) to stop writing `.hlsl.err`/`.o` files into `-o <dir>` and add `--log <dir>` (`SH5`, `B2924`)
- [x] T007 [US3] Audit shader CLI & GUI export paths (`crates/ddon-cli/src/shader/`, `crates/ddon-gui/src/export_io/shader_io.rs`) to ensure game dumps/exports emit only HLSL, `.asm`, and native streams while `shader naga` WGSL remains GUI/diagnostic-only (`SH4`, `B2923`)
- [x] T008 [US3] Add CLI unit tests in `crates/ddon-cli/tests/it/shader.rs` verifying clean `-o` directories and `--log <dir>` error log capture (`SH5`, `B2924`)

---

## Phase 4: User Story 2 - Instruction-Identical `.spkg` HLSL Decompilation (Priority: P1)

**Goal**: Improve `.spkg` SM3-to-HLSL decompilation (`def`/`defi`/`defb` literal constants and instruction emitters) to raise `instruction_identical` match rates across `root.spkg` and `launcher.spkg` (`SH2`).

**Independent Test**: `crates/ddon-schema/tests/it/` SM3 decompiler unit tests + `shader hlsl --fxc` measurement on `launcher.spkg` and `root.spkg`.

- [x] T009 [US2] Inspect dominant `differs` classes on `launcher.spkg` and `root.spkg`, and improve literal constant (`def`/`defi`/`defb`) emission and swizzle/modifier translation in `crates/ddon-schema/src/shader_package/hlsl.rs` and `hlsl/statement.rs` (`SH2`, `B2921`)
- [x] T010 [US2] Add unit tests for literal `def` reconstruction in `crates/ddon-schema/tests/it/` and verify improved `instruction_identical` counts via `fxc.exe` with zero regressions (`SH2`, `B2921`)

---

## Phase 5: User Story 4 - Inline Meta-Information Enrichment & JP/EN Lookups (Priority: P1)

**Goal**: Align CLI and GUI with `ddon-extractor`-style inline metadata (`B2919`, inline GUI table/badge extraction, consistent `_japanese` / `_english` lookups, and enriched coverage for `rLinkageEnemy`, `savedata`, and audited client tables).

**Independent Test**: Unit tests in `ddon-schema`, `ddon-client`, `ddon-export`, `ddon-gui`, and `cargo xtask conformance enrich` on `D:\DDON_02030004\nativePC` with `D:\DDON_02030004\gmd.csv`.

- [x] T011 [US4] Update `crates/ddon-schema/src/document.rs` / `document/inline.rs` so `"enriched": true` is written only when at least one `named` or resolved `file` enrichment is present (`B2919`)
- [x] T012 [US4] Update `crates/ddon-export/tests/it/enrich_inline.rs` (and schema/CLI tests) covering zero-name documents omitting `"enriched": true` (`B2919`)
- [x] T013 [US4] Update `crates/ddon-gui/src/handlers/table_extract.rs` (and GUI table/inspector callers) to consume inline `<key>_name`/`_names`/`_text`/`_path`/`_description`/`_japanese`/`_english` fields directly without requiring a separate top-level `"enriched"` section (`B2925`)
- [x] T014 [US4] Add unit tests in `crates/ddon-gui/tests/window/` proving inline enriched badges, JP/EN text, and `cResPath` jump targets work from `Placement::Inline` JSON (`B2925`)
- [x] T015 [US4] Audit and expand `ddon-client/src/enrich/{mod,inline,translation}.rs` so `--translation <csv>` consistently attaches `_japanese` / `_english` inline across resolved names and direct text classes (`rGUIMessage`, `rMsgSet`, `rQuestTextData`) (`B2926`)
- [x] T016 [US4] Audit and expand `ddon-client/src/enrich/{rules,enum_rules}.rs` for `rLinkageEnemy`, `savedata`, and remaining unenriched high-value client class fields verified against client sources (`B2927`)
- [x] T017 [US4] Add unit & conformance tests in `ddon-export/tests/it/` and `ddon-cli/tests/conformance/enrich.rs` covering expanded JP/EN inline fields and new table rules (`B2926`, `B2927`)

---

## Phase 6: User Story 5 - Documentation Completeness & Final Verification (Priority: P2)

**Goal**: Document `savedata` in the manual feature suite and synchronize shader, enrichment, and command reference pages strictly against the code.

**Independent Test**: `cargo xtask site --data-docs D:\ddon-data-s2\docs` (0 findings), `uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml`, `ddon-editor` pass, and `cargo xtask check`.

- [x] T018 [US5] Author `docs/manual/features/savedata.md` (`## At a glance`, Mermaid pipeline, `## GUI mode`, `## CLI mode`, `## Limits`), add its row to `docs/manual/features/index.md`, and add its nav entry to `zensical.toml` (`B2928`)
- [x] T019 [US5] Update `docs/manual/features/shaders.md`, `docs/manual/how-to/inspect-and-translate-shaders.md`, `docs/manual/features/documents-tables-and-text.md`, and `docs/manual/reference/commands.md` for `SH1`–`SH5` (`--log`), `B2919`, and inline JP/EN lookups (`B2929`)
- [x] T020 [US5] Run `cargo xtask site --write --data-docs D:\ddon-data-s2\docs` and technical editorial review via `ddon-editor`, then rebuild cleanly with `zensical build --strict --clean` (`B2928`, `B2929`)
- [x] T021 Run full workspace validation (`cargo xtask check`, targeted `cargo xtask conformance`, `cargo xtask doc`) and confirm clean `git status` on signed `main`

---

## Backlog

### Shaders (`SH1`–`SH5` carried from `037`)

- [x] B2920 [medium] SH1 (`specs/041-shader-enrichment-docs/{spec.md#us1,tasks.md#phase-2}` Wave 1, T002–T003): MFX pass programs carry only the transitive dependency closure of structs, constants, samplers, and functions reachable from the entry point (`crates/ddon-schema/src/shader/source/program.rs`); `DDOShaderPackage.mfx.d3d9.hlsl` keeps the full package source; `fxc` compiles trimmed programs identically. (done 2026-12-13: `ProgramWriter` emits transitive struct closure only, `1050_ps.hlsl` 2,240 -> 14 lines, 144/300 `fxc` compiles identical)
- [x] B2924 [low] SH5 (`specs/041-shader-enrichment-docs/{spec.md#us3,tasks.md#phase-3}` Wave 2, T006, T008): keep `fxc` `.hlsl.err` (and scratch `.o`) diagnostics out of `-o <dir>` output trees in `crates/ddon-cli/src/shader/{disasm,hlsl,source}.rs`; add `--log <dir>` (or in-memory/temp capture when omitted). (done 2026-12-13: OS tempdir scratch `.o`/stderr + `--log <dir>`, 0 `.err`/`.o` in `-o`)
- [x] B2923 [low] SH4 (`specs/041-shader-enrichment-docs/{spec.md#us3,tasks.md#phase-3}` Wave 2, T007): keep game-native formats (HLSL + `.asm`) only in dump/export paths; keep `shader naga` WGSL strictly as a GUI/diagnostic tool path. (done 2026-12-13: audited CLI & GUI exports, WGSL isolated to `shader naga` and Inspector/explicit export)
- [x] B2922 [medium] SH3 (`specs/041-shader-enrichment-docs/{spec.md#us1,tasks.md#phase-2}` Wave 3, T004–T005; after B2920): map custom MFX effect semantics (`ScreenPosition`, `UV_Primary`, etc.) in `crates/ddon-schema/src/shader/source/direct3d9.rs` to SM3 semantics matching compiled package programs so the `156 / 300` currently refused pass programs compile cleanly with `fxc`. (done 2026-12-13: `SemanticPool` + stage-aware lowering; `fxc` compiles 144 -> 249 of 300, 0 `X4502` semantic errors, 17 instruction-identical matches)
- [x] B2921 [medium] SH2 (`specs/041-shader-enrichment-docs/{spec.md#us2,tasks.md#phase-4}` Wave 4, T009–T010): improve `.spkg` SM3-to-HLSL decompiler (`crates/ddon-schema/src/shader_package/hlsl.rs`, `hlsl/statement.rs`) `def`/`defi`/`defb` literal constant emission and instruction accuracy to raise `instruction_identical` counts across `root.spkg` and `launcher.spkg`. (done 2026-12-13: `mad` literal negation, `rsq+rcp`->`sqrt`, `sincos` range-reduction idioms; `launcher` 13->20/36, `root` 140->178/3,104, 0 regressions)

### Inline Meta-Information & JP/EN Lookups

- [x] B2919 [low] ENRICH-MARK-1 (`specs/041-shader-enrichment-docs/{spec.md#us4,tasks.md#phase-5}` Wave 5a, T011–T012; carried from `037`): emit `"enriched": true` only on documents where at least one name or resolved file-level enrichment was written (`crates/ddon-schema/src/document.rs` / `document/inline.rs`). (done 2026-12-13: `"enriched": true` omitted when `named` and `file` are empty, clean unenriched round-trip preserved)
- [x] B2925 [medium] ENRICH-GUI-1 (`specs/041-shader-enrichment-docs/{spec.md#us4,tasks.md#phase-5}` Wave 5a, T013–T014): align `ddon-gui` (`crates/ddon-gui/src/handlers/table_extract.rs` and callers) to consume inline enriched metadata (`<key>_name`, `_text`, `_path`, `_description`, `_japanese`, `_english`) directly in `ddon-extractor` style without expecting a separate top-level `"enriched"` map. (done 2026-12-13: `table_enrich.rs` inline extraction + GUI document/batch `Placement::Inline` export + window tests)
- [x] B2926 [medium] ENRICH-JPEN-1 (`specs/041-shader-enrichment-docs/{spec.md#us4,tasks.md#phase-5}` Wave 5b, T015, T017): audit and expand consistent inline JP/EN (`_japanese` / `_english`) translation lookups across resolved names and message classes (`rGUIMessage`, `rMsgSet`, `rQuestTextData`, quest/item/stage/enemy/NPC/skill/achievement records). (done 2026-12-13: `description_{japanese,english}` + `rGUIMessage` `messages_{japanese,english}` inline arrays, verified with `gmd.csv`)
- [x] B2927 [medium] ENRICH-COV-1 (`specs/041-shader-enrichment-docs/{spec.md#us4,tasks.md#phase-5}` Wave 5b, T016–T017): audit `crates/ddon-client/src/enrich/{rules,enum_rules}.rs` for remaining unenriched fields across high-value client classes (`rLinkageEnemy`, `savedata`, quests, enemies, NPCs, items, shops, skills, layouts). (done 2026-12-13: audited `rLinkageEnemy`/`savedata`, added proven rules across `rHumanEnemyEquip`, `rWeaponResTable`, `rWepCateResTbl`, `rWeatherInfoTbl`, `rIKCtrl`, `rReplaceWardGmdList`, `rLayout`, `rCharacterEdit*Palette`, 43/43 `conformance enrich`)

### Documentation

- [x] B2928 [medium] DOCS-041-1 (`specs/041-shader-enrichment-docs/{spec.md#us5,tasks.md#phase-6}` Wave 6, T018, T020): add `docs/manual/features/savedata.md` (`GUI mode` / `CLI mode` structure), wire into `docs/manual/features/index.md` and `zensical.toml`, and pass `xtask site` + `zensical build --strict --clean`. (done 2026-12-13: `savedata.md` wired into `index.md` and `zensical.toml`, `xtask site` clean, `zensical build --strict --clean` 54/54 pages in 1.83 s)
- [x] B2929 [low] DOCS-041-2 (`specs/041-shader-enrichment-docs/{spec.md#us5,tasks.md#phase-6}` Wave 6, T019–T020): update `docs/manual/features/shaders.md`, `docs/manual/how-to/inspect-and-translate-shaders.md`, `docs/manual/features/documents-tables-and-text.md`, and `docs/manual/reference/commands.md` for `041` shader and inline enrichment changes; review via `ddon-editor`. (done 2026-12-13: updated shader, enrichment, and command reference docs + `ddon-editor` review + `xtask site` clean)
