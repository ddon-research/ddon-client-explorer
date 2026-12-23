---
name: ddon-enrich-format
description: End-to-end procedure for enriching a DDON Season 2 resource class or format (PC/PS4, including 02030010 readiness) inside ddon-client-explorer's pure domain crates.
---

# Enriching a Format or Class in `ddon-client-explorer`

## Rules
- Layouts come from defining client code/headers (`rMaterial.h`, `cTextData::load`, etc.) — never guessed from a sample alone. Use `ddon-ida-audit` when a layout is missing.
- Keep format code in pure domain crates (`ddon-schema`, `ddon-client`, `ddon-export`): zero `std::fs`, `std::env`, `std::process`, or `std::net`.
- Convert binary widths with `try_from` (or reasoned `#[expect]`); zero `unsafe`, `unwrap`, `panic!`, `unreachable!`. Return ordered collections (`BTreeMap`, sorted `Vec`). Keep `.rs` files `<= 800` lines, functions `<= 85` lines, cognitive complexity `<= 15`.

## Workflow
1. **Model & reader/writer:** extend the existing module in `crates/ddon-schema/src/` (no new crate for a format). Preserve unknown/trailing bytes cleanly; never refuse a valid game file.
2. **Unit tests (`tests/it/`):** add `rstest` case tables covering empty, single, many, zero, max, off-by-one, malformed, and byte-for-byte round-trip. Never add `#[cfg(test)]` in `src/`.
3. **Schemas & public API:** run `cargo xtask schemas --check` (regenerate with `cargo xtask schemas` if drifted) and check `xtask/public-api/` via `cargo xtask doc` before release milestones.
4. **Guards & conformance:**
   - Keep `fields_edits_non_regression_guard_has_zero_opaque_and_meets_floor` green (`opaque == 0`, `editable >= 276`).
   - Add a fast named conformance row (no `walked()` without `#[ignore = "milestone: ..."]`) and run `cargo xtask conformance <family>`.
   - When validating newer Season 2 clients (`D:\DDON_02030010\nativePC`), test against explicit paths and record any version differences cleanly.
5. **Close** using `ddon-wave-close`.
