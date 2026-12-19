# Implementation Plan: Domain Abstractions, Deduplication & Architectural Guards

**Spec**: `specs/047-domain-abstractions-dedup-and-arch-guards/spec.md`  
**Concurrency & Model Rule**: Strictly **ONE `ddon-implementer` at a time** sequentially per wave on Gemini Helium (`Model: "inherit"` — NEVER `Model: "flash"`), followed by an adversarial `ddon-reviewer` before every wave commit, and a milestone step-back between waves.

## Summary

Eliminate ~3,000+ LOC of semantic and structural code duplication, collapse scattered enums and anemic domain models into rich domain types and generic/trait-level abstractions, unify the duplicated `stage` import/foreign-mesh engine and app-layer pipelines, and lock in 6 principled, zero-violation architectural unit tests (with planted-violation must-fail/must-pass tables) before resuming Spec `045` Wave 4.

## Technical Context

- **Language / Toolchain**: Rust Edition 2024 (dated nightly per `rust-toolchain.toml`), `rust-version = "1.89"` on published crates.
- **Architecture**: Hexagonal DDD (`xtask/architecture/{crates,externals}.tsv`), `ddon-render-api` pure `std`-only zero-dep contract, `ddon-client-fs` sole subprocess/filesystem adapter.
- **Verification**: `cargo hakari`, `cargo xtask deny`, `cargo xtask lint` (fmt, clippy `-D warnings`, ast-grep tests + scan, 800-line pin), `cargo xtask public-api --check`, `cargo xtask doc`, `cargo xtask release-check`, `cargo xtask conformance`, and `RUST_TEST_THREADS=1 cargo xtask check`.

## Constitution Check

- **Domain Purity**: Pure helpers/domain methods live exclusively in `ddon-schema`, `ddon-client`, `ddon-render-api`, and `ddon-export`. No `std::fs`/`std::env`/`std::process`/`std::net` in pure crates.
- **Zero-Dep Contract**: `ddon-render-api` stays `std`-only with zero normal/build deps and no `workspace-hack`.
- **Safety & Hygiene**: `unsafe_code = "forbid"`, no `unwrap`/`panic!`/`unreachable!` in libs, no `#[cfg(test)]` in `src/`, every `.rs` file `<= 800` lines, zero provenance wording in comments.
- **Testing**: Planted-violation `#[rstest]` tables for all new architectural rules; no vendored code or committed game files.

## Project Structure

- **Wave 1 (`T001`–`T002`) — Principled Architectural Unit Tests**:
  - `xtask/src/architecture.rs`, `xtask/tests/it/architecture.rs`, `deny.toml`
  - `.ast-grep/rules/no-raw-format-magic-in-apps.yml`, `.ast-grep/rule-tests/no-raw-format-magic-in-apps-test.yml`
- **Wave 2 (`T003`–`T004`) — Centralized Enums & Zero-Dep Shared Contracts**:
  - `crates/ddon-render-api/src/`, `crates/ddon-render/src/`, `crates/ddon-schema/src/`, `crates/ddon-client/src/`, `crates/ddon-export/src/`, `crates/ddon-gui/src/ux/settings.rs`
- **Wave 3 (`T005`–`T006`) — Rich Domain Models & Core Pure Abstractions**:
  - `crates/ddon-schema/src/{material,shader,effect_list,xfs}/`, `crates/ddon-client/src/deps/`, `crates/ddon-export/src/{texture,gui,sound,modding}/`
- **Wave 4 (`T007`–`T008`) — Unified Stage Engine, Generic App Pipelines & Rich `Scene`**:
  - `crates/ddon-export/src/stage/`, `crates/ddon-cli/src/{stage,archive_input.rs}`, `crates/ddon-gui/src/{platform,objects,export_io}/`, `crates/ddon-render/src/{scene,gpu}/`
- **Wave 5 (`T009`–`T010`) — Snapshots, Full Gates & Closure**:
  - `xtask/public-api/*.txt`, `specs/047-domain-abstractions-dedup-and-arch-guards/research/retrospective.md`, `.specify/active-specs.json`
