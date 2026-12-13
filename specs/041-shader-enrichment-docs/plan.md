# Implementation Plan: Shader Compilation Fidelity, Inline Meta-Information Enrichment, and Documentation Completeness

**Branch**: `main` | **Date**: 2026-12-13 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/041-shader-enrichment-docs/spec.md`

## Summary

Spec `041` closes the post-`037` shader fidelity, inline meta-information enrichment (`ddon-extractor` style), and documentation gaps across six strictly sequential waves (executed **one subagent at a time** on this machine):

1. **Wave 1 (`SH1`)**: Compute transitive dependency closure inside `crates/ddon-schema/src/shader/source/program.rs` so each `.programs/*.hlsl` emits only reachable structs, constants, samplers, and functions while `DDOShaderPackage.mfx.d3d9.hlsl` keeps the full effect dump; verify with `fxc`.
2. **Wave 2 (`SH5` + `SH4`)**: Remove `.hlsl.err` (and `.hlsl.o` clutter) from shader `-o` output directories via `--log <dir>` / temp/in-memory stderr capture in `crates/ddon-cli/src/shader/`, and enforce HLSL + `.asm` only in dump/export paths (`shader naga` WGSL stays GUI/diagnostic-only).
3. **Wave 3 (`SH3`)**: Map custom MFX semantics in `crates/ddon-schema/src/shader/source/direct3d9.rs` against compiled `.spkg` evidence to compile the `156 / 300` currently refused pass programs with `fxc`.
4. **Wave 4 (`SH2`)**: Upgrade `crates/ddon-schema/src/shader_package/hlsl.rs` and `hlsl/statement.rs` literal `def` constant handling and SM3 instruction reconstruction to raise `instruction_identical` counts across `root.spkg` and `launcher.spkg`.
5. **Wave 5 (`B2919` + `ENRICH-GUI-1` + `ENRICH-JPEN-1` + `ENRICH-COV-1`)**: Gate `"enriched": true` strictly on actual resolved enrichments, update GUI `table_extract.rs` / preview extractors to consume inline fields natively without requiring a separate `"enriched"` section, verify consistent inline `_japanese` / `_english` lookups (including direct text resources), and close remaining high-value class/table gaps (`rLinkageEnemy`, `savedata`, etc.).
6. **Wave 6 (`DOCS-041-1` + `DOCS-041-2`)**: Author `docs/manual/features/savedata.md`, update `shaders.md`, `inspect-and-translate-shaders.md`, `documents-tables-and-text.md`, `commands.md`, `features/index.md`, and `zensical.toml`, review via `ddon-editor`, and verify with `cargo xtask site`, `zensical build --strict --clean`, and `cargo xtask check`.

## Technical Context

**Language/Version**: Rust Edition 2024 (workspace MSRV `1.89`, pinned dated nightly in `rust-toolchain.toml`)

**Primary Dependencies**: `binrw`, `serde`, `serde_json`, `serde-saphyr`, `schemars`, `thiserror`, `clap`, `naga` (GUI/diagnostic only), `csv`, `sha1`; external `fxc.exe` (`Windows Kits\10\bin\...\x64\fxc.exe`) for SM3 compile/disassembly verification; `zensical` via `uv` for docs.

**Storage**: Client archives and loose assets on `D:\DDON_02030004\nativePC` (read-only) + `D:\DDON_02030004\gmd.csv`; no binary game files committed to git.

**Testing**: `cargo xtask check` (`schemas --check`, `hakari`, `lint`, `deny`, `coverage`), `cargo xtask conformance <families>`, `cargo xtask site --data-docs D:\ddon-data-s2\docs`, `uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml`.

**Target Platform**: Windows 11 (`x86_64-pc-windows-msvc`, PowerShell / Git Bash, no WSL)

**Project Type**: Multi-crate hexagonal Rust workspace (`ddon-schema`, `ddon-client`, `ddon-export`, `ddon-cli`, `ddon-gui`, `ddon-render`, `xtask`) + Zensical documentation site

**Performance Goals**: `shader programs` trimmed output smaller and faster for `fxc` to compile; shader export dumps free of extra disk error files; GUI/enrichment traversal keeps O(records) linear cost without extra scans.

**Constraints**:
- **Strict Concurrency Cap**: Maximum **1 active subagent at a time** on this machine (sequential waves).
- **Model Constraint**: Gemini 4 Hydrogen (`inherit`) / Neon (`pro`) only.
- **Repo Isolation**: Zero reads/writes to `C:\ddon-dwarf-reconstructor-rust`.
- **Worktree Hygiene**: Run `xtask` inside worktrees using `--target-dir C:/Users/morph/.cargo/xtask-<tag>` (cleaned on landing) to avoid Windows `MAX_PATH`; run `zensical` from `D:\ddon-client-explorer`.

**Scale/Scope**: `3,104` `root.spkg` + `36` `launcher.spkg` shader programs, `300` distinct MFX pass programs, `297` resource classes + `savedata`, `54` documentation pages.

## Constitution Check

- **Hexagonal Architecture**: Shader closing/decompilation/semantic logic lives purely in `ddon-schema`; enrichment rules/translations stay in `ddon-client` (`#[cfg(feature = "document")]` / `enrich`); `--log <dir>` and `fxc` process spawning stay in `ddon-cli`; GUI display consumes inline data in `ddon-gui`. Zero `crates.tsv` / `externals.tsv` / pure-crate violations required.
- **No Unbounded / Hacky Workarounds**: All tests go into `crates/*/tests/it/` or `tests/conformance/`, never `#[cfg(test)]` in `src/`. Zero `unsafe`, zero `unwrap()`, zero `panic!`, max 800 lines per `.rs` file.
- **Documentation Integrity**: British spelling, present-tense as-is prose, no provenance comments or package-ID-like tokens in `docs/`, checked by `ast-grep`, `xtask site`, and `ddon-editor`.
- **Signing & Clean History**: All commits on `main` GPG-signed (`git commit -S`), zero `Co-Authored-By:` trailers, worktrees cleaned immediately on landing.

## Project Structure

### Documentation (this feature)

```text
specs/041-shader-enrichment-docs/
├── spec.md              # Feature specification (US1..US5, FR-001..FR-010, SC-001..SC-006)
├── plan.md              # This implementation plan
├── tasks.md             # Ordered tasks (T001..T024) + backlog items (B2919..B2929)
└── research/            # Bounded research/audit notes if needed (zero scripts retained)
```

### Source Code (repository root)

```text
crates/
├── ddon-schema/src/
│   ├── document.rs & document/inline.rs   # B2919: gate "enriched": true on actual enrichments
│   ├── shader/source/{program.rs, direct3d9.rs}  # SH1 closure, SH3 SM3 semantics
│   └── shader_package/{hlsl.rs, hlsl/statement.rs}  # SH2 def constants & instruction parity
├── ddon-client/src/enrich.rs & enrich/{inline.rs, rules.rs, enum_rules.rs, translation.rs}
│                                          # ENRICH-JPEN-1, ENRICH-COV-1
├── ddon-cli/src/shader/{disasm.rs, hlsl.rs, source.rs}  # SH4, SH5 (--log <dir>, clean -o)
└── ddon-gui/src/handlers/{table_extract.rs, ...}        # ENRICH-GUI-1 inline metadata support

docs/
├── manual/features/{index.md, savedata.md, shaders.md, documents-tables-and-text.md}
├── manual/how-to/inspect-and-translate-shaders.md
└── manual/reference/commands.md
```

**Structure Decision**: All changes fit within existing crate boundaries and module hierarchies (`ddon-schema`, `ddon-client`, `ddon-cli`, `ddon-gui`, and `docs/`). No new workspace crates or external dependencies are needed.

## Wave Dependencies (Strictly 1 Subagent at a Time)

1. **Wave 1 (`SH1` / `B2920`)** — Independent; establishes clean MFX pass programs first so Wave 3 semantic compilation tests run quickly.
2. **Wave 2 (`SH5`+`SH4` / `B2924`+`B2923`)** — Cleans `Disassembler` output routing (`--log <dir>`) before Wave 3/Wave 4 `fxc` batch verifications run.
3. **Wave 3 (`SH3` / `B2922`)** — Builds on clean trimmed MFX programs (Wave 1) and clean logging (Wave 2) to resolve custom SM3 semantics.
4. **Wave 4 (`SH2` / `B2921`)** — Independent decompiler work; benefits from clean `--log` (Wave 2) during `root.spkg`/`launcher.spkg` `fxc` checks.
5. **Wave 5 (`B2919`, `B2925` `ENRICH-GUI-1`, `B2926` `ENRICH-JPEN-1`, `B2927` `ENRICH-COV-1`)** — Split into at most two sequential packages:
   - **5a (`B2919` + `ENRICH-GUI-1`)**: Clean `"enriched": true` gating + GUI inline extraction alignment.
   - **5b (`ENRICH-JPEN-1` + `ENRICH-COV-1`)**: Audit & expand JP/EN lookups and unenriched class coverage (`rLinkageEnemy`, `savedata`, etc.).
6. **Wave 6 (`B2928` `DOCS-041-1` + `B2929` `DOCS-041-2`)** — Final documentation wave after all CLI/GUI/shader/enrichment flags and outputs stabilize, followed by `ddon-editor` review and full validation gates.
