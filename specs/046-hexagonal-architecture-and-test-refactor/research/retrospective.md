# Spec 046 Retrospective: Hexagonal Architecture, DDD Separation & Black-Box Test Refactor

**Spec**: `046-hexagonal-architecture-and-test-refactor`  
**Status**: Closed (2026-12-18)  
**Commits on `main`**: `671516c0` (Bootstrap), `2bcbe1ff` (Wave A), `0f976281` (Wave B), `67a23179` (Wave C), `3405f510` (Wave D), and the Wave E closure commit.

## 1. Outcomes by Wave

| Wave | Scope | Key Outcomes |
| --- | --- | --- |
| **A (`T001`–`T002`)** | Zero-crate-boundary domain extraction & idiomatic quick wins | Centralized `ddon_schema::texture::header_info`, `Pass::state_indices`, `Effect` edit helpers, `Package` validation; tightened `crates.tsv` and `ddon-gui/Cargo.toml`; reduced `#[expect]` hotspots by 26. |
| **B (`T003`–`T004`)** | Shared pure contract (`ddon-render-api`) & adapter consolidation | Created `std`-only, zero-dep `ddon-render-api` (no `workspace-hack`), deleting `ddon-gui/src/model3d.rs`'s 203-line manual DTO mapper (`759 → 596`). Extracted shared `FxcRunner` in `ddon-client-fs::fxc`, centralized GLB chunk extraction in `ddon-export::gltf_read`, and moved pure `probe_spkg_binding` / `collect_ordered_materials` into `ddon-export/src/shader_bind/attach.rs` (`shader_attach.rs` `652 → 168`). Switched active model config/pricing to Gemini Helium (`gemini-helium`). |
| **C (`T005`–`T006`)** | Semantic newtypes, bool reduction & typed library errors | Introduced `MatrixRows`, `DepthState`, `ShaderId`, `ProgramIndex`, `ObjectHandle`, `PassType`, `ExtendedSurfaceKind`, and `NativeShaderStatus`; reduced `struct_excessive_bools` from `19 → 14`; replaced **all** library `Result<_, String>` and `Result<_, Vec<String>>` across all 5 library crates with typed `thiserror` error enums and `#[source]` chains. |
| **D (`T007`–`T008`)** | God-file separation of concerns | Split `ddon-gui` (`shader_diag`, `material`, `table`, `event_3d`, `view2d`, `objects_view`, `export_io`) into pure logic modules (zero `egui`/`eframe` imports across 11 pure modules) and thin egui UI modules. Split `ddon-render/src/gpu/frame.rs` (`689 → 172` + `resources`/`encode`/`instanced`) and `scene/build.rs` (`791 → 315` + `materials`/`geometry`/`skin`), deduplicating `finish_readback`. |
| **E (`T009`–`T010`)** | Shared test kit, equivalence-class `rstest` tables, real-client GPU conformance & closure | Extracted `ddon-client-test::fixture::{shader, event}` (1,516 lines across 9 modules) and migrated 31 test files (`-2,465` LOC removed across existing files; net `-949` LOC including new modules). Retired `shader_bridge_{parity,regressions,wave2,wave2_pack}.rs` into domain-named modules (`control_flow`, `liveness`, `lowering`, `vertex_pack`), converted `shader_hlsl.rs` into 5 `#[rstest]` equivalence-class tables (`231 == 231` preserved cases), replaced brittle `Debug`-string assertions in `shader_attach_diag.rs` and `shader_tiers.rs` with typed state checks, pruned 4 duplicate cases in `shader_bridge.rs`, and added `crates/ddon-cli/tests/conformance/shader/gpu_draw.rs::native_spkg_wgsl_gpu_draw`. |

## 2. Real Bug Caught by New Conformance Row

Adding `shader::gpu_draw::native_spkg_wgsl_gpu_draw` immediately caught a genuine DX9-to-WGSL constant-bank collision that synthetic tests had missed:

- **Symptom**: Real-client `TSystem` (`id=0x0004057bbe27ba62`, `vs=0`, `ps=0`) rendered `0/4096` non-background pixels because `ps_light_param0` (`c1..c8`) overwrote `vs_view_proj` (`c1..c4`) and `vs_world` (`c5..c7`) in a single shared `@group(0) @binding(0)` uniform buffer.
- **Fix (`T009c`)**: Split `@group(0)` uniform bindings by stage in `ddon-export/src/shader/translator.rs` (VS `0..=2`, PS `3..=5`), added `ConstantStage { Vertex, Pixel }` and `pack_vs_float_constants_with_frame` / `pack_ps_float_constants_with_frame` in `ddon-render/src/scene/spkg_binding`, and wired separate `vs_c_buffer` / `ps_c_buffer` in `ddon-render/src/gpu/spkg`.
- **Additional guard (`WAVEE-FIX-1`)**: Guarded `record_matrix_slot` in `ddon-export/src/shader_bind/constants.rs` to `Stage::Vertex` with regression test `ps_matrix_constants_do_not_clobber_vs_matrix_slots` (under `--all-features`).
- **Verified result**: `native_spkg_wgsl_gpu_draw` passes with `981/4096` non-background pixels (`center=[0, 0, 0, 15]`, distinct from Tier-1 fallback).

## 3. Follow-Ups Tracked for Spec 045 Waves 4–5

1. **Per-stage non-`def` `CTAB` constant arrays**: `ConstantAccumulator` in `ddon-export/src/shader_bind/constants.rs` still merges non-`def` `float_constants`, `int_constants`, and `bool_constants` across VS and PS (and `i_buffer`/`b_buffer` are shared across bindings `1`/`4` and `2`/`5`). Split `vs_`/`ps_` arrays when implementing Spec `045` Wave 4 Light Pre-Pass if any deferred/material pair shows colliding indices.
2. **Non-zero luminance assertion in `gpu_draw.rs`**: `find_forward_real_binding` currently falls back from `TMaterialStd`/`TMaterialNull` to `TSystem` (`[0, 0, 0, 15]`). Once Wave 4 Light Pre-Pass lands, upgrade `gpu_draw.rs` to assert nonzero luminance on a lit `TMaterialStd` draw.
3. **`ddon-render` GPU test serialization in `xtask`**: Running `cargo xtask check` with default test threads hung inside `ddon-render/tests/draw.rs` due to parallel GPU thread contention under `llvm-cov`, while `RUST_TEST_THREADS=1 cargo xtask check` passed cleanly in `592.9 s`. Consider running `ddon-render` GPU test binaries single-threaded by default inside `xtask`.
4. **Minor residual items**: `crates/ddon-render/src/scene.rs` is `773` lines (under 800, monitor in Wave 4); `crates/ddon-gui/src/handlers/event_3d.rs` keeps `&egui::Context` on `ensure` to preserve the public signature; `crates/ddon-client/tests/it/shader_reverse_phase2.rs` retains a pre-existing filename.

## 4. Final Verification Gates (all exit 0)

- `cargo hakari verify` & `cargo hakari manage-deps --dry-run`: pass
- `cargo xtask deny`: `advisories ok, bans ok, licenses ok, sources ok`
- `cargo xtask lint`: fmt, clippy `-D warnings`, ast-grep 15/15 rule tests + scan, 800-line pin clean
- `cargo xtask public-api --check`: all 10 snapshotted crates pass
- `cargo xtask doc`: pass (fixed 2 broken intra-doc links to `super::timeline::TimelineState` in `ddon-gui/src/handlers/event_3d.rs`)
- `cargo xtask release-check`: pass (`rust-version` 1.89, `direct-minimal-versions` 96.7 s after bumping `Cargo.toml` `serde_json` floor `1.0.154 → 1.0.157` to match `Cargo.lock`/`workspace-hack`, `publish` dry-run 156.0 s; `unavailable: cargo semver-checks`)
- `cargo xtask conformance shader` (`DDON_CLIENT_DIR=D:\DDON_02030004\nativePC`): pass (`ddon-cli` 22 passed, 0 failed, 2 ignored; `ddon-export` 2 passed, 0 failed; `75.6 s`)
- `RUST_TEST_THREADS=1 cargo xtask check` (full unfiltered workspace): pass (**84.6%** workspace coverage: `120,811 / 142,738` lines — `ddon-render-api` 100.0%, `ddon-client-api` 98.3%, `ddon-schema-api` 91.0%, `ddon-deflate` 90.3%, `ddon-client-test` 88.9%, `ddon-client-fs` 88.7%, `ddon-render` 88.4%, `ddon-schema` 88.3%, `ddon-client` 86.3%, `ddon-schema-derive` 83.7%, `ddon-export` 82.8%, `ddon-gui` 81.5%, `ddon-cli` 81.1%)

## 5. 5-Pillar Closure Audit

- **Docs**: All rustdoc links verified clean (`cargo xtask doc`), `public-api --check` green across all 10 crates, zero provenance/wave wording in comments or new filenames; `ddon-editor` + manual `docs/` sync remain scheduled in Spec `045` Wave 5 alongside the Light Pre-Pass docs.
- **Tests**: Shared `ddon-client-test::fixture::{shader, event}`, `rstest` equivalence-class tables, typed UI assertions, real-client SPKG→WGSL→GPU conformance row, `ps_matrix` regression test, and `handlers.rs` `kittest` budget bump (`32 → 128`).
- **Performance**: Eliminated `view2d` per-node `String` allocations (`normalize_node_filter` hoisted with zero-alloc ASCII matching); deduplicated `finish_readback`; shared `i_buffer`/`b_buffer` across VS/PS constant bindings; `target/` cleaned via `clean-stale --days 1` and `llvm-cov-target` cleanup (`D:` **47.18 GB free**).
- **Tools**: Aligned `Cargo.toml` `serde_json` floor with `Cargo.lock`/`workspace-hack`; noted `xtask` GPU test-thread serialization follow-up above; `release-check` and unfiltered `check` verified end-to-end.
- **Harness**: Active orchestration switched to Gemini Helium (`gemini-helium`) with matching pricing in `.agents/config/route_prices.toml`; `.specify/active-specs.json` transitions back to `["045"]` for Wave 4.
