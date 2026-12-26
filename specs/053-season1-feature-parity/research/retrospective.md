# Spec 053 Retrospective: Season 1 Feature Parity (Stage 3D, Equipment/NPC, Effects, Map/GUI & xtask)

**Status**: Closed  
**Branch**: `main`  
**Commits**: Wave 1 `10ad364a`, Wave 2 `2cea72e6`, Wave 3 `1ea7876e`, Wave 4 `90c93f9a`, Wave 5 closure (this commit)

## Summary

Spec `053` brought Season 1 (`01010004`–`01020003`) to feature parity with Season 2 across stage 3D export/editing, stage events/deps/map overlays, `ItemList::V47` equipment/model fields, `CWarpLocationS1` (`warp_location` now exports cleanly: **40 of 43** Season 1 tables), `EffectProvider::V16`, `CharParamEnemy::V3`, `AreaInfo::V2S1`, `EventParam::V9`, GUI committed build-name catalogue reload, season-agnostic enrichment rule inheritance, table-driven `xtask conformance` environment routing, and Season 3 architectural extensibility (`FR-013`).

Wave 5 synced documentation (polished via `ddon-editor`), switched `[profile.profiling]` to `debug = "line-tables-only"` (PDB `1,510.4 MB → 511.5 MB`, `-66.1%`), ran `samply` CPU and `dhat-heap` profiling (`FR-014`), executed a targeted memory-reduction pass cutting peak live heap by **27.4%–47.4%** across all 3 profiled workloads, refreshed strictly additive `0.2.0` public API snapshots, and passed all unfiltered workspace gates and conformance suites.

## Waves Executed

1. **Setup + Wave 1 (`10ad364a`) — Stage 3D Export/Edit & Map Overlays (`T001`–`T004`, `B3023`–`B3025`)**
   - Canonical projections (`OmParamTable::to_table`, `StageLayout::to_records`, `StageInfo::to_info`, `FieldMapData::to_points`) wired across `ddon-client`, `ddon-export`, `ddon-cli`, and `ddon-gui` (`stage_scene/edit.rs` preserves version 82 in place).
   - Live Season 1 `stage deps 202`, `stage export 202`, and `map export field000_m00 --markers` verified; reviewed by `WAVE1-REV-053`.
2. **Wave 2 (`2cea72e6`) — `ItemList::V47`, `CWarpLocationS1`, & `files.rs` Split (`T005`–`T007`, `B3026`–`B3028`)**
   - Read-only IDA audit (`s1-item-warp-audit.md`) verified `ItemParamV47` (`0x11c`) equipment/model/color fields and proved `rWarpLocation` v304 `+0x04 = mId`, `+0x08 = mSpotId`.
   - Added `ItemParamV47::{equip_category, is_weapon_element, is_protector_element, equipment, to_v58}`, `ItemsV47::to_v58`, `ItemList::{to_items, to_item}`; unlocked `warp_location` (**40 of 43** Season 1 tables); split `ddon-gui/src/objects/files.rs` (`797 → 533` lines) into `files/quests.rs` and `files/enemies.rs`.
   - Live Season 1 `catalog export` (`40/43`) and `npc export 5 --look 0` (`132 resolved, 6 missing (6 run-time only), 9 not applied`) verified; reviewed by `WAVE2-REV-053`.
3. **Wave 3 (`1ea7876e`) — Effects, Enemies, Areas, Events & GUI Build Sync (`T008`–`T010`, `B3029`–`B3031`)**
   - Added `EffectProvider::to_info` (`InfoV16::to_v20`, `EffectIndexV16::to_v20`, `EffectElementV16::to_v20`), `CharParamEnemy::V3`, `AreaInfo::V2S1`, `EventParam::V9`, and `State::commit_build_catalogue()` on `lost_focus()`.
   - Reviewed by `WAVE3-REV-053`.
4. **Wave 4 (`90c93f9a`) — Enrichment Inheritance, `SUPPORTED_BUILDS` & `xtask` Env Table (`T011`–`T012`, `B3032`–`B3033`)**
   - Added season-agnostic `strip_season_suffix` fallback in `ddon-client/src/enrich/class_rules.rs` (`*S1` and future `*S3`).
   - Added `server_catalog::SUPPORTED_BUILDS: &[BuildRange] = &[SEASON1_BUILDS, BUILDS]`.
   - Added table-driven `CLIENT_ENV_ROUTES`, `required_client_env_var`, and `conformance_step_for` in `xtask/src/check.rs`; expanded `client_01010004.rs` to 8 fast named rows (zero `walked()`).
   - Reviewed by `WAVE4-REV-053`.
5. **Wave 5 (this commit) — Docs Sync, Profiling, Memory Reductions, Gates & Closure (`T013`–`T015`, `B3034`–`B3037`)**
   - Updated and `ddon-editor`-polished `docs/developers/how-to/server-catalogue.md`, `docs/developers/architecture/runtime-catalogue.md`, `docs/developers/how-to/build-and-test.md`, and `docs/manual/reference/window.md`.
   - Switched `[profile.profiling]` in `Cargo.toml` to `debug = "line-tables-only"` (PDB `1,510.4 MB → 511.5 MB`, full clean build + 3 DHAT runs completed in 15m 11s vs 54m+ before).
   - Implemented targeted memory reductions:
     - `crates/ddon-client/src/server_catalog.rs`: zero-alloc `dti::class_of` lookup in `read_from` (removing millions of `extension_of` `String` allocs) and move-based `keyed` (eliminating per-record `Value::clone`).
     - `crates/ddon-cli/src/catalog.rs`: `drop(index)` before serialization, move-based `--check`, and streaming `BufWriter` + `serde_json::to_writer_pretty` (dropping each table immediately after writing).
     - `crates/ddon-export/src/model*.rs` & `crates/ddon-cli/src/{model.rs,model/client.rs,stage/export.rs}`: additive `TextureCache::with_max_bytes` (64 MiB cap for stage export), `SharedExported` + `export_cached_shared` + `write_shared_files` (zero-copy `Bytes` PNG writes and zero-clone `sidecar.dependencies` handoff); routed `edit` through `export_shared` and removed dead `client::export`.

## Post-Spec CPU (`samply`) & Heap (`dhat-heap`) Profiling (`FR-014`, `SC-005`)

### CPU Hotspots (`samply`, 16 threads, cold `--no-cache` for catalog)

| Workload | Total Samples | Dominant Self Frames |
| --- | ---: | --- |
| `s2-catalog` (`43 of 43` tables) | 134,376 | `ntdll.dll!NtOpenFile` `44.4%`, `NtClose` `7.5%`, `NtReadFile` `6.2%`, `NtCreateFile` `6.1%`, `ZwWaitForAlertByThreadId` `4.9%`, `NtQueryDirectoryFileEx` `1.8%` |
| `s1-catalog` (`40 of 43` tables, `11.8 s`) | 23,542 | `ntdll.dll!NtCreateFile` `59.1%`, `NtReadFile` `14.8%`, `NtOpenFile` `4.0%`, `NtWaitForSingleObject` `3.3%`, `RtlpLowFragHeapAllocFromContext` `1.5%`, `RtlFreeHeap` `1.3%` |
| `s1-stage202` (`958 resolved, 0 missing`, `12.6 s`) | 30,265 | `ntdll.dll!ZwWaitForAlertByThreadId` `55.7%`, `NtCreateFile` `16.7%`, `vcruntime140.dll!memcpy_avx512_ermsb_amd()` `3.4%`, top user fns `~6.4%` |

- `s2-catalog` and `s1-catalog` are overwhelmingly OS cold-file I/O bound during the uncached archive scan.

### DHAT Heap Before vs. After Wave 5 Memory Reductions

| Workload | Before Peak (`t-gmax`) | After Peak (`t-gmax`) | Peak Δ | Before Blocks | After Blocks | Blocks Δ | Before Churn | After Churn | Churn Δ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `s2-catalog` | `278.23 MB` | **`155.47 MB`** | **`-44.1%` (`-122.76 MB`)** | `22,215,321` | **`6,729,287`** | **`-69.7%` (`-15.49M`)** | `2,369.41 MB` | **`2,060.07 MB`** | `-13.1%` |
| `s1-catalog` | `139.05 MB` | **`73.18 MB`** | **`-47.4%` (`-65.87 MB`)** | `8,475,874` | **`1,126,639`** | **`-86.7%` (`-7.35M`)** | `973.06 MB` | **`813.56 MB`** | `-16.4%` |
| `s1-stage202` | `308.59 MB` | **`223.94 MB`** | **`-27.4%` (`-84.65 MB`)** | `5,096,407` | `5,096,356` | `~0.0%` | `4,522.03 MB` | `4,608.52 MB` | `+1.9%` |

- **Comparison to Spec `048` baselines (`D:\DDON_02030004\nativePC`):** Spec `048` recorded `catalog export` after optimization at `2.359 s` release wall, `4.422 s` CPU, `312.3 MB` Peak WS / `320.1 MB` Peak Paged (uninstrumented `--release`), and `stage export 100` at `604.0 MB` `dhat-heap` peak live heap. In Spec `053`, `s2-catalog` `dhat-heap` peak live heap dropped from `278.23 MB` down to **`155.47 MB`** (well below Spec `048`'s Peak WS/Paged envelope), and `s1-stage202` profiled wall time fell from **`24.7 s → 14.4 s` (`-41.7%`)** with identical output completeness (`958 resolved, 0 missing, 48 not applied`).
- **Remaining top peak sites after Wave 5:**
  - `s2-catalog` (`155.47 MB`): `index::storage::compact` (`30.68 MB`), `serde_json::value::Value` tree for `item_list` (`~35 MB` across fields). Eliminating the intermediate `serde_json::Value` DOM via streaming `serde` would shrink it further.
  - `s1-catalog` (`73.18 MB`): `index::storage::compact` (`14.76 MB`), `item_list::season1` `Value` fields (`~14.7 MB`).
  - `s1-stage202` (`223.94 MB`): `png::encoder::Writer::encode_header` (`164.30 MB` across 135 concurrent/retained PNG encoder buffers), `index::storage::compact` (`14.76 MB`), `ddon_schema::model` read (`5.39 MB`). Note `bytes::bytes::shared_to_vec_impl` (`85.66 MB` before) vanished completely.

## Adversarial Review Catches (`Waves 1–4`)

- **`WAVE1-REV-053`**: route notes captured (`Unknown -> None` polish applied in Wave 3).
- **`WAVE2-REV-053`** (2 blocking fixes): `vs_enemy` `kind_type` off-by-one (`index -> index + 1` for `mVsEm00..mVsEm0e`); packed 4 `FLAG_TYPE` bits from `field_18/19/34/5e` into `flag`.
- **`WAVE3-REV-053`** (1 blocking fix): handled `EventParam::V9` in `ddon-gui/src/objects.rs` Objects catalogue builder, switched `deps/effect.rs` to exhaustive match, and cleared `catalogue_build: Option<ClientBuild>` on `open()`/`cancel_jobs()`.
- **`WAVE4-REV-053`** (1 blocking fix): `Unavailable::NotNamed` in `conformance_step_for` formatted `{env_var} is not set` instead of hardcoding `DDON_CLIENT_DIR`.

## Requirements & Success Criteria Verification

| ID | Status | Evidence |
| --- | --- | --- |
| `FR-001`–`FR-003`, `SC-001` | Pass | `OmParamTable::V54`, `StageLayout::V82`, `StageInfo::V74`, `FieldMapData::V9` canonical projections; live S1 `stage export 202` (`958 resolved, 0 missing`) & `map export` |
| `FR-004`–`FR-005`, `SC-002` | Pass | `s1-item-warp-audit.md` citing `PC_01010004` disassembly; `ItemList::V47` accessors + `CWarpLocationS1` (`40/43` S1 tables) |
| `FR-006`–`FR-008` | Pass | `EffectProvider::V16`, `CharParamEnemy::V3`, `AreaInfo::V2S1`, `EventParam::V9`, and `State::commit_build_catalogue()` on `lost_focus()` |
| `FR-009`–`FR-011`, `SC-003` | Pass | `strip_season_suffix` inheritance, `CLIENT_ENV_ROUTES` standalone S1 (`10/10` passed with `DDON_CLIENT_DIR` unset) |
| `FR-012` | Pass | Strictly additive `0.2.0` `xtask/public-api/` (`+7` lines in `ddon-export.txt` in Wave 5, `0` removals across all snapshots) |
| `FR-013` | Pass | Season 3 extensibility via canonical projections (`to_table`, `to_records`, `to_info`, `to_points`, `to_items`, `to_item`), `*S<N>` enrichment rule fallback, `SUPPORTED_BUILDS`, and `CLIENT_ENV_ROUTES` |
| `FR-014`, `SC-005` | Pass | `samply` CPU + before/after `dhat-heap` runs recorded above; `target/profile/` & `target/profiling/` deleted |
| `SC-004` | Pass | All files `<= 800` lines; `check`, `doc`, `public-api --check`, `schemas --check`, `site`, `zensical --strict --clean` exit `0` |

## Final Wave 5 Gate & Coverage Results

- `cargo xtask site --data-docs D:\ddon-data-s2\docs`: **PASS** (131 hover forms / 34 terms, 12 draw.io diagrams fresh/paired, 0 internals findings, 148 data links verified)
- `uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml`: **PASS** (54/54 pages in `2.28 s`, 0 issues)
- `cargo xtask public-api` & `--check`: **PASS** (`xtask/public-api/ddon-export.txt`: `+7` additive lines, `0` removals)
- `cargo xtask schemas --check`: **PASS** (`304 files, crates/ddon-cli/schemas current`)
- `cargo xtask doc *> target\doc.log`: **PASS**
- Full unfiltered `cargo xtask check` (16 cores, `RUST_TEST_THREADS` unset): **PASS** (`lint` `114.5 s`, `coverage` `397.1 s`, all `ddon-render` GPU tests green)
  - `workspace`: **84.8%** (`126,527 / 149,210` lines)
  - `ddon-cli`: 80.6% (`9,209 / 11,428`)
  - `ddon-client`: 86.2% (`13,426 / 15,576`)
  - `ddon-client-api`: 98.3% (`113 / 115`)
  - `ddon-client-fs`: 88.1% (`1,371 / 1,556`)
  - `ddon-client-test`: 88.7% (`3,312 / 3,733`)
  - `ddon-deflate`: 90.4% (`660 / 730`)
  - `ddon-export`: 83.1% (`24,491 / 29,474`)
  - `ddon-gui`: 82.4% (`31,613 / 38,361`)
  - `ddon-render`: 85.8% (`8,014 / 9,338`)
  - `ddon-render-api`: 94.8% (`201 / 212`)
  - `ddon-schema`: 88.2% (`32,437 / 36,795`)
  - `ddon-schema-api`: 91.1% (`1,181 / 1,296`)
  - `ddon-schema-derive`: 83.7% (`499 / 596`)
- Standalone Season 1 conformance (`DDON_CLIENT_DIR` unset, `DDON_CLIENT_S1_DIR=D:\DDON_01010004\nativePC`): **PASS** (`10/10`: 8 `client_01010004` + 2 `season1`, `83.6 s`)
- Season 2 regression conformance (`server_catalog stage item_list effect_provider`): **PASS** (`15/15` `ddon-client::stage`, `2/2` `ddon-export::stage`, `3/3` `ddon-cli::enrich` `item_list`; 3 `client_01010004` rows reported `unavailable (DDON_CLIENT_S1_DIR is not set)`)

## 5-Pillar Revalidation

1. **Docs**: 4 docs updated and polished by `ddon-editor` (which caught 2 precision nuances in `build-and-test.md` and `window.md` that were immediately corrected to match code); `xtask site`, `zensical build --strict --clean`, `cargo xtask doc`, and `public-api --check` all exit `0`.
2. **Tests**: Full workspace coverage stands at **84.8%** (`126,527 / 149,210` lines), every crate above the 80% floor, zero silent passes; standalone S1 conformance (`10/10`) and S2 regression conformance pass cleanly.
3. **Performance**: `samply` CPU confirmed catalog exports are OS cold-I/O bound; Wave 5 `dhat-heap` reductions cut peak live heap by **`-44.1%`** on `s2-catalog` (`278.23 → 155.47 MB`, blocks `-69.7%`), **`-47.4%`** on `s1-catalog` (`139.05 → 73.18 MB`, blocks `-86.7%`), and **`-27.4%`** on `s1-stage202` (`308.59 → 223.94 MB`, run time `-41.7%`).
4. **Tools (`xtask`)**: Table-driven `CLIENT_ENV_ROUTES` unlocked standalone `DDON_CLIENT_S1_DIR` / `DDON_CLIENT_02030010_DIR` conformance runs; `debug = "line-tables-only"` in `[profile.profiling]` made `cargo xtask profile` 3× smaller on disk and markedly faster/lighter in RAM.
5. **Harness & hooks (`.agents/`)**: Sequential adversarial review caught 4 blocking defects before landing (`WAVE2`–`WAVE4`); `ddon-editor` flagged 2 subtle doc-vs-code mismatches; pre-tool hooks cleanly prevented unbounded searches.
   - **800-line file watchlist:** `crates/ddon-client/src/enrich/rules.rs` (`800/800`), `crates/ddon-gui/src/state.rs` (`789/800`), `crates/ddon-gui/src/state/game.rs` (`788/800`), `crates/ddon-gui/src/objects.rs` (`774/800`), `crates/ddon-gui/src/objects/files.rs` (`533/800` after Wave 2 split).

## Tracked Follow-Ups

1. **Streaming `server_catalog` & `png::encoder` buffering**: replace the intermediate `serde_json::Value` DOM for `item_list` during `catalog export` (`~35 MB` on S2) and investigate bounding concurrent/buffered `png::encoder::Writer` state in `stage export` (`164.30 MB` of `223.94 MB` on `s1-stage202`).
2. **Non-blocking Wave 1–4 route notes**: `ddon-client/src/names.rs` omits `Column::Category` for `ItemList::V47`; `ddon-gui/src/state/game.rs` shares `self.generation` for `Message::Catalogue` instead of a dedicated `catalogue_gen`; `ddon-gui/src/objects/files.rs` passes `Layout::Pc` instead of `ReadContext::new(records.build())`; `strip_season_suffix` in `ddon-client/src/enrich/class_rules.rs` should guard non-season names like `*PS3`/`*S8` if matching base classes are ever added.
3. **`crates/ddon-client/src/enrich/rules.rs` (800/800)**: split by concept before any future edit.
4. **`target/ida/s1_deep/`**: 3 locked IDA MCP worker files (`DDO_v1.1.0_unpacked.exe.{id0,id1,nam}`, ~365 MB total) remain locked by an idle worker process; retry deletion after the IDA MCP worker exits.
