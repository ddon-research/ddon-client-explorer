# Implementation Plan: Season 1 Feature Parity (Stage 3D, Equipment/NPC, Effects, Map/GUI & xtask)

**Branch**: `main` | **Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/053-season1-feature-parity/spec.md`

## Summary

Close the remaining feature-level parity gaps between Season 2 (`02030004`–`02030010`) and Season 1 (`01010004`–`01020003`) across `ddon-client`, `ddon-export`, `ddon-cli`, `ddon-gui`, and `xtask`. Spec 052 already achieved full byte-for-byte schema read/write (`258/258` classes), `names export` (`9/10`), `catalog export` (`39/43`), shader round-trips (`V33`/`V36`), and document/media round-trips. Spec 053 eliminates the remaining Season 2-only variant pattern matches in stage 3D export/editing, stage events/tree/deps, map overlays, `ItemList::V47` equipment/NPC 3D assembly, `EffectProvider::V16` deps/inspector/preview, `CharParamEnemy::V3`, `AreaInfo::V2S1`, GUI build-switch catalogue invalidation, `rTbl2` enrichment rules (`CPawnAIActionS1`), and `xtask conformance` env selection.

## Technical Context

**Language/Version**: Rust (dated nightly per `rust-toolchain.toml`, edition 2024, preserving workspace `rust-version` on published crates)

**Primary Dependencies**: Existing workspace crates only (`ddon-schema`, `ddon-client`, `ddon-export`, `ddon-cli`, `ddon-gui`, `ddon-client-test`, `xtask`) — no new third-party dependencies expected.

**Storage**: Read-only client folders (`D:\DDON_01010004\nativePC`, `D:\DDON_02030004\nativePC`); private IDA database copies under `target/ida/<name>/` (deleted after audit).

**Testing**: Synthetic `rstest` unit tables in `crates/*/tests/it/`, fast named `DDON_CLIENT_S1_DIR`-gated conformance rows in `crates/ddon-cli/tests/conformance/client_01010004.rs` (zero `walked()`), `cargo xtask check`, `cargo xtask doc`, `cargo xtask public-api --check`, `cargo xtask schemas --check`.

**Target Platform**: Windows first (Git Bash / PowerShell, no WSL), PC Season 1 (`01010004`–`01020003`) and Season 2 (`02030004`–`02030010`).

**Project Type**: Multi-crate Rust workspace (pure domain crates + adapters + CLI + GUI + `xtask`).

**Performance Goals**: Named Season 1 conformance rows complete in seconds in debug builds; GUI build name typing must not trigger full catalogue reloads on every keystroke.

**Constraints**:
- Preserve `0.2.0` public API compatibility (strictly additive snapshots).
- No `.rs` file over 800 lines (`crates/ddon-gui/src/objects/files.rs` is at 797 lines and `crates/ddon-gui/src/state.rs` is at 784 lines — split before growing).
- No guessed binary field layouts (`ItemParamV47` and `CWarpLocationS1` require `PC_01010004` / `D:\ddon-data-s1` evidence).
- Pure crates (`ddon-schema`) remain free of `std::fs`, `std::env`, `std::process`, `std::net`.
- Zero provenance in Rust comments, doc strings, test names, or `docs/`.
- Sequential low-CPU/RAM builds/tests when requested (`CARGO_BUILD_JOBS=2`, `RAYON_NUM_THREADS=2`).

**Scale/Scope**: 5 waves (`T001`–`T014`, `B3023`–`B3036`) spanning targeted variant arms, one read-only IDA audit, two conceptual file splits, `xtask conformance` env selection, expanded named conformance tests, docs sync, and 5-pillar retrospective.

## Constitution Check

- **Hexagonal Architecture / Pure Domain**: All format readers/writers/accessors stay in `ddon-schema` (pure); stage/NPC/effect logic stays in `ddon-client` / `ddon-export`; file/env handling stays in `ddon-cli`, `ddon-client-test`, and `xtask`.
- **Evidence First**: `ItemParamV47` equipment fields and `CWarpLocationS1` `field_04`/`field_08` are gated on `ddon-researcher-ida` audit before editing schemas or accessors.
- **No Unrequested Churn**: `0.2.0` public API stays strictly additive; Season 2 code paths remain unchanged; absent Season 1 tables (`land_list.lai`, `field_area_list`, `map_spot_data`) are not fabricated.
- **File Size & Structural Budgets**: Split `ddon-gui/src/objects/files.rs` (797/800) before adding `ItemList::V47` / `CharParamEnemy::V3` arms; extract helper from `ddon-gui/src/state.rs` (784/800) if needed for debounced catalogue reload.
- **Season 3 Extensibility**: Prefer canonical enum projection methods (`to_table`, `to_records`, `to_info`, `to_points`, etc.), data-driven build-range tables, and table-driven `xtask` conformance env mapping over per-season match arms scattered across consumer crates, so Season 3 (`03xxxxxx`) plugs in cleanly by adding schema variants and projection arms in one place.
- **Spec Closure Rule**: Write `specs/053-season1-feature-parity/research/retrospective.md` covering docs, tests, performance (including post-spec CPU and heap profiling runs), `xtask` tools, and `.agents/` harness/hooks before closing `spec.md` and clearing `.specify/active-specs.json`.

## Project Structure

### Documentation (this feature)

```text
specs/053-season1-feature-parity/
├── spec.md                     # Feature specification (Draft)
├── plan.md                     # This file
├── tasks.md                    # Wave-ordered tasks and backlog items
└── research/
    ├── s1-item-warp-audit.md   # Wave 2 read-only IDA report (created during execution)
    └── retrospective.md        # Wave 5 5-pillar retrospective (created before closure)
```

### Source Code (repository paths touched by Spec 053)

```text
crates/ddon-schema/src/
├── item_list.rs, item_list/season1.rs     # Wave 2: additive ItemList::V47 equipment accessors (post-audit)
└── tbl2/season1/tables.rs                 # Wave 2: CWarpLocationS1 update only if IDA proves an id field

crates/ddon-client/src/
├── index/stage.rs                         # Wave 1: OmParamTable::V54
├── index/stage_tree.rs                    # Wave 1: StageInfo::V74
├── stage_events.rs                        # Wave 1: StageInfo::V74
├── deps/stage.rs                          # Wave 1: StageInfo::V74
├── deps/effect.rs                         # Wave 3: EffectProvider::V16
└── enrich/class_rules.rs                  # Wave 4: CPawnAIActionS1 + S1 rTbl2 audit

crates/ddon-export/src/
├── stage.rs                               # Wave 1: StageLayout::V82 3D export
└── npc/look.rs                            # Wave 2: ItemList::V47 NPC look assembly

crates/ddon-cli/
├── src/map.rs                             # Wave 1: StageInfo::V74, FieldMapData::V9
└── tests/conformance/client_01010004.rs   # Wave 4: expanded named S1 rows

crates/ddon-gui/src/
├── stage_scene/edit.rs                    # Wave 1: StageLayout::V82 placement editing
├── objects.rs                             # Wave 1: StageInfo::V74; Wave 2: ItemList::V47
├── field_map/plan.rs                      # Wave 1: FieldMapData::V9
├── objects_panel/data_areas.rs            # Wave 1: FieldMapData::V9
├── objects_panel/item.rs                  # Wave 2: ItemList::V47
├── objects/domains.rs                     # Wave 2: ItemList::V47
├── objects/domains/equipment.rs           # Wave 2: ItemList::V47
├── objects/domains/areas.rs               # Wave 3: AreaInfo::V2S1
├── objects/files.rs (+ split submodule)   # Wave 2/3: split <800 lines, ItemList::V47, CharParamEnemy::V3
├── objects/item_npc_3d.rs                 # Wave 2: ItemList::V47
├── handlers/effects.rs                    # Wave 3: EffectProvider::V16
├── handlers/effects_3d/asset.rs           # Wave 3: EffectProvider::V16
└── state.rs (+ helper submodule if needed)# Wave 3: committed build-change catalogue reload

xtask/src/main.rs                          # Wave 4: standalone S1/02030010 conformance env selection
```

**Structure Decision**: Reuse existing crate and module boundaries throughout; split only `ddon-gui/src/objects/files.rs` (797/800 lines) and optionally extract a small helper from `ddon-gui/src/state.rs` (784/800 lines) to stay cleanly under the 800-line pin.

## Wave Plan

1. **Wave 1 — Stage 3D Export, Stage Tree/Events/Deps & Map Overlays (`US1`, `T002`–`T004`)**: `OmParamTable::V54`, `StageLayout::V82` (export + GUI edit), `StageInfo::V74`, `FieldMapData::V9`, synthetic tests, live S1 verification, `WAVE1-REV-053`.
2. **Wave 2 — `ItemList::V47` & `rWarpLocation` Audit + NPC/Item 3D Parity (`US2`, `T005`–`T007`)**: Read-only IDA audit (`ddon-researcher-ida`), additive `ItemList` accessors, `files.rs` split, `ddon-export/src/npc/look.rs` + GUI item/equipment wiring, `CWarpLocationS1` decision, `WAVE2-REV-053`.
3. **Wave 3 — Effects, Enemies, Areas & GUI Build Sync (`US3`, `T008`–`T010`)**: `EffectProvider::V16` (deps/inspect/3D preview), `CharParamEnemy::V3`, `AreaInfo::V2S1`, committed `sync_build_from_name` catalogue invalidation/reload, `WAVE3-REV-053`.
4. **Wave 4 — Enrichment Parity, `xtask conformance` Ergonomics & Gated Conformance (`US4`, `T011`–`T012`)**: `CPawnAIActionS1` + S1 `rTbl2` enrich audit, standalone `DDON_CLIENT_S1_DIR`/`DDON_CLIENT_02030010_DIR` runs in `xtask`, expanded `client_01010004.rs`, `WAVE4-REV-053`.
5. **Wave 5 — Docs Sync, Profiling, Full Gates & 5-Pillar Closure (`US5`, `T013`–`T015`)**: `ddon-docs-sync` + `ddon-editor`, `xtask site` + `zensical --strict --clean`, CPU (`cargo xtask profile cpu`) and heap (`cargo xtask profile heap`) profiling runs, `schemas`/`public-api`/`doc`/`check`/conformance, cleanup (including `target/profile/`), `retrospective.md` BEFORE closing `spec.md`.

## Complexity Tracking

No constitution violations; no new crates or external dependencies required.
