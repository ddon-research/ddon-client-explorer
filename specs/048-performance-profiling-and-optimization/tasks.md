---
description: "Task list for Spec 048: Performance Profiling, Tooling & Bottleneck Optimization"
---

# Tasks: Performance Profiling, Tooling & Bottleneck Optimization

**Prerequisites**: `spec.md`, `plan.md`  
**Concurrency Rule**: Strictly **ONE `ddon-implementer` at a time** sequentially per wave, adversarial `ddon-reviewer` (`Model: "inherit"`, Helium) before every wave commit, signed commit + automatic `git push origin main`.

---

## Wave 1: Profiling & Benchmarking Infrastructure (`US1`)

- [x] T001 [US1] Add `[profile.profiling]` (`debug = true`, `strip = false`), `[profile.dev.package.{texpresso,image_dds,bcdec_rs}] opt-level = 3`, `cargo xtask profile` (`cpu`/`heap`/`timings`/`bloat`), and optional `dhat-heap` on `ddon-cli`/`ddon-gui` (`externals.tsv`, `deny.toml`, `hakari.toml`) (`B3006`)
- [x] T002 [US1] Add `divan` microbenchmarks (`benches/hot_paths.rs`) in `ddon-client`, `ddon-schema`, `ddon-export`, `ddon-render`, and `ddon-gui` + `WAVE1-REV-1` review (`B3007`)

## Wave 2: Core Storage, Archive & Deflate Memory + Throughput (`US2`)

- [x] T003 [US2] Eliminate `ResourceArchive::write` per-entry clone, drop `bytes` after `check_container` in `verify`, reuse `flate2::Decompress`, skip `Plain` `to_vec()`, and single-pass `verify/entries.rs` for XFS/`rZone`/nested archives (`B3008`)
- [x] T004 [US2] Compact `ArchiveIndex` (single `holders: Vec<Holder>`, no per-lookup lowercase alloc, $O(\log N)$/$O(1)$ loose lookup, reusable `Deciphering` buffer) and optimize `ddon-deflate` (`runs` iterator, split borrow, pre-sized output) + `WAVE2-REV-1` review (`B3009`)

## Wave 3: Schema & Shader Pipeline Hotspots (`US3`)

- [x] T005 [US3] Optimize `shader_reverse` (two-pass strict-first filter, reusable `VariantScratch`, `rayon` parallelism in `ddon-cli`) and `rEffectList` (single-pass read/write, $O(N)$ overlap check) (`B3010`)
- [x] T006 [US3] Optimize `.mfx` `pool::Builder`, `.spkg` pre-reserve & hoisted `stream_end`, `Xfs` `const fn`/borrowed pool/chunked strings, `rGUIMessage` 3-pass `JAMCRC`, `hlsl::dag` `[u8; 32]` live-out bitmasks, and SM3→naga `Statement::Emit` coalescing + `WAVE3-REV-1` review (`B3011`)

## Wave 4: Stage Export Memory, Texture Codecs, Renderer & GUI Frame Performance (`US4`)

- [x] T007 [US4] Profile `stage export 100` with `dhat-heap`, bound peak RAM (promptly release intermediate decoded textures/model buffers), progressive mip downsampling, and $O(N)$ memoized `Hierarchy::of` (`B3012`)
- [x] T008 [US4] Cache `spkg` `group1` `BindGroup`s, pool `uses_world` uniform buffers, hoist `NativeFrameUniforms`, pre-pack static constants, drop single-layout `SpkgVertexCache::sources`; add `Arc<TableData>` + cached filter + `AsyncJob` build, alloc-free `Tree::rows`, and LRU icon caches in `ddon-gui` + `WAVE4-REV-1` review (`B3013`)

## Wave 5: Before/After Profiling Proof, Full Gates & Closure (`US5`)

- [ ] T009 [US5] Re-run all 8 real-client workloads (`samply`/`dhat`/`divan`/OS memory) and pass unfiltered `hakari`, `deny`, `lint`, `public-api --check`, `xtask`, `doc`, `conformance shader archive effect_list xfs gui_message index`, and `RUST_TEST_THREADS=1 cargo xtask check` (`B3014`)
- [ ] T010 [US5] Write `research/retrospective.md` with before/after tables, complete 5-pillar revalidation across `docs`, `tests`, `performance`, `tools`, and `harness`, close Spec `048`, return `.specify/active-specs.json` to `["045"]`, commit signed & push (`B3015`)

---

## Backlog

- [x] B3006 [high] PERF-TOOLING (`specs/048-performance-profiling-and-optimization/tasks.md#wave-1` Wave 1, T001): `[profile.profiling]`, `xtask profile`, `dhat-heap`, BC codec dev opt-level 3.
- [x] B3007 [high] PERF-BENCHES (`specs/048-performance-profiling-and-optimization/tasks.md#wave-1` Wave 1, T002): `divan` microbenchmarks across 5 crates.
- [x] B3008 [high] PERF-ARCHIVE-VERIFY (`specs/048-performance-profiling-and-optimization/tasks.md#wave-2` Wave 2, T003): In-place archive write, drop raw `.arc`, reusable `Decompress`, single-pass verify.
- [x] B3009 [high] PERF-INDEX-DEFLATE (`specs/048-performance-profiling-and-optimization/tasks.md#wave-2` Wave 2, T004): Compact `ArchiveIndex` & `ddon-deflate` zero-alloc `runs`.
- [x] B3010 [high] PERF-REVERSE-EFL (`specs/048-performance-profiling-and-optimization/tasks.md#wave-3` Wave 3, T005): `shader_reverse` 8–20× speedup & `rEffectList` single-pass.
- [x] B3011 [high] PERF-SCHEMA-SHADER (`specs/048-performance-profiling-and-optimization/tasks.md#wave-3` Wave 3, T006): `.mfx`, `.spkg`, `Xfs`, `.gmd`, `hlsl::dag`, SM3→naga emit coalescing.
- [x] B3012 [high] PERF-STAGE-EXPORT (`specs/048-performance-profiling-and-optimization/tasks.md#wave-4` Wave 4, T007): `dhat-heap`-guided `stage export 100` peak RAM reduction, progressive mips, `Hierarchy::of`.
- [x] B3013 [high] PERF-RENDER-GUI (`specs/048-performance-profiling-and-optimization/tasks.md#wave-4` Wave 4, T008): `ddon-render` BindGroup/buffer reuse & static constant pre-pack; `ddon-gui` 60 FPS table/tree/icon LRU.
- [ ] B3014 [high] PERF-VERIFY-048 (`specs/048-performance-profiling-and-optimization/tasks.md#wave-5` Wave 5, T009): Before/after profiling proof & full unfiltered gates.
- [ ] B3015 [medium] RETRO-048 (`specs/048-performance-profiling-and-optimization/tasks.md#wave-5` Wave 5, T010): Retrospective and `docs`/`tests`/`performance`/`tools`/`harness` 5-pillar revalidation.
