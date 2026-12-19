# Feature Specification: Performance Profiling, Tooling & Bottleneck Optimization

**Feature Branch**: `main`

**Created**: 2026-12-19

**Status**: Active

**Input**: Profile CPU and memory usage across real Dragon's Dogma Online client workloads (`D:\DDON_02030004\nativePC`), introduce proper CPU/heap/microbenchmark tooling, eliminate the highest-impact CPU, memory, and frame-time bottlenecks, and prove improvements quantitatively before resuming Spec `045` Wave 4.

**Prerequisites**: Spec `047` closed (`1eeb18ff`), pushed to `origin/main`; `D:` clean (**96.60 GB free**).

## Measured Baseline (`D:\DDON_02030004\nativePC`, Release Build)

| Workload | Wall | CPU | Peak WS | Peak Paged | Dominant Measured Bottleneck (`samply` 1000 Hz) |
| --- | ---: | ---: | ---: | ---: | --- |
| `stage export 100` | 17.80 s | 88.91 s | 2,758 MB | 4,573 MB | 24.0% file I/O, 10.0% `memcpy_avx512`, 19.3% inflate/decode/mesh; **4.57 GB peak RAM** |
| `shader reverse` (`root.spkg` + `.mfx`) | 6.96 s | 6.83 s | 175 MB | 204 MB | **100% single-threaded**; **32.5% heap allocator**, 46.8% `select_best_variants`/`eval_slot_pick` |
| `catalog export` | 4.69 s | 6.16 s | 365 MB | 378 MB | 70.6% `NtCreateFile`, 9.0% heap allocator |
| `index` (cold full client) | 4.56 s | 23.61 s | 146 MB | 147 MB | 82.8% file open/close syscalls + `ArchiveIndex` 2× `BTreeMap<_, Vec<Holder>>` |
| `verify --entries --recompress st0100` | 3.79 s | 57.64 s | 1,377 MB | 1,498 MB | **62.9% `ddon-deflate`**; **1.50 GB peak RAM** |
| `verify --entries st0100` | 1.62 s | 18.81 s | 1,031 MB | 1,191 MB | 13.9% `memcpy`/`memmove`/`memcmp`, 35.4% Blowfish+inflate+copy; 3× archive RAM live per rayon thread |
| `shader naga` (`root.spkg`) | 1.06 s | 3.59 s | 51 MB | 46 MB | 89.3% file write syscalls; ~10% SM3→naga |
| `shader programs` (`.mfx`) | 0.32 s | 0.27 s | 25 MB | 18 MB | 16.9% heap allocator, 20.9% AST/pool emit |

## User Scenarios & Testing *(mandatory)*

### User Story 1 — Profiling & Benchmarking Infrastructure (`Wave 1`, Priority: P1)

As a maintainer, I want a symbolicated `[profile.profiling]`, a `cargo xtask profile` command wrapping `samply`, `dhat-heap`, `cargo --timings`, and `cargo bloat`, optional `dhat` heap profiling on `ddon-cli`/`ddon-gui`, and `divan` microbenchmarks across hot paths so future performance regressions are measurable.

### User Story 2 — Core Storage, Archive & Deflate Memory + Throughput (`Wave 2`, Priority: P1)

As a user running `verify`, `index`, or archive exports, I want single-copy in-place archive writes, early release of raw `.arc` buffers during `verify`, reusable `flate2::Decompress`, zero-copy `Plain` deciphering, single-pass `verify` of XFS/`rZone`/nested archives, a compact `ArchiveIndex`, and leaner `ddon-deflate` block emission.

### User Story 3 — Schema & Shader Pipeline Speedups (`Wave 3`, Priority: P1)

As a shader/data author, I want `shader_reverse` to run 8–20× faster via strict-first filtering, reusable scratch buffers, and `rayon` parallelism, plus eliminated double-work and excessive allocations in `rEffectList`, `.mfx` string pool, `.spkg`, `Xfs`, `rGUIMessage`, `hlsl::dag`, and SM3→naga `Statement::Emit` coalescing.

### User Story 4 — Stage Export RAM, Renderer & GUI 60 FPS (`Wave 4`, Priority: P1)

As a 3D/GUI user, I want `stage export 100` peak memory bounded cleanly, progressive mipmap downsampling, $O(N)$ `Hierarchy::of`, cached native `.spkg` `group1` `BindGroup`s & pooled uniform buffers, pre-packed static shader constants, and allocation-free 60 FPS GUI tables and 100k-entry tree navigation with bounded icon caches.

### User Story 5 — Quantitative Proof & Closure (`Wave 5`, Priority: P1)

As a maintainer, I want before/after `samply`/`dhat`/`divan` measurements across the real-client workloads, passing unfiltered workspace gates, byte-for-byte conformance parity, and a clean 5-pillar retrospective before resuming Spec `045` Wave 4.

## Requirements *(mandatory)*

- **FR-001**: Profiling tooling MUST provide full Rust PDB symbols (`[profile.profiling]`: `debug = true`, `strip = false`), `cargo xtask profile` (`cpu`, `heap`, `timings`, `bloat`), optional `dhat-heap` feature on `ddon-cli`/`ddon-gui` only, and dev-only `divan` microbenchmarks.
- **FR-002**: Every optimization MUST preserve 100% byte-for-byte round-trip parity (`verify`, `ddon-deflate`, `rEffectList`, `.mfx`, `Xfs`, `.gmd`, deterministic `shader_reverse` output).
- **FR-003**: Peak memory during `verify --entries st0100` and `stage export 100` MUST drop substantially, verified by OS Peak WS/Paged counters and `dhat-heap`.
- **FR-004**: `ddon-render-api` stays `std`-only (0 normal/build deps); `ddon-render` stays `serde`-free and `workspace-hack`-free; all 6 Spec `047` architectural rules stay green.
- **FR-005**: Every `.rs` file stays `<= 800` lines, zero `unsafe`/`unwrap`/`panic!`/`unreachable!` in `src/`, zero `#[cfg(test)]` in `src/`, zero provenance wording in comments.

## Success Criteria *(mandatory)*

- **SC-001**: `cargo xtask profile` (`cpu`, `heap`, `timings`, `bloat`) and all 5 `divan` benchmark targets compile and run cleanly.
- **SC-002**: Measured before/after improvements on `shader_reverse`, `verify --entries st0100`, `verify --entries --recompress st0100`, `index`, and `stage export 100` recorded in `research/retrospective.md`.
- **SC-003**: Unfiltered `RUST_TEST_THREADS=1 cargo xtask check`, `doc`, `deny`, `lint`, `hakari`, `public-api --check`, and `conformance shader archive effect_list xfs gui_message index` all pass.
- **SC-004**: All landed wave commits are ED25519-signed and pushed to `origin/main`.
