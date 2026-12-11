Slots: none.

# Brief: plan-EXPLORER-AUDIT-1: the explorer measured against this repository's architecture, test and writing practices (037 B23)

Role: researcher, plan-EXPLORER-AUDIT-1. Time box: 45 minutes. Read only: write only your report under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/explorer-audit-1/`.

IDA: none.

## Why

The user, 2026-11-30, on the explorer (`D:/ddon-client-explorer`, main 621bce9): it was to follow this repository's established practices, and it does not:

- **Writing:** comments describe outside things instead of the code as it is. Example: `crates/ddon-cli/src/docs_check/sources.rs` opens with "The reconstruction's headers as the third witness …". Nobody needs a count of witnesses; a comment documents the as-is state, without references to the reconstructor, its harness, goldens, packages or how a fact was found.
- **Architecture:** `docs_check` (a development check of the docs against the schema) sits inside `ddon-cli`, a product crate. Separation of concerns puts development tooling in a tools crate (as this repository keeps `xtask` and `tools/*` beside the product crates), never in a crate users ship.
- **Tests:** `docs_check/tests.rs` and `tests_read.rs` sit inside `src/`. This repository moved its whitebox tests to tests that drive a crate's public API (spec 035's test units work).

## Read, in this repository

- `AGENTS.md` (Architecture, Tests, the Rust rules) and every `.claude/rules/*.md` that applies to Rust code (`guards.md`, `docs.md`, `performance.md`).
- `docs/how-to/write-documentation.md` (the writing contract) and `docs/explanation/architecture/` (the crate building blocks and their dependency rules).
- `specs/034-rust-modernization/spec.md` and `specs/035-engineering-workflow/spec.md` (the refactorings, the test rules, the guards), with `section … --list` to pick sections rather than reading them whole.
- `.ast-grep/rules/` (18 rules) and `Cargo.toml`'s `[workspace.lints]`.

## Questions

1. **Writing:** every comment and doc string in the explorer (`crates/`, `xtask/`, `README.md`, `docs/`) that refers to the reconstructor, its harness, pc32 "translators", goldens, witnesses, packages, phases (E1, E3B …) or the history of a finding instead of the as-is state. Count per file, list each with a proposed as-is rewrite (or "cut").
2. **Architecture:** each crate's responsibility and its dependencies; which modules are development tooling in a product crate (`docs_check`, `fields`, anything else) and where each belongs (an xtask command or a `tools/` crate); whether the product crates' dependency direction matches this repository's rules (library crates without process, file or CLI concerns; a domain layer below; no reaching into another crate's internals). Propose the target layout.
3. **Tests:** every test file inside `src/` (`tests.rs`, `tests_*.rs`, inline `mod tests`) and which private items it reaches; which can drive a public API from the crate's `tests/` directory; which test structure rather than behaviour.
4. **Rust rules:** the lints, guards and conventions this repository enforces that the explorer lacks (clippy lint set, ast-grep rules that apply to any Rust code, file-size pin, typed errors, ordered returns, no wide tuples, two-variant enums for literal bools, `try_from` widths). Which can be ported as they are.
5. **The explorer's `AGENTS.md`:** the rules it should gain so the next agent writes it right the first time.

## Report

`research/explorer-audit-1/report.md`: a findings table (severity, file:line, quote, rule broken with its source here, fix), the proposed target layout, the proposed `AGENTS.md` additions as text, and the refactor cut into packages with disjoint files (E3G-CLASSES works in `crates/ddon-schema` until it merges; say which package must wait for it). A summary of at most 300 words.
