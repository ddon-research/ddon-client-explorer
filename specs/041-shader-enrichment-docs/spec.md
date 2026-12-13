# Feature Specification: Shader Compilation Fidelity, Inline Meta-Information Enrichment, and Documentation Completeness

**Feature Branch**: `main`

**Created**: 2026-12-13

**Status**: Closed 2026-12-13

**Input**: User request to open Spec `041` targeting shader improvements (`SH1`–`SH5`: trimmed MFX program dependency closures, SM3 semantics compilation, `.spkg` HLSL decompiler round-trip instruction identity, clean game-native shader exports without `.err`/Naga clutter), `ddon-extractor`-style inline meta-information enrichment & JP/EN lookups (`B2919`, inline GUI parity, direct text/table/class JP/EN lookups), and documentation updates (`savedata` feature page, updated shader & enrichment guides).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Trimmed MFX Pass Programs & SM3 Semantic Compilation (Priority: P1) 🎯 MVP

As a shader researcher or modder running `ddon-client-explorer shader programs`, I want each generated pass `.hlsl` file to contain only the structs, samplers, constants, and helper functions reachable from its entry point—with effect semantics mapped cleanly to Direct3D 9 Shader Model 3 semantics—so individual pass programs are concise and compile cleanly with `fxc.exe` rather than dumping all 247 MFX structs (~2,200 unused lines) and failing on unmapped semantics.

**Why this priority**: Every extracted MFX pass program currently emits ~2,200 lines of unreachable MFX declarations ahead of a ~10-line shader body, and `156 / 300` distinct pass programs are refused by `fxc` on custom MFX semantics (`ScreenPosition`, `UV_Primary`, etc.). Fixing dependency closure and SM3 semantic mapping unlocks readable, compilable effect programs.

**Independent Test**: Run `ddon-schema` unit tests verifying transitive struct/sampler/constant/function dependency closure and SM3 semantic rewriting, then run `ddon-client-explorer shader programs` on `D:\DDON_02030004\nativePC\usershader\DDOShaderPackage.mfx` (with `fxc.exe` and `root.spkg`) to verify `DDOShaderPackage.mfx.d3d9.hlsl` stays full-package while `.programs/` shrinks dramatically (e.g. `1050_ps.hlsl`) and SM3 compile/match counts improve without regressing existing compiles.

**Acceptance Scenarios**:

1. **Given** an `.mfx` file containing multiple structs, buffers, samplers, and helper functions, **When** `ProgramWriter::program` writes a pass stage's `.hlsl`, **Then** only declarations transitively referenced from the pass entry point appear in topological order, whereas `shader source` (`DDOShaderPackage.mfx.d3d9.hlsl`) continues to emit the full effect source.
2. **Given** any pass program compiled previously, **When** `fxc.exe` compiles the trimmed pass `.hlsl` with row-major packing, **Then** compilation produces the exact same bytecode as the untrimmed version.
3. **Given** `.mfx` pass parameters/outputs using custom MFX semantics (`ScreenPosition`, `UV_Primary`, etc.), **When** emitted in Direct3D 9 dialect, **Then** semantics map to valid SM3 semantics matching the compiled `.spkg` program signatures so `fxc` compiles the previously refused pass programs cleanly.

---

### User Story 2 - Instruction-Identical `.spkg` HLSL Decompilation (Priority: P1)

As a modder editing compiled `.spkg` shaders via `ddon-client-explorer shader hlsl`, I want literal `def`/`defi`/`defb` constants and instruction idioms emitted so `fxc.exe` compiles the decompiled HLSL back instruction-identically as broadly as possible across `root.spkg` (`3,104` programs) and `launcher.spkg` (`36` programs).

**Why this priority**: Currently `2,964 / 3,104` `root.spkg` programs and `23 / 36` `launcher.spkg` programs differ on `fxc` recompile, predominantly in `def` literal constant operands. Closing the dominant literal-constant and operand formatting causes turns decompiled HLSL into an accurate recompilable editing source.

**Independent Test**: Run unit tests in `crates/ddon-schema` for SM3 `def` constant formatting and instruction idioms, and measure `ddon-client-explorer shader hlsl` with `fxc.exe` against `launcher.spkg` and `root.spkg`, verifying a measurable reduction in `differs` and zero new decompiler refusals or compile failures.

**Acceptance Scenarios**:

1. **Given** an SM3 token stream containing `def`/`defi`/`defb` constant registers and literal swizzles/negations, **When** decompiled to HLSL, **Then** literal values and expression ordering reproduce the original constant allocations and SM3 instructions when compiled with `fxc /Zpr`.
2. **Given** `launcher.spkg` and `root.spkg`, **When** `shader hlsl --fxc <path>` runs, **Then** the instruction-identical count improves substantially over baseline (`13 / 36` on `launcher.spkg`, `140 / 3,104` on `root.spkg`) with zero regressions on previously matching programs.

---

### User Story 3 - Clean Game-Native Shader Export Outputs (Priority: P2)

As a reverse engineer or modder inspecting dumped or extracted shaders, I want export and decompile directories to contain only game-native artifacts (HLSL and `.asm` disassembly), without `fxc` `.hlsl.err` (or `.hlsl.o`) files cluttering the output tree and without invoking Naga WGSL conversion in export/dump steps.

**Why this priority**: Compiler failure logs (`.hlsl.err`) inside exported data directories pollute game-data trees and diffs, while WGSL translation belongs solely to the GUI viewer and `shader naga` diagnostic command.

**Independent Test**: Run `ddon-cli` unit tests and inspect directory outputs of `shader hlsl` and `shader programs` with and without `--log <dir>`, verifying zero `.err` (or `.o`) files remain in `-o <dir>` and no export/dump code path calls `shader::translate` / WGSL outside `shader naga` and GUI 3D/Inspector rendering.

**Acceptance Scenarios**:

1. **Given** `shader hlsl` or `shader programs` invoked without `--log`, **When** `fxc.exe` fails on a program, **Then** error diagnostics are recorded in the summary JSON/TSV (`hlsl.json` / `compiled.tsv`) without creating `.hlsl.err` files beside `.hlsl` in `-o`.
2. **Given** `--log <dir>` passed to `shader hlsl` or `shader programs`, **When** `fxc.exe` emits diagnostics or object binaries, **Then** compiler stderr logs are written under `--log <dir>` and never inside `-o`.
3. **Given** any CLI dump/export or GUI shader export workflow, **When** exporting game shader assets, **Then** only HLSL, `.asm`, and `.vso`/`.pso`/`.gso` token streams are emitted automatically while `shader naga` and the GUI viewer's WGSL tab stay strictly opt-in viewer/diagnostic paths.

---

### User Story 4 - `ddon-extractor`-Style Inline Meta-Information Enrichment & JP/EN Lookups (Priority: P1)

As a modder or researcher exporting JSON/YAML client documents or browsing data in `ddon-client-explorer-gui`, I want inline metadata in `ddon-extractor` style—emitting `"enriched": true` only when at least one name or file-level annotation was actually resolved, keeping GUI tables/extractors aligned with inline fields (never relying solely on a separate `"enriched"` map), attaching inline `_japanese` / `_english` translation fields consistently across resolved names and message tables, and enriching remaining unenriched high-value client classes (`rLinkageEnemy`, `savedata`, quest/item/enemy/NPC/skill/layout records).

**Why this priority**: Marking all 85+ unenriched classes with `"enriched": true` bloats documents and breaks clean round-trip expectations, GUI table extractors still read the legacy separate `"enriched"` object map rather than inline `<key>_name`/`_text`/`_japanese`/`_english` fields, and `ddon-extractor`-grade JP/EN inline lookups remain incomplete across key tables and save/linkage formats.

**Independent Test**: Run `ddon-client`, `ddon-schema`, `ddon-export`, `ddon-cli`, and `ddon-gui` unit tests plus `cargo xtask conformance enrich` on `D:\DDON_02030004\nativePC` (and `gmd.csv`), verifying: (a) documents with zero resolved names omit `"enriched": true`; (b) `--translation <csv>` attaches inline `_japanese` / `_english` fields alongside resolved names and message texts; (c) newly audited fields in `rLinkageEnemy`, `savedata`, and core game tables enrich cleanly; (d) GUI document/table handling reads inline enriched metadata seamlessly.

**Acceptance Scenarios**:

1. **Given** `export --to json --enrich <client>` run on a resource where zero names or file values resolve, **When** the document is serialized, **Then** `"enriched": true` is omitted (fixing `B2919`).
2. **Given** `export --enrich <client> --translation <csv>` on any document with resolved message indices, item/quest/stage/NPC/enemy/skill/achievement IDs, or direct message tables (`rGUIMessage`, `rMsgSet`, `rQuestTextData`), **When** exported inline, **Then** `_japanese` and `_english` fields sit cleanly beside their resolved inline field without emitting separate `"enriched"` sections.
3. **Given** a document exported inline in `ddon-gui` or loaded into **Table** (`table_extract.rs`), **When** enriched annotations are rendered, **Then** inline badges and `cResPath` jump targets work from inline fields (and preserve legacy compatibility only if needed without emitting separate sections on new exports).
4. **Given** high-value Season 2 client classes (`rLinkageEnemy`, `savedata`, quests, enemies, NPCs, items, shops, skills, layouts), **When** exported with `--enrich`, **Then** raw numeric IDs, enums, flags, and message indices resolved in client tables receive inline names and descriptions.

---

### User Story 5 - Complete & Accurate Documentation (`savedata`, Shaders, and Inline Enrichment) (Priority: P2)

As a user or developer reading the published `ddon-client-explorer` manual, I want dedicated feature documentation for `savedata` (covering PC `savedata.dat` and `edit\editdata<n>.dat` in both **GUI mode** / **CLI mode** outline style) plus updated shader and document-enrichment pages reflecting `SH1`–`SH5` and inline JP/EN metadata, all verified strictly against the codebase and `ddon-data-s2`.

**Why this priority**: `savedata` landed after `038-docs-overhaul` without a feature page in `docs/manual/features/`, and shader/enrichment pages need to stay accurate as `041` lands `--log <dir>`, dependency-closed pass programs, and inline metadata rules.

**Independent Test**: Run `cargo xtask site --data-docs D:\ddon-data-s2\docs` (0 findings) and `uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml` (0 warnings/errors), plus `ddon-editor` technical review.

**Acceptance Scenarios**:

1. **Given** `docs/manual/features/savedata.md`, `docs/manual/features/index.md`, and `zensical.toml`, **When** building the site strictly, **Then** **Features -> Save data and character edit presets** renders cleanly in wide layout with accurate CLI commands, round-trip rules, and valid `ddon-data-s2` links.
2. **Given** updated `docs/manual/features/shaders.md`, `docs/manual/how-to/inspect-and-translate-shaders.md`, `docs/manual/features/documents-tables-and-text.md`, and `docs/manual/reference/commands.md`, **When** checked by `cargo xtask site` and `ddon-editor`, **Then** every CLI flag (`--log`, `--enrich`, `--translation`, `--place`), shader workflow rule, and inline enrichment field suffix matches the implementation verbatim.

---

### Edge Cases

- What happens when an MFX pass calls nested helper functions or references a struct array member inside a global constant buffer? Dependency closure must trace struct field types, function signatures, local variables, globals/samplers, and callees transitively so `fxc` sees every required declaration without cycles failing topological output.
- What happens when `--log <dir>` cannot be created or points to an unwritable location? `shader hlsl` / `shader programs` must fail cleanly with `Failure::Output` instead of silently panicking or dropping `.err` files into `-o`.
- What happens when `export --enrich` resolves 0 field names in `data` and 0 file-level values (`Placement::Inline`)? Wait: omitting `"enriched": true` must keep the JSON/YAML document schema-valid and consistent with unit tests in `ddon-export/tests/it/enrich_inline.rs`.
- What happens when a document contains an inline `<key>_name_japanese` or `<key>_name_english` collision with an existing binary struct field? `DocumentError::Collision` must still refuse collisions explicitly rather than overwriting raw binary fields.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: `ProgramWriter::program` (`crates/ddon-schema/src/shader/source/program.rs`) MUST compute the transitive dependency closure of structs, constant buffers/globals, samplers, and functions reachable from a pass entry point and emit only reachable declarations in topological order, while `Effect::effect_source` (`shader source`) continues emitting the full effect file.
- **FR-002**: `crates/ddon-schema/src/shader/source/direct3d9.rs` MUST map MFX custom semantics (`ScreenPosition`, `UV_Primary`, and related pass semantics verified against `DDOShaderPackage.mfx` + `root.spkg`) to valid SM3 semantics so `fxc` compiles the pass programs that currently fail semantic validation.
- **FR-003**: `crates/ddon-schema/src/shader_package/hlsl.rs` and `hlsl/statement.rs` MUST improve `.spkg` decompilation (starting with `def`/`defi`/`defb` literal constant emission and dominant diff classes) to measurably increase instruction-identical `fxc` recompile counts on `root.spkg` and `launcher.spkg` without regressing any existing passing program.
- **FR-004**: `crates/ddon-cli/src/shader/{disasm,hlsl,source}.rs` MUST NOT write `.hlsl.err` files into `-o <dir>`; compiler logs MUST either stay in memory or be written under `--log <dir>` when provided.
- **FR-005**: Game-native formats (HLSL and `.asm`) MUST be the only outputs produced by shader export/dump pipelines; `shader naga` WGSL MUST remain strictly a GUI viewer / explicit diagnostic command path.
- **FR-006**: `crates/ddon-schema/src/document.rs` / `document/inline.rs` MUST emit `"enriched": true` only when at least one enriched field (`named` or `file` entry with a resolved name) was actually written to the document (`B2919`).
- **FR-007**: `crates/ddon-gui/src/handlers/table_extract.rs` (and GUI export callers) MUST extract badges, JP/EN text, descriptions, and `cResPath` jump targets from inline enrichment fields (`<key>_name`/`_names`/`_text`/`_path`/`_japanese`/`_english`/`_description`) alongside any legacy fallback rather than requiring a separate top-level `"enriched"` object.
- **FR-008**: `crates/ddon-client/src/enrich/` (`enrich.rs`, `inline.rs`, `rules.rs`, `enum_rules.rs`, `translation.rs`) MUST consistently attach inline JP/EN lookup fields (`_japanese` / `_english`) and expand coverage for missing high-value fields/classes (`rLinkageEnemy`, `savedata`, and audited client tables) using client evidence.
- **FR-009**: `docs/manual/features/savedata.md`, `docs/manual/features/index.md`, `docs/manual/features/shaders.md`, `docs/manual/how-to/inspect-and-translate-shaders.md`, `docs/manual/features/documents-tables-and-text.md`, `docs/manual/reference/commands.md`, and `zensical.toml` MUST be updated to document `savedata`, trimmed MFX programs, `--log`, and inline JP/EN enrichment accurately in British spelling with zero provenance markers.
- **FR-010**: Every code change MUST respect the hexagonal architecture (`crates.tsv`, `externals.tsv`), 800-line file limit, no `unsafe`/`unwrap`/`panic!`, and pass `cargo xtask check` + targeted `cargo xtask conformance <families>`.

### Key Entities

- **ProgramClosure (`ProgramWriter`)**: Reachable subgraph of MFX structs, globals, samplers, and helper functions seeded by a pass technique's vertex/pixel entry points.
- **CompilerLogPolicy (`Disassembler`)**: Output routing for `fxc` stderr/temp artifacts (in-memory capture or explicit `--log <dir>`, keeping `-o <dir>` restricted to game artifacts).
- **InlineEnrichment (`Placement::Inline` / `Named`)**: Field-adjacent metadata (`<key>_name`, `<key>_names`, `<key>_text`, `<key>_path`, `<key>_description`, `_japanese`, `_english`) gated by actual resolved output for `"enriched": true`.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On `D:\DDON_02030004\nativePC\usershader\DDOShaderPackage.mfx`, `shader programs` cuts pass files like `1050_ps.hlsl` from ~2,200 lines down to their minimal dependency closure while producing identical `fxc` compiled output on all previously compiling programs, and MFX SM3 semantic mapping drops semantic compile refusals substantially from the `156 / 300` baseline.
- **SC-002**: On `root.spkg` (`3,104` programs) and `launcher.spkg` (`36` programs), `shader hlsl --fxc` achieves a verified measurable increase in `instruction_identical` / `byte_identical` matches over baseline (`140 / 3,104` and `13 / 36`) with zero `.hlsl.err` files written to `-o`.
- **SC-003**: Exporting documents with `export --to json --enrich` emits `"enriched": true` strictly on documents where at least one name or file-level annotation resolved, keeping unenriched classes clean without the extra `"enriched": true` field.
- **SC-004**: Inline JP/EN translation lookups and expanded table/class rules (`rLinkageEnemy`, `savedata`, audited client classes) pass unit tests and `cargo xtask conformance enrich` on `D:\DDON_02030004\nativePC`.
- **SC-005**: `cargo xtask site --data-docs D:\ddon-data-s2\docs` exits 0 with zero findings and `uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml` builds every page cleanly with `--strict`.
- **SC-006**: `cargo xtask check` passes (`schemas --check`, `hakari`, `lint`, `deny`, `coverage >= 80%`) with clean GPG-signed commits pushed to `origin/main`.
