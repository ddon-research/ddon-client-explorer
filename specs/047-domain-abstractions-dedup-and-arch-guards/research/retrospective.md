# Spec 047 Retrospective: Domain Abstractions, Deduplication & Architectural Guards

**Spec**: `047-domain-abstractions-dedup-and-arch-guards`  
**Status**: Closed (2026-12-19)  
**Commits on `main`**: `b1b6b184` (Wave 1), `253ef090` (Wave 2), `fb6fc0cf` (Wave 3), `ef8ed394` (Wave 4), and the Wave 5 closure commit.

## 1. Outcomes by Wave

| Wave | Commit | Scope | Key Outcomes |
| --- | --- | --- | --- |
| **1 (`T001`–`T002`)** | `b1b6b184` | 6 principled architectural guard rules | Added `ZERO_DEPS`, `NO_STRING_ERROR_API`, `GUI_UI_FREE_MODULES` (with path-existence checks), `PROCESS_ADAPTER_ONLY`, auto-`PATHLESS` for `Layer::Pure`, and `.ast-grep/rules/no-raw-format-magic-in-apps.yml` (16/16 ast-grep suites, 119/119 architecture tests). |
| **2 (`T003`–`T004`)** | `253ef090` | Centralized enums & zero-dep contracts | Moved `SceneLight`, `CompressedFormat`, `BlendFactor`/`BlendOp`/`BlendEquation`, and `MaterialTextureSlot` into `std`-only zero-dep `ddon-render-api` (retiring `StageLightKind`, `stage_light_to_scene_light`, `BcFormat`, 11-arm `gpu_to_decoded`, and repeated slot strings); added `as_str`/`FromStr` on `ddon-render::{Shading, ShadingTier}` (keeping `ddon-render` `serde`-free) and deleted shadow `ShadingMode`/`ShadingTierMode`. Moved `ParamType`/`KeyMode`/`PoolKind` to `ddon-schema::gui`, added `KeyframeMode` and retired `TrackKind`, added `FillMode`/`CullMode` + `Rasterizer` helpers, and added `ObjCollisionShapeKind`. |
| **3 (`T005`–`T006`)** | `fb6fc0cf` | Rich domain models & shared pure utilities | Added typed `MaterialEditError` + validated mutators on `rMaterial` types and `Effect::resolve_{blend,rasterizer,depth_stencil}` (thinning `material_edit.rs` and `material_states.rs`). Composed base `REFS` across all 28 concrete `rEffectList` particle structs via zero-cost slices and `iter_refs()` (`-1,076` net LOC in `T005`). Added `TypedXfs::index()`/`TypedObject<'a>`, hoisted `class_key`/`push_text_ref` in `ddon-client::deps`, and centralized `sha256_hex`, `PngPixelSidecar`, `GuiDocument` codec/bundle helpers, and `sound::import_resource`. |
| **4 (`T007`–`T008`)** | `ef8ed394` | Unified stage engine, generic app pipelines & rich `Scene` | Unified `ddon-export::stage::{sidecar, import, scene_meshes}` across `ddon-cli` and `ddon-gui` (deleting `ddon-cli/src/stage/scene_meshes.rs`, 488 LOC, and `ddon-gui`'s ad-hoc glTF binary reader). Collapsed `platform/import*` onto generic `pick_and_import_bundle` with safe `read_relative`. Added `ClientLookup`, `export_io` combinators, and lazy `InputLoader`. Enriched `ddon-render::Scene` (`image.rs`, co-located `Draw::{skin, node, variant_materials}`, unified `Scene::images: Vec<SceneImage>`, `stats()`/`max_skin_weights_by_material()`/`recolor_by_mesh()`) and centralized `PipelineSpec` / `build_render_pipeline` across all 6 pipeline sites. |
| **5 (`T009`–`T010`)** | Closure commit | Regenerated schemas, full unfiltered gates & closure | Regenerated stale `crates/ddon-cli/schemas/rEffectList.schema.json` via `cargo xtask schemas`, verified MSRV `1.89`, `doc`, `conformance shader`, and unfiltered `RUST_TEST_THREADS=1 cargo xtask check` (**85.0%** workspace coverage). |

## 2. Bugs & Drifts Fixed During Refactoring

1. **Conflicting `cull_mode == 1` interpretation (`T004`, `WAVE2-FIX-1`)**: `ddon-gui/src/handlers/material_states.rs` previously mixed D3D11 values (`0|1 => "None"`, `2 => "Front"`, `3 => "Back"`) against 0-based `nDraw::CULL_MODE` (`0 => None`, `1 => Front`, `2 => Back`), and `format_rasterizer` returned early on `FillMode::Other(_)`. Unified on `ddon-schema::shader::{FillMode, CullMode}` and always format rasterizer flags.
2. **Wrong-kind `ObjectBody::Kept` state fabrication (`WAVE3-FIX-1`)**: `Effect::resolve_{blend,rasterizer,depth_stencil}` decoded kept objects without verifying `obj.kind`, risking fabricated state for non-state kept objects. Guarded all three arms to return `ResolvedState::OtherKind(obj.kind)` with regression tests.
3. **CLI sound import error misattribution (`WAVE3-FIX-1`)**: `ddon-cli/src/sound/import.rs` mapped `ImportError::Original` to `--source` instead of `--like`. Restored accurate path attribution.
4. **Missing skinned bind-pose check in `ddon-gui` (`T007`)**: Unifying `ddon-export::stage::scene_meshes` gave `ddon-gui` full parity with `ddon-cli`'s skinned bind-pose comparison and removed its ad-hoc glTF binary reader.
5. **Raw `dir.join(uri)` path traversal in `ddon-gui` (`T007`, `WAVE4-FIX-1`)**: Font, Model, and Collision imports bypassed `read_relative`; unified all 8 importers onto `read_relative` with explicit empty, NUL, and no-normal-component rejection.
6. **Stale per-part `Draw` fields in combined stage scenes (`WAVE4-FIX-1`)**: After co-locating `skin`, `node`, and `variant_materials` on `Draw`, `append_placed_draws` in `stage_scene.rs` needed explicit clearing so combined stage draws never inherit dangling indices into empty `scene.skins`/`scene.nodes`/unshifted `scene.materials` (covered by `combine_clears_per_part_skin_node_and_variant_material_indices`).

## 3. Verification Gates (Wave 5 Final Run)

- `cargo hakari verify` & `cargo hakari manage-deps --dry-run`: pass
- `cargo xtask deny`: `advisories ok, bans ok, licenses ok, sources ok` (`which` and `bmfont_rs` wrappers kept for active dev-deps)
- `cargo xtask lint`: fmt, clippy `-D warnings`, `ast-grep test` (`16/16`), `ast-grep scan`, 800-line pin clean
- `cargo xtask public-api --check`: all 10 snapshotted crates pass (LF-normalized)
- `cargo test --locked -q -p xtask`: **464 passed, 0 failed** (including `119/119` architecture tests)
- `cargo xtask doc`: pass (zero broken links or rustdoc warnings)
- **MSRV `1.89` check** (`1.89-x86_64-pc-windows-msvc` across all 9 published crates): pass
- `cargo xtask conformance shader` (`DDON_CLIENT_DIR=D:\DDON_02030004\nativePC`): pass (`ddon-cli` **22 passed, 0 failed, 2 ignored**; `ddon-export` **2 passed, 0 failed**; `67.4 s`)
- `cargo xtask schemas`: regenerated `crates/ddon-cli/schemas/rEffectList.schema.json` (298 files)
- `RUST_TEST_THREADS=1 cargo xtask check` (full unfiltered workspace): pass — **85.0%** coverage (`121,052 / 142,378` lines, up from `84.6%` at Spec `046` closure; `ddon-gui` `81.5% → 82.5%`, `ddon-export` `82.8% → 83.0%`, `ddon-cli` `81.1% → 81.2%`, `ddon-render` `88.4% → 88.5%`, `ddon-render-api` `94.8%`)
- **`cargo xtask release-check` (`publish --dry-run`) note**: Expected pre-version-bump failure — `target/package/ddon-client-0.1.0/Cargo.lock` resolves already-published `ddon-schema v0.1.0` from crates.io (checksum `8cb61b96...`), which predates Spec `047`'s newly added `KeyMode`, `ParamType`, `TypedObject`, `TypedXfsIndex`, and `TypedXfs::index()`. Bump the workspace version past `0.1.0` before the next crates.io publish.

## 4. 5-Pillar Revalidation

- **Docs**: All rustdoc links verified clean (`cargo xtask doc`), `public-api` snapshots refreshed and LF-normalized across all 10 crates, `rEffectList.schema.json` regenerated, zero provenance wording in new code/comments.
- **Tests**: 6 principled architectural rules (`119/119` tests with planted-violation tables), 16/16 `ast-grep` rule suites, `enum_tables.rs`, `material_edit_and_state_resolve.rs` (including wrong-kind `Kept`), `effect_list_particle_refs.rs` (all 28 concrete particle kinds), `combine_clears_per_part_skin_node_and_variant_material_indices`, and full `85.0%` coverage.
- **Performance**: Eliminated redundant `TypedXfs::index()` build in `data_areas.rs`, zero-heap-alloc `iter_refs()` over `rEffectList` particles, lazy `InputLoader` avoids opening `Client`/`Cipher::pc()` on local-only CLI runs, and stale `target/debug/incremental` + `target/release-check` cleanup reclaimed ~40 GB (`D:` **31.66 GB free** after `llvm-cov-target` removal).
- **Tools**: `cargo xtask schemas` caught `rEffectList.schema.json` drift immediately; `deny.toml` wrappers verified against active dev-deps; `release-check` crates.io `0.1.0` drift documented for the next version bump.
- **Harness**: All waves ran sequentially on `gemini-helium-high` (`Model: "inherit"`) with adversarial `ddon-reviewer` audits before every commit. Returning `.specify/active-specs.json` to `["045"]` to resume Spec `045` Wave 4 (Light Pre-Pass).
