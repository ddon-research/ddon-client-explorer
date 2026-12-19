# Implementation Plan: Performance Profiling, Tooling & Bottleneck Optimization

**Spec**: `specs/048-performance-profiling-and-optimization/spec.md`  
**Concurrency & Model Rule**: Strictly **ONE `ddon-implementer` at a time** sequentially per wave on Gemini Helium (`Model: "inherit"` — NEVER `Model: "flash"`), followed by an adversarial `ddon-reviewer`, GPG-signed wave commit, and automatic `git push origin main`.

## Summary

Add proper CPU (`samply`), heap (`dhat-heap`), build (`--timings`, `bloat`), and microbenchmark (`divan`) tooling with full PDB symbols (`[profile.profiling]`), then systematically eliminate the highest-impact measured CPU, memory, and frame-time bottlenecks across `ddon-deflate`, `ddon-schema`, `ddon-client`, `ddon-client-fs`, `ddon-export`, `ddon-render`, `ddon-cli`, and `ddon-gui`.

## Technical Context

- **Toolchain**: Rust Edition 2024 (dated nightly per `rust-toolchain.toml`), `rust-version = "1.89"` on published crates.
- **Profilers Installed**: `samply 0.13.1`, `hyperfine 2.0.0`, `wpr`/`xperf`; adding optional `dhat = "0.3"` (`ddon-cli`/`ddon-gui` only) and dev-only `divan = "0.1"`.
- **Architecture**: All 6 Spec `047` rules enforced (`ZERO_DEPS`, `NO_STRING_ERROR_API`, `GUI_UI_FREE_MODULES`, `PROCESS_ADAPTER_ONLY`, `no-raw-format-magic-in-apps`, auto-`PATHLESS`).

## Constitution Check

- **Library Purity**: `dhat` lives strictly behind `dhat-heap` on `ddon-cli` and `ddon-gui` (listed in `externals.tsv`, `deny.toml`, and `.config/hakari.toml` `[final-excludes]`). `divan` is `[dev-dependencies]` only.
- **Determinism & Parity**: Every optimization preserves byte-for-byte outputs and deterministic ordering (no nondeterministic `HashMap` iteration leaked into public outputs).
- **Safety**: `unsafe_code = "forbid"`, no `unwrap`/`panic!`/`unreachable!` in `src/`, no `#[cfg(test)]` in `src/`, `<= 800` lines per `.rs` file.

## Project Structure

- **Wave 1 (`T001`–`T002`) — Tooling**: `Cargo.toml`, `.config/hakari.toml`, `deny.toml`, `xtask/architecture/externals.tsv`, `xtask/src/profile.rs`, `xtask/src/main.rs`, `crates/{ddon-cli,ddon-gui}/{Cargo.toml,src/main.rs}`, `crates/{ddon-client,ddon-schema,ddon-export,ddon-render,ddon-gui}/benches/hot_paths.rs`.
- **Wave 2 (`T003`–`T004`) — Core Storage & Deflate**: `crates/ddon-client/src/{container,index}/`, `crates/ddon-client-fs/src/{archives.rs,verify/entries.rs}`, `crates/ddon-deflate/src/{block.rs,lib.rs}`.
- **Wave 3 (`T005`–`T006`) — Schema & Shader Pipeline**: `crates/ddon-client/src/shader_reverse/`, `crates/ddon-cli/src/shader/reverse.rs`, `crates/ddon-schema/src/{effect_list,shader,shader_package,xfs,gui_message}/`, `crates/ddon-export/src/shader/body.rs`.
- **Wave 4 (`T007`–`T008`) — Stage Export RAM, Render & GUI**: `crates/ddon-export/src/{stage,texture}/`, `crates/ddon-cli/src/stage/export.rs`, `crates/ddon-render/src/{gpu,scene}/`, `crates/ddon-gui/src/{handlers/table*,tree.rs,objects_view.rs,state/game.rs}`.
- **Wave 5 (`T009`–`T010`) — Verification & Closure**: Before/after profiling, unfiltered gates, `research/retrospective.md`, 5-pillar revalidation, close Spec `048`, return `.specify/active-specs.json` to `["045"]`.
