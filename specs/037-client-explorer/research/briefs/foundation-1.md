Slots: none.

# Brief: plan-FOUNDATION-1: the explorer's rules written into its repository, its hygiene fixed, and the rules made mechanical (037 B28)

Role: implementer, plan-FOUNDATION-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

## Where you work

- **Only** in the explorer worktree `D:/ddon-client-explorer-wt/foundation-1` (branch `foundation-1`, from the explorer's `main` at 621bce9). Never modify `C:/ddon-dwarf-reconstructor-rust` (read only for you). Never push: the coordinator merges.
- Its gate is `cargo xtask check`. No receipts, trains or corpus. Conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` where a change can move bytes.

## Why

The user, 2026-11-30, found the explorer repeating mistakes this repository corrected long ago. Three reports measured it; read their summaries and the tables this brief names:
- `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/explorer-audit-1/report.md` (findings W1-W15, A1-A8, T1-T2, R1-R3, D1; its "Proposed AGENTS.md additions" and package A);
- `…/explorer-design-1/report.md` (the target design; this package does none of its code);
- `…/lessons-1/report.md` (§3, the bootstrap checklist, and §4).

This package is the foundation every later package builds on: the rules live in the explorer's own `AGENTS.md` and in mechanical guards, not in briefs.

## The rules (binding for your own changes too)

- **Writing:** a comment, doc string or doc page states what the code does and what the data is, as it is now. It never names the reconstructor or its harness, another project a fact came from, a task, plan, phase or package id (E3C, plan-…), a ruling, a date, a count of files measured, or how a finding was made. A layout cites its source by the header or function that defines it (`rMaterial.h`, `cTextData::load`). Domain words, not provenance ("the member's offset in memory", not "DWARF's member offset").
- **Architecture:** domain-driven design and hexagonal architecture: one pure domain library (formats as modules, bytes in and out, no file system, process or environment access), adapters at the edge, development tooling in `xtask` or `tools/` only, never in a crate users ship. A crate boundary needs a reason; a new format is a module, not a crate. Third-party code is a dependency, never a source copy.
- **Tests:** in each crate's `tests/` directory, driving its public API; no `#[cfg(test)] mod tests` in `src/`; never widen an item to `pub` for a test.
- **Coverage:** the explorer reads and writes every season 2 client file; it never refuses one because the game's own load would.
- **Dropped here, never in the explorer:** typos (dropped 2026-11-29), Python helpers and generators (xtask instead), project-history folders, vendored sources, exact pins.

## The work

1. **`AGENTS.md`:** add the sections Architecture, Writing and Tests (the audit's proposed text, with the rules above), Coverage, and a short "Never" list (the dropped items). Remove typos from it. Keep it generic: no task ids, no history.
2. **Hygiene (audit package A):**
   - typos: delete `typos.toml`, xtask's step, CI's install and step.
   - zlib: replace `vendor/zlib-bitexact-rs` with `zlib-bitexact-rs = { git = "https://github.com/ddon-research/zlib-bitexact-rs", tag = "v0.131.1-level6" }` (the fork's README states the patch and why); delete `vendor/` and the workspace `exclude`; `deny.toml` `[sources]` `allow-git` for the fork's URL; refresh `Cargo.lock`; check the level-6 recompression once (the container's tests and `verify --recompress` on a sample).
   - `scripts/dti_table.py` becomes `cargo xtask dti --source <docs> [--check]` with an outcome test; delete `scripts/`.
   - `docs/research/`: delete it from the repository (its measurements live in the coordinating repository's specs); a user-facing fact it holds (archive rewriting keeps an entry's stored stream when no recompression reproduces it) goes into a doc page later (FOUNDATION's docs package), not here.
   - README: cut it to a short entry point (what the project is, build, the commands in one table, licence): no task ids, phases, counts or "today".
3. **Writing fixes outside `crates/ddon-schema`:** the audit's W5, W8 (non-schema files), W9 (xtask), W10, W11 where outside schema. `crates/ddon-schema/**` is left to the category packages that rewrite it.
4. **Mechanical guards (lessons §4: mechanisms over instructions):**
   - an ast-grep rule (`.ast-grep/rules/`, `sgconfig.yml`, run by `cargo xtask lint`) refusing comments and doc strings that name `reconstruct`, `harness`, `golden`, `witness`, a task or plan id pattern (`\bE[0-9][A-Z]?\b` in prose, `plan-[A-Z]`), each match naming the fix; it reports `crates/ddon-schema` as a counted backlog until the category packages clean it (an allowlist of those files with the reason, shrinking to empty);
   - the lints the audit lists (R1: `panic_in_result_fn`, `unwrap_in_result`, `unreachable`, `print_stdout`, `impl_trait_redundant_captures`), and the portable ast-grep rules (its "as they are" list);
   - a guard that no `#[cfg(test)]` appears under `crates/*/src/` (an allowlist of today's files, shrinking to empty as packages move their tests).
5. **The toolchain:** follow this repository: a dated nightly in `rust-toolchain.toml` (the newest with clippy, rustfmt and llvm-tools on Windows), as here, unless a dependency breaks on it (then say so).

## Done

- Each item done or left with its reason; the guards' allowlists with their counts.
- `cargo xtask check` passes, with signed commits.
- Your final message: what changed, the counts, what is left.
