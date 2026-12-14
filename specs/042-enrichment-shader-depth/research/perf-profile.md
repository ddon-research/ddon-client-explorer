# Spec 042 Wave 4b Performance Profile (`B2947` & `B2948`)

Baseline profiling of inner-loop debug test/xtask performance (`B2948`) and real-client runtime code hot paths (`B2947`) against `D:\DDON_02030004\nativePC` (using `rustc 1.102.0-nightly`).

> **Measurement environment note:** Concurrent background `cargo` builds (`cargo xtask check`, `cargo test --workspace`, `ddon-s2-server`) were active during the `cargo test --no-run` and `cargo xtask conformance` invocations, inflating compile/link wall times where Cargo lock/CPU contention occurred. Warm `--format pretty -Z unstable-options --report-time` test executions and standalone `ddon-client-explorer.exe` CLI runs (`debug` and `release`) measure direct execution latency.

---

## 1. Test-Suite & `xtask` Bottlenecks (`B2948`)

### 1.1 Per-Crate Build & Test Execution Summary (Debug, `DDON_CLIENT_DIR` unset)

| Crate | `--no-run` (s) | Cold-Run (s) | Warm `--report-time` Wall (s) | Test Count | Cumulative Test CPU Sum (s) | Tests `>= 500ms` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `ddon-schema-derive` | 1.50 | 0.74 | — | — | — | 0 |
| `ddon-schema-api` | 1.06 | 0.66 | — | — | — | 0 |
| `ddon-deflate` | 0.69 | 0.69 | — | — | — | 0 |
| `ddon-client-api` | 1.56 | 0.67 | — | — | — | 0 |
| `ddon-schema` | 107.09 | 14.73 | 12.98 | 168 (+7 ign, 1 doc) | 0.27 (+1.01 doc) | 0 |
| `ddon-client` | 28.83 | 3.28 | 2.66 | 3758 (+5 ign, 1 doc) | 5.90 (+1.48 doc) | 0 |
| `ddon-client-fs` | 3.58 | 1.72 | — | 104 (+1 doc) | 0.03 (+1.25 doc) | 0 |
| `ddon-export` | 12.78 | 2.56 | 4.79 | 297 (+1 doc) | 1.44 (+1.44 doc) | 0 |
| `ddon-cli` | 196.76 | 6.45 | 7.17 | 985 (+25 ign) | 115.23 | 76 |
| `ddon-render` | 32.64 | 4.81 | 19.62 | 178 | 52.03 | 42 |
| `ddon-gui` | 171.07 | 3.43 | 4.63 | 711 (+1 ign) | 55.32 | 28 |
| `xtask` | 83.85 | 5.82 | 9.00 | 424 | 135.35 | 94 |

Key structural observations:
- **`ddon-schema` has 5 test targets instead of 4:** `crates/ddon-schema/tests/shader_source.rs` is a standalone integration binary outside `crates/ddon-schema/tests/it/main.rs` (alongside `lib`, `conformance`, `it`, and `doctests`). All 168 unit/integration tests complete in `0.02s` (`0.27s` sum across test lines), so the `12.98s` warm run is Cargo target checking + doctest compilation (`0.99s`) + multi-binary link/launch overhead.
- **`ddon-client-explorer.exe` debug binary size:** `277,465,600` bytes (`~265 MiB`; release is `165,714,432` bytes), which directly penalizes link time and `Command::new` spawn latency.

### 1.2 `crates/ddon-render/tests/*.rs`: Pure-CPU vs GPU Device Binaries

`crates/ddon-render/tests/` currently compiles **11 separate integration test binaries** (plus `lib` and `doctests` = 13 targets):

| File | Kind | Device / GPU Usage | Tests | Observed Wall / Notes |
| --- | --- | --- | ---: | --- |
| `billboard_cache.rs` | GPU | `OnceLock<Option<Renderer>>` via `Renderer::new()` | 2 | `2.281s`, `2.278s` (first-call device init) |
| `draw.rs` | GPU | `OnceLock<Result<Renderer, String>>` via `Renderer::new()` | 21 | `1.14s–1.32s` per test (shared `OnceLock` init contention) |
| `effects_draw.rs` | GPU | `OnceLock<Option<Opened>>` (`wgpu::Backends::DX12 \| VULKAN`) | 13 | `1.13s–1.29s` per test |
| `lights.rs` | GPU | `OnceLock<Result<Renderer, String>>` via `Renderer::new()` | 2 | `1.193s`, `1.178s` |
| `window_pass.rs` | GPU | `OnceLock<Option<Opened>>` (`wgpu::Backends::DX12 \| VULKAN`) | 5 | `0.931s–0.937s` per test |
| `camera.rs` | **Pure CPU** | None (`Bounds`, `Camera`, `Projection`) | 38 | `0.00s` total |
| `effects_plan.rs` | **Pure CPU** | None (`MaterialPatch`, `WireOverlay`, `Billboard`) | 14 | `0.00s` total |
| `instanced.rs` | **Pure CPU** | None (`ScenePlan`, `InstancedDrawList`, `CompressedImagePlan`) | 20 | `0.00s` total |
| `npc_pose.rs` | **Pure CPU** | None (`ScenePlan` / posed deformation) | 4 | `0.00s` total |
| `plan.rs` | **Pure CPU** | None (`View`, mipmap/surface planning) | 58 | `0.01s` total |
| `scene.rs` | **Pure CPU** | None (`Scene::read` over synthetic glTF JSON/GLB) | ~2 | `0.00s` total |

**6 of the 11 files (`camera`, `effects_plan`, `instanced`, `npc_pose`, `plan`, `scene`, ~136 tests) create zero `Renderer`/`wgpu::Device` instances** and execute in `<15ms` combined, yet pay 6 separate compile+link steps in `cargo test` and `cargo llvm-cov`. Consolidating those 6 into `crates/ddon-render/tests/it/main.rs` removes 5 binary targets while preserving one-process-per-device isolation for the 5 GPU files (`billboard_cache`, `draw`, `effects_draw`, `lights`, `window_pass`).

### 1.3 Top 15 Slowest Tests Across Unit/Integration Suites (`--format pretty -Z unstable-options --report-time`)

| Rank | Time (s) | Crate | Test |
| ---: | ---: | --- | --- |
| 1 | 3.382 | `xtask` | `architecture::a_pure_crate_touches_no_file_system_environment_process_or_network` |
| 2 | 3.333 | `xtask` | `architecture::only_ddon_client_fs_among_the_library_crates_touches_the_file_system` |
| 3 | 2.932 | `xtask` | `architecture::a_pure_crate_s_public_api_names_no_path_or_path_buf` |
| 4 | 2.281 | `ddon-render` | `billboard_texture_uploads_skip_unchanged_and_refresh_on_new_generation` |
| 5 | 2.278 | `ddon-render` | `persistent_billboard_basis_tracks_camera_moves_and_resort_predicate` |
| 6 | 2.224 | `xtask` | `tbl2::tests::a_load_core_override_gives_its_head::case_1_a_head_then_the_default` |
| 7 | 2.213 | `xtask` | `tbl2::tests::a_body_the_generator_cannot_read_is_refused_with_its_statement::case_02_nothing_read` |
| 8 | 2.209 | `xtask` | `tbl2::tests::a_body_the_generator_cannot_read_is_refused_with_its_statement::case_03_an_unknown_read` |
| 9 | 2.203 | `xtask` | `tbl2::tests::a_load_core_override_gives_its_head::case_2_a_magic_word` |
| 10 | 2.071 | `xtask` | `tbl2::tests::a_body_the_generator_cannot_read_is_refused_with_its_statement::case_04_branches_that_read_differently` |
| 11 | 2.016 | `xtask` | `tbl2::tests::a_load_core_override_gives_its_head::case_3_the_default_inlined` |
| 12 | 2.012 | `ddon-cli` | `run::fields_edits_prints_each_byte_field_and_the_count::case_12_by_files` |
| 13 | 2.004 | `xtask` | `tbl2::tests::a_body_the_generator_cannot_read_is_refused_with_its_statement::case_05_a_seek_no_load_explains` |
| 14 | 1.944 | `ddon-cli` | `run::fields_edits_prints_each_byte_field_and_the_count::case_13_by_files_counts` |
| 15 | 1.935 | `ddon-cli` | `run::verify_reports_each_class::case_7_the_classes_with_files_editable_by_field` |

Root causes of `>500ms` tests per crate:
- **`ddon-cli` (`76` tests `>= 500ms`, `115.23s` CPU sum):**
  - `run::fields_edits_prints_each_byte_field_and_the_count::*` (17 cases, `1.45s–2.01s` each) and `run::verify_*` (`1.33s–1.94s` each) call `crates/ddon-cli/src/fields.rs:212` / `fields.rs:187`, which calls `ddon_export::document::json_schemas()` (`crates/ddon-schema/src/document/schema.rs:15-60`). Every single call regenerates JSON Schemas from scratch for **every `ResourceId::ALL` class** (a fresh `SchemaGenerator` per class, uncached) even when `fields --edits rAchievement` only inspects one class!
  - `binary::*` (`crates/ddon-cli/tests/it/binary.rs:19,39`) spawns the 265 MiB `ddon-client-explorer.exe` 7 times via `Command::new`: the 5 light CLI tests (`layouts`, `client_unset`, `no_command`, `verify_of_no_folder`, `help`) take `0.017s–0.028s`, while the 2 `verify` cases take `0.571s` and `0.574s` (hitting the same `json_schemas()` bottleneck).
  - `render::a_gltf_document_is_drawn::case_1_a_size` (`1.449s`) and `render::a_model_file_is_exported_in_memory_and_drawn` (`1.445s`) block on `OnceLock<Result<Renderer, String>>` (`crates/ddon-cli/tests/it/render.rs:26-32`).
  - `browser_fonts::the_commands_write_both_files_through_one_bmfont_and_back` (`1.406s`): PNG/texture encoding in debug.
- **`xtask` (`94` tests `>= 500ms`, `135.35s` CPU sum):**
  - `architecture::*` (`crates/xtask/tests/it/architecture.rs:33,51,56,61,70,369,392`): `workspace()` spawns `cargo metadata --format-version 1 --no-deps --locked` **7 separate times** (~3s each), and the source-scanning tests re-walk and re-parse `crates/*/src/*.rs` with `syn` per test instead of sharing `OnceLock` fixtures.
  - `tbl2::tests::*` (`xtask/src/tbl2/tests.rs:119`): every `rstest` case calls `Source::new()` + `rows(&source)` -> `Shapes::new()`, recompiling all `regex::Regex` tables from scratch (~1.7s–2.2s per case across ~90 cases).
- **`ddon-gui` (`28` tests `>= 500ms`, `55.32s` CPU sum):** top 10 (`0.93s–1.58s`) are headless egui multi-panel / palette dispatch / texture rendering suites (`handlers::browser_font_and_gui_2d_handlers_render_headlessly` `1.583s`, `gui_parity_io_2::dispatch::*` `1.04s–1.47s`, `effects_perf::*` `1.296s`).
- **`ddon-client` (`0` tests `>= 500ms`, `5.90s` CPU sum across 3,758 tests):** slowest are `shader_enum::playout_bloom_*` (`0.482s`, `0.471s`) and `archive_index::a_large_archive_*` (`0.354s`, `0.322s`).
- **`ddon-export` (`0` tests `>= 500ms`, `1.44s` CPU sum across 297 tests):** slowest is `model_import::an_import_the_sidecar_cannot_follow_is_refused_by_name::case_1_past_65535_vertices` (`0.119s`).

### 1.4 Conformance Suites (`DDON_CLIENT_DIR=D:\DDON_02030004\nativePC`)

Measured both via `cargo xtask conformance <filter>` and directly with `--format pretty -Z unstable-options --report-time`:

- `cargo xtask conformance enrich`: `73.22s` (contended build/fingerprint); warm binary `enrich::`: **`7.54s` wall (`60.42s` cumulative CPU across 85 tests)**.
- `cargo xtask conformance shader`: `31.06s`; warm binary `shader::`: **`27.15s` wall (`33.47s` cumulative CPU across 16 tests)**; `shader_pick::`: **`0.99s` wall (`3.66s` cumulative CPU across 11 tests)**.

Top slowest conformance tests:

| Time (s) | Suite / Test | Redundant Work Identified |
| ---: | --- | --- |
| 26.494 | `shader::shader_reach_and_extract_resolve_a_client_archive_sample` | `crates/ddon-cli/tests/conformance/shader.rs:572-639` copies `DDOShaderPackage.mfx` (1.3 MB), `root.arc` (1.87 MB), and `effect_common.arc` (8.33 MB) to a `TempDir`; builds `ArchiveIndex`; reads `.mfx` + `root.spkg`; runs `reach_package`; then calls `packages(&sa.join("root.arc"), Layout::Pc)` **again** (round-tripping all packages in `root.arc`); writes `root.spkg`; then spawns `run_cli(&["shader", "extract", ...])` which re-builds `ArchiveIndex`, re-parses `.mfx`, and writes thousands of extracted `.vs`/`.ps` files to disk. |
| 6.753 | `enrich::translation_csv_enriches_real_files_inline::case_4_item_list_descriptions` | `crates/ddon-cli/tests/conformance/enrich.rs:665-710` calls `run_cli(&["export", ..., "--enrich", rom, "--translation", csv])`, re-parsing `D:\DDON_02030004\gmd.csv` (**22.2 MB**) from scratch and exporting+enriching `itemlist.ipa` (**139,395** enriched values). |
| 6.147 | `enrich::enum_and_flag_rules_enrich_real_files::case_15_item_list` | Exports & enriches `itemlist.ipa` (1.25 MB) a 2nd time via `run_cli`. |
| 5.970 | `enrich::derived_cross_table_joins_enrich_real_files::case_09_item_list_skill_learn` | Exports & enriches `itemlist.ipa` a 3rd time via `run_cli`. |
| 5.230 | `enrich::enum_and_flag_rules_enrich_real_files::case_40_om_param` | Exports & enriches `pmparam.omp` (682 KB) via `run_cli`. |
| 5.178 | `enrich::derived_cross_table_joins_enrich_real_files::case_15_om_param_unit_type` | Exports & enriches `pmparam.omp` a 2nd time via `run_cli`. |
| 4.778 | `enrich::enum_and_flag_rules_enrich_real_files::case_46_weapon_res_table` | `run_cli` loads `ArchiveIndex` for `cResPath` resource lookups. |
| 4.303 | `enrich::derived_cross_table_joins_enrich_real_files::case_19_replace_ward_gmd_list` | `run_cli` loads `ArchiveIndex` for `cResPath`. |
| 3.934 | `enrich::derived_cross_table_joins_enrich_real_files::case_05_weapon_res_table` | `run_cli` loads `ArchiveIndex` for `cResPath`. |
| 3.919 | `enrich::enum_and_flag_rules_enrich_real_files::case_27_wep_cate_res_tbl` | `run_cli` loads `ArchiveIndex` for `cResPath`. |
| 3.683 | `enrich::derived_cross_table_joins_enrich_real_files::case_06_wep_cate_res_table_paths` | `run_cli` loads `ArchiveIndex` for `cResPath`. |
| 3.513 | `enrich::derived_cross_table_joins_enrich_real_files::case_07_character_edit_model_palette` | `run_cli` loads `ArchiveIndex` for `cResPath`. |
| 1.678 | `shader::shader_enumerate_tier1_subset_matches_root_package` | `shader.rs:684-689` re-parses & round-trip writes `.mfx` and all packages in `root.arc` instead of sharing `shader_pick::INPUTS`-style `OnceLock` (`shader_pick.rs:35-61`). |
| 0.806–0.826 | `enrich::translation_csv_enriches_real_files_inline::case_1..3` | Each case re-reads & parses `gmd.csv` (22.2 MB) from scratch. |

Additionally, `xtask/src/main.rs:392-399` spawns `cargo` **three separate times** per `cargo xtask conformance <filter>` invocation (`-- --list`, `-- --list --ignored`, then the actual run).

### 1.5 `xtask check` / `coverage` Breakdown & `Plan::shown` Default-Feature `dead_code`

- **`cargo xtask check` (`xtask/src/check.rs:253-268`, `xtask/src/coverage.rs:50-77`):**
  1. `coverage` (`cargo llvm-cov --workspace --exclude xtask --doctests --locked ...`) compiles an instrumented copy of all workspace crates + every test binary + doctests into `target/llvm-cov-target` (`~269s` full cold/incremental gate includes rebuilding instrumented crates, linking `ddon-render`'s 13 test targets and `ddon-schema`'s 5 targets, and running `ddon-cli` `115s` CPU + `ddon-gui` `55s` CPU + `ddon-render` `52s` CPU instrumented).
  2. `xtask-tests` (`cargo test --locked -p xtask`) pays `135s` CPU across `architecture::*` and `tbl2::tests::*`.
  3. `lint` (`xtask/src/main.rs:635-680`) runs `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` (or `-p <crate>` under `--changed`), `ast-grep test`, `ast-grep scan`, and `sizes::check`.
- **`dead_code` on `Plan::shown` (`crates/ddon-schema/src/xfs/readable.rs:184`):**
  - Reproduced directly during `cargo test -p ddon-schema`:
    `warning: method 'shown' is never used --> crates\ddon-schema\src\xfs\readable.rs:184:19`
  - **Cause:** `crates/ddon-schema/Cargo.toml:32-35` defines `document` as an optional feature (`default` has no features). `Plan::shown` is defined unconditionally in `crates/ddon-schema/src/xfs/readable.rs:184`, while its sole caller (`crates/ddon-schema/src/document/xfs.rs:282`) is compiled only under `feature = "document"`. When `cargo clippy -p ddon-schema --all-targets --locked` (or `cargo xtask check --changed` touching only `ddon-schema`) compiles `ddon-schema` without workspace feature unification enabling `document`, `dead_code` fires and fails `-D warnings`.

---

## 2. Runtime Code Hot Paths (`B2947`)

### 2.1 Measured CLI Workflow Baselines (`D:\DDON_02030004\nativePC`)

| Workflow & Input | Debug (s) | Release (s) | Output / Scale Notes |
| --- | ---: | ---: | --- |
| `export rom/base --to json` (plain, 30 files / 2.05 MB) | 0.48 | 0.12 | 30 documents exported |
| `export rom/base --to json --enrich rom` | 3.24 | 0.94 | **6.8x–7.8x** slower than plain |
| `export rom/base --to json --enrich rom --translation gmd.csv` | 3.96 | 1.12 | +0.72s dbg / +0.18s rel for 22.2 MB CSV |
| `export rom/base/etc/itemlist.ipa --to json --enrich rom --translation gmd.csv` | 3.79 | 0.99 | **139,395** enriched values in 1 file (dominates `rom/base`) |
| `shader programs DDOShaderPackage.mfx` (no `--fxc`) | 0.59 | 0.25 | 496 pass stages, 300 programs written |
| `shader programs DDOShaderPackage.mfx --package root.spkg --fxc <fxc.exe>` | — | 1.13 | 144/300 compiled, 15 instr-identical, 131 specialized |
| `shader hlsl root.spkg` (no `--fxc`, 3,104 programs) | 1.21 | 1.17 | Decompile + 3,104 `.hlsl` + `hlsl.json` file writes |
| `model export mk120000.mod --client nativePC` | 1.98 | 0.93 | 6 resolved resources, 5 PNGs + glTF + bin + sidecar |
| `stage export 100 --client nativePC` | 90.96 | 18.92 | 47,605 resolved nodes, hundreds of models/textures + `st0100.gltf` |

### 2.2 Hot Spots & Citations

1. **`export --enrich` & `--translation` (`ddon-client/src/enrich*`, `ddon-schema/src/document*`):**
   - **Triple serialization + intermediate AST (`crates/ddon-schema/src/document.rs:522,539-542`, `crates/ddon-schema/src/document/inline.rs:143-239`):**
     1. `enricher.enrich(...)` calls `walk::walk(data, "data")` (`crates/ddon-client/src/enrich/walk.rs:43-58`), which serializes the entire Rust model through a custom `Serializer`, allocating a `Leaf { path: String, ... }` with `format!("{}.{key}", ...)` and `format!("{}[{index}]", ...)` for **every integer field** in the struct (even records/fields with zero rules).
     2. `document.rs:539` serializes `&document` to `serde_json::to_vec(&document)` AND parses those bytes back into `inline::Node` (`Vec<(String, Node)>`), then `inline::readable` / `inline::place` (`inline.rs:191-239`) allocates a `HashSet<String>` of keys and formatted path strings at **every JSON object** before serializing a third time via `serde_json::to_vec_pretty`.
   - **Per-file rule allocation & linear rule scan (`crates/ddon-client/src/enrich.rs:398,413-415`, `crates/ddon-client/src/enrich/rules.rs:160-169`):**
     - `rules_for(class)` chains `RULES`, `ENUM_RULES`, `FSM_RULES`, and `CLASS_RULES` and allocates a new `Vec<&'static Rule>` on every `enrich_file` call.
     - For every leaf in `walked.leaves` (hundreds of thousands in `itemlist.ipa`), `enrich.rs:413-415` performs a linear `rules.iter().find(|rule| (rule.record, rule.field) == (holder.record, holder.field))`.
   - **`Translation::text` per-lookup `String` allocation (`crates/ddon-client/src/enrich/translation.rs:73-75,99-101`):**
     - `Translation::text(&self, path: &str, index: u32)` calls `normal(path)` (`path.replace('\\', "/").to_ascii_lowercase()`) and allocates a new `(String, u32)` tuple on **every single `named_at` / `description_at` call** (100k+ times on `itemlist.ipa`), even when `path` is already lowercase with `/`.
     - `Translation::read` (`translation.rs:39-70`) parses all rows of `gmd.csv` (22.2 MB) sequentially into `HashMap<(String, u32), Translated>`, allocating 3 `String`s per row.

2. **`shader programs` (`ddon-schema/src/shader/source/program.rs`, `ddon-cli/src/shader/source/specialize.rs`):**
   - **Repeated full-program generation in `EffectSpecializer::variants` (`crates/ddon-cli/src/shader/source/specialize.rs:89-155`):**
     - For every unmatched / `X4579` pass stage (~131 passes), `variants` calls `writer.program_for_stage(entry, stage, states)` for up to 21 preset `DrawState`s + combined slot alt + single-slot alts (up to `MAX_VARIANTS = 24` distinct texts), hashing full multi-hundred-line `program.text` `String`s into `HashSet<String>`.
     - Inside `ProgramWriter::program_with_stage` (`crates/ddon-schema/src/shader/source/program.rs:189-276`), each call allocates fresh `BTreeSet`s, `BTreeMap`s, `SemanticPool`s, runs `O(globals)` linear `globals.contains(global)` checks (`program.rs:239`), re-renders every reachable structure closure (`program.rs:397-426`), and re-formats every callee function even when `states` only affects one slot.
   - **`build_slot_alternatives` full-table cloning (`crates/ddon-cli/src/shader/source/specialize.rs:318-379`):** clones `effect.name_of(idx)` and parameter signature `Vec`s for all 1,815 functions into `BTreeMap`s and scans `O(slots * functions)`.
   - **`compile_text` per-variant `TempDir` (`crates/ddon-cli/src/shader/disasm.rs:94-100`):** creates and drops a fresh `TempDir` + `fs::write("shader.hlsl")` for every candidate variant compiled with `fxc.exe`.

3. **`shader hlsl` (`crates/ddon-schema/src/shader_package/hlsl/schedule.rs`, `idiom.rs`, `rounding.rs`):**
   - **`O(N^2)` instruction-window liveness scans (`crates/ddon-schema/src/shader_package/hlsl/schedule.rs:176-245`, `idiom.rs:134,315,493,548`, `rounding.rs:66,138`):**
     - `temps_dead_after(instructions, start, after_idx, watched)` walks forward from `after_idx` to `instructions.len()` allocating `watched.clone()`, `Vec<BTreeSet<(Register, usize)>>`, and `dst_mask` `Vec` (`schedule.rs:265`) per instruction (`inst.params()` also allocates a `Vec<Param>` per instruction).
     - `schedule_for_def` -> `schedule_block` (`schedule.rs:90-128`) performs an `O(B^2)` backward dependency scan with `BTreeSet::is_disjoint` checks per straight-line block.
   - **I/O bound in current `root.spkg`:** decompiling all 3,104 programs + writing 3,104 `.hlsl` files + `hlsl.json` takes `1.21s` debug / `1.17s` release (~97% disk write / `TempDir`/file overhead), so algorithmic CPU cost in `hlsl` is currently ~`40ms` on `root.spkg`, though larger shaders with long straight-line blocks hit `schedule_for_def`/`temps_dead_after` quadratically.

4. **`ddon-export` & `ddon-render::scene::Scene::read` (`stage export 100`: `18.92s` rel / `90.96s` dbg; `model export`: `0.93s` rel / `1.98s` dbg):**
   - **Per-model glTF JSON round-trip in `stage export` (`crates/ddon-cli/src/stage/export.rs:267-360`, `crates/ddon-export/src/scene.rs:123-142`):** `stage export` exports each of the hundreds of stage models into serialized glTF JSON bytes (`serde_json::to_vec`), then `stage_plan::assemble` (`ddon_export::scene::assemble_in`) **re-parses every part's `.gltf` JSON into `serde_json::Value`**, shifts indices, and serializes `st0100.gltf`.
   - **No cross-model texture decode/PNG cache across a stage (`crates/ddon-export/src/model/textures.rs:28-64,141-163`):** `Images` deduplicates textures only within a single `Model` export; shared `.tex` assets referenced by dozens of stage props (`dummy_MM`, shared terrain/wood/metal maps) are decoded from BCn and PNG-encoded (`encode_png`) repeatedly per model.
   - **`Scene::read` (`crates/ddon-render/src/scene.rs:558`, `crates/ddon-render/src/scene/build.rs:38-757`):**
     - `is_helper_material` (`build.rs:467-493`) parses `material.extras()` JSON for every unique material via `gltf::json::deserialize::from_str::<Value>`.
     - `read_triangles` (`build.rs:510-550`) collects all indices into `Vec<u32>`, then for strips/fans allocates a second `Vec<u32>`.
     - `build_vertices` (`build.rs:552-649`) initializes `Vec<Vertex>` and iterates positions, normals, tangents, UVs, and colors in separate passes; when `has_skins` is true (`build.rs:215-231`), `source_vertices` clones `built.draw.vertices` for every primitive, and `apply_rest_skinning` (`build.rs:727-749`) re-deforms vertices on CPU even when rest matrices could be checked first.

---

## 3. Actionable Optimization Recommendations

### `B2948` — Tests & `xtask`

| # | Target | Optimization | Expected Savings | Safety / `AGENTS.md` Invariant |
| --- | --- | --- | --- | --- |
| 1 | `crates/ddon-cli/src/fields.rs`, `crates/ddon-export/src/document.rs`, `crates/ddon-schema/src/document/schema.rs` | Cache `json_schemas()` in a `OnceLock<BTreeMap<&'static str, Value>>` (or add `json_schema_for(class)` / filter before schema generation in `print_ledger`). | Cuts **~25 `ddon-cli` tests** (`fields_edits_*`, `verify_*`) from `1.4s–2.0s` each to `<10ms` (**~35–40s CPU** saved per debug/cov run) and `binary::verify_*` from `0.57s` to `<50ms`. | Purely memoizes deterministic schema output; preserves `json_schemas()` public API and `schemas --check`. |
| 2 | `xtask/src/tbl2/source.rs`, `xtask/src/tbl2/interpret/members.rs` | Cache compiled `Regex` patterns (`Source::new()`, `Shapes::new()`) in `static OnceLock<...>` instead of recompiling per test case. | Cuts **~90 `tbl2::tests::*` cases** from `1.7s–2.2s` each to `<10ms` (**~120s+ CPU** saved per `xtask` test run). | Patterns are static constants; identical matching semantics. |
| 3 | `xtask/tests/it/architecture.rs` | Share `workspace()` (`cargo metadata`) and parsed `crates/*/src/*.rs` ASTs across tests via `OnceLock`. | Eliminates 6 redundant `cargo metadata` subprocesses and duplicate `syn` walks (**~12–15s CPU** saved in `xtask-tests`). | Read-only workspace inspection; each test still asserts independently. |
| 4 | `crates/ddon-render/tests/` | Consolidate the **6 pure-CPU test files** (`camera`, `effects_plan`, `instanced`, `npc_pose`, `plan`, `scene`) into `crates/ddon-render/tests/it/main.rs` (keeping the 5 GPU files separate per `AGENTS.md` one-device-per-process rule). | Eliminates **5 binary compiles/links** in `cargo test` and `cargo llvm-cov` (**~5–15s** build/link savings). | Strictly follows `AGENTS.md` GPU isolation (`billboard_cache`, `draw`, `effects_draw`, `lights`, `window_pass` stay separate). |
| 5 | `crates/ddon-schema/tests/shader_source.rs` | Merge `crates/ddon-schema/tests/shader_source.rs` into `crates/ddon-schema/tests/it/` (or check overlap with `tests/it/shader_source.rs`). | Removes 1 redundant integration binary link in `ddon-schema`. | Matches `AGENTS.md` "One test binary per crate" (`tests/it/main.rs`). |
| 6 | `crates/ddon-cli/tests/conformance/shader.rs` | Share `OnceLock<Option<Inputs>>` (like `shader_pick.rs:35`) for `DDOShaderPackage.mfx` + `root.spkg` across `shader.rs` and `shader_pick.rs` (via `support.rs`); in `shader_reach_and_extract_resolve_a_client_archive_sample`, extract `root.spkg` once instead of re-round-tripping all packages in `root.arc`, and avoid writing thousands of temp `.vs`/`.ps` files if `--out` check can target a subset or shared fixture. | Cuts `conformance shader` from **27.15s** to **~3–5s** (~22s saved). | Preserves exact assertions (`reach_package`, `extract`, `shader_enum`, round-trip); no `walked()` added. |
| 7 | `crates/ddon-cli/tests/conformance/enrich.rs` | Combine multiple field assertions per file (e.g. `itemlist.ipa` is currently exported & enriched **3 times**, `pmparam.omp` **2 times**) or cache `Translation` / `ArchiveIndex` in `conformance/support.rs` via `OnceLock` and drive `Enricher` / `document::export_viewed` for repeated checks while keeping 1–2 end-to-end `run_cli` cases. | Cuts `enrich::` CPU from **60.4s** to **~10–15s** (wall `7.5s` -> `~2s`). | Keeps CLI coverage while eliminating 3x `itemlist.ipa` + 4x 22.2 MB `gmd.csv` re-parses. |
| 8 | `xtask/src/main.rs:392-399` | Combine `--list` / `--list --ignored` or pass filters directly when listing, avoiding 3 sequential `cargo test` invocations per `cargo xtask conformance <filter>`. | Saves ~1–2s cargo startup/fingerprint overhead per filtered conformance run. | Keeps exact `Selection::of` validation & error messages. |
| 9 | `crates/ddon-schema/src/xfs/readable.rs:184` | Gate `Plan::shown` with `#[cfg(feature = "document")]` (matching its sole caller in `document/xfs.rs:282`). | Eliminates `dead_code` warning/clippy failure under default features (`cargo xtask check --changed` on `ddon-schema`). | Zero behavior change with `document` on or off. |

### `B2947` — Runtime Code Hot Paths

| # | Target | Optimization | Expected Savings | Safety / `AGENTS.md` Invariant |
| --- | --- | --- | --- | --- |
| 1 | `crates/ddon-client/src/enrich.rs:398,413`, `enrich/rules.rs:167` | Replace per-file `rules_for(class) -> Vec` + linear scan per leaf with a precomputed `OnceLock<HashMap<&'static str, ClassRuleIndex>>` (keyed by `class`, then `(record, field)` lookup). Also skip `walk::walk` when `rules`, `has_cross`, `has_derived`, and `rGUIMessage` are all empty (already checked after `walk`? Move before `walk` — currently `enrich.rs:407` checks before `walk`, good, so optimization targets classes *with* rules like `rItemList`). | Eliminates **139k+** linear rule scans per `itemlist.ipa` export and per-file `Vec` allocations. | Pure read-only lookup index; deterministic order preserved via `BTreeMap` output. |
| 2 | `crates/ddon-client/src/enrich/translation.rs:73-75,99` | Avoid allocating `normal(path)` `String` in `Translation::text` on the fast path (when `path` already has no `\\` and no ASCII uppercase, or use a thread-local / stack buffer or `Cow<'_, str>` + `HashMap` lookup via borrowed key / pre-normalized `gmd` constants). | Eliminates **200k+ `String` allocations** during `itemlist.ipa --translation`. | Exact same case-insensitive `/` lookup semantics. |
| 3 | `crates/ddon-schema/src/document.rs:539`, `document/inline.rs:143-239`, `enrich/walk.rs:43` | Streamline `Placement::Inline`: either write enriched fields directly during a single `Serializer` pass over `&document` (eliminating the intermediate `serde_json::to_vec` -> `inline::Node` parse -> second `to_vec_pretty` round-trip) or skip allocating `Leaf::path` strings for fields without matching `(record, field)` rules in `walk::walk`. | **2x–3x speedup** on `export --enrich` (`3.79s -> ~1.2s` debug, `0.99s -> ~0.35s` release on `itemlist.ipa`). | Byte-identical JSON/YAML output; `Inline` collision & unplaced checks preserved. |
| 4 | `crates/ddon-cli/src/stage/export.rs:267-360`, `crates/ddon-export/src/model/textures.rs:28-64` | (a) Share a thread-safe decoded/PNG texture cache across `stage export`'s parallel model exports so shared `.tex` files aren't decoded and PNG-encoded per model; (b) assemble `st<NNNN>.gltf` directly from `gltf::json::Root` structs (instead of serializing each model to JSON bytes and re-parsing into `serde_json::Value` in `ddon_export::scene::assemble_in`). | **30–50% faster `stage export`** (`18.9s -> ~10–12s` release, `91s -> ~45s` debug on stage 100). | Identical `.gltf`, `.bin`, `.png`, and `.ddon.json` outputs; preserves determinism. |
| 5 | `crates/ddon-cli/src/shader/source/specialize.rs`, `crates/ddon-schema/src/shader/source/program.rs:239`, `disasm.rs:94` | Cache unchanged callee function sources across `EffectSpecializer::variants` (or check which slots in `functions` are actually reachable before running 21 presets); replace linear `globals.contains` with `HashSet`/`BTreeSet`; reuse one `TempDir` per worker in `compile_text`. | Cuts `ProgramWriter` CPU during `shader programs --package --fxc` specialization passes. | Deterministic HLSL output order preserved (`Vec` order + set membership). |
| 6 | `crates/ddon-schema/src/shader_package/hlsl/schedule.rs:176-287` | Reuse scratch `BTreeSet`/bitmask buffers (or fixed `[u8; N]` register liveness bitsets for `r0..r31`) in `temps_dead_after` and `BlockItem::from_instructions`, and avoid allocating `dst_mask: Vec<usize>` / `inst.params(): Vec<Param>` on every instruction step. | Eliminates `O(N^2)` heap allocations in `temps_dead_after` and `schedule_for_def` for large SM3 shaders. | Exact bit-for-bit HLSL decompilation output. |
| 7 | `crates/ddon-render/src/scene/build.rs:215-231,467-550` | Pre-size vertex/index buffers, convert strip/fan indices directly from `ReadIndices` without a double `Vec<u32>`, and check `extras` presence before JSON-parsing material extras; in `ddon-render` before Waves 5–7, avoid cloning `draw.vertices` into `source_vertices` when no skin deforms or when rigid node transform is identity. | Reduces peak memory and CPU in `Scene::read` for large multi-primitive/stage scenes. | Preserves `Scene` outputs and `apply_rest_skinning` invariants. |

---

## Post-Optimization Results (Measured)

Measured after Wave 4b (`B2947`, `B2948`, task `T021`) on the same `D:\DDON_02030004\nativePC` dataset (`rustc 1.102.0-nightly`):

### `B2948` — Test Suites & Targets (Debug, Warm `--report-time`)

| Suite / Metric | Before | After | Delta |
| --- | ---: | ---: | --- |
| `xtask-tests` (`cargo test -p xtask`) wall | `9.00s` | `3.42s` (`0.31s` lib + `3.11s` it) | **2.63x faster** |
| `xtask-tests` cumulative CPU sum / tests `>= 500ms` | `135.35s` / `94` | `20.35s` / `4` | **6.65x less CPU** (`-90` slow tests) |
| `ddon-cli --test it` wall | `7.17s` | `2.05s` | **3.50x faster** |
| `ddon-cli --test it` cumulative CPU sum / tests `>= 500ms` | `115.23s` / `76` | `58.05s` / `24` | **1.98x less CPU** (`-52` slow tests) |
| `conformance enrich::` wall (`DDON_CLIENT_DIR` set) | `7.54s` | `4.22s`–`6.15s` (86 tests) | Shared `ArchiveIndex` + `Translation` + per-key `OnceLock` |
| `conformance shader::` + `shader_pick::` wall | `27.15s` + `0.99s` | `23.44s` combined (16 tests) | Shared `OnceLock` `.mfx`/`root.spkg`; 15/16 tests `<1.80s` |
| `ddon-render` integration test binaries | `11` (`6` CPU + `5` GPU) | `6` (`it` consolidated + `5` GPU) | **-5 binary targets** (GPU process isolation preserved) |
| `ddon-schema` integration test binaries | `2` (`it` + `shader_source`) | `1` (`it`) | **-1 binary target** |
| `ddon-schema` default-feature `clippy --all-targets` | Failed (`Plan::shown` `dead_code`) | `0` warnings/errors | `#[cfg(feature = "document")]` gated |

### `B2947` — Runtime Code Hot Paths (`D:\DDON_02030004\nativePC`)

| Workflow | Debug Before -> After | Release Before -> After | Notes |
| --- | ---: | ---: | --- |
| `export rom/base --to json` | `0.48s` -> `0.49s` | `0.12s` -> `0.06s` | Plain baseline |
| `export rom/base --to json --enrich rom` | `3.24s` -> `2.40s` | `0.94s` -> `0.80s` | **26% faster dbg / 15% rel** (`ClassRules` index, `walk` buffer, `NodeSerializer`, `inline` buffer) |
| `export rom/base --to json --enrich rom --translation gmd.csv` | `3.96s` -> `3.09s` | `1.12s` -> `0.85s` | **22% faster dbg / 24% rel** (grouped `Translation` + zero-alloc fast path) |
| `export itemlist.ipa --to json --enrich rom --translation gmd.csv` | `3.79s` -> `3.39s` | `0.99s` -> `1.02s` | Dominated by 139k-row `serde_json::to_vec_pretty` + `22.2 MB` CSV parse |
| `stage export 100 --client nativePC` | `90.96s` -> `83.26s` | `18.92s` -> `17.82s` | **100% byte-identical** across all `5,332` files (`TextureCache` shared across models) |

Other implemented runtime optimizations:
- `ddon-schema/src/shader/source/program.rs`: replaced `O(G^2)` `globals.contains` with `BTreeSet` deduplication.
- `ddon-schema/src/shader_package/hlsl/schedule.rs`: replaced per-instruction `BTreeSet` clones and `Vec<usize>` component-mask allocations in `temps_dead_after` and `BlockItem::from_instructions` with `u128`/`u8` bitmasks.
- `ddon-cli/src/shader/disasm.rs`, `specialize.rs`, `shader.rs`: reused one `TempDir` per pass in `specialize_program`, eliminated double `TempDir` in `compile_text`, and created `args.out` once in `shader extract`.
- `ddon-render/src/scene/build.rs`: added fast substring pre-check in `is_helper_material` before JSON parsing and single-pass `strip_triangles`/`fan_triangles` in `read_triangles`.
