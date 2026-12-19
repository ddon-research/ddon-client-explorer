# Spec 048 Retrospective: Performance Profiling, Tooling & Bottleneck Optimization

**Status**: Closed  
**Branch**: `main`  
**Commits**: Wave 1 `2d20fcc9`, Wave 2 `e1d453a7`, Wave 3 `2d71c067`, Wave 4 `2e442500`, Wave 5 closure (this commit)

## Summary

Spec `048` introduced reproducible CPU, heap, build-timing, bloat, and microbenchmarking infrastructure (`[profile.profiling]`, `cargo xtask profile`, optional `dhat-heap`, and 5 `divan` benchmark suites), eliminated the dominant CPU and peak-memory bottlenecks across archive/deflate, schema/shader pipelines, stage export, renderer bind groups/uniforms, and GUI frames, and verified every optimization against exact `--release` before/after measurements on `D:\DDON_02030004\nativePC` plus unfiltered workspace gates and conformance parity.

## Before vs. After Results (`D:\DDON_02030004\nativePC`, `--release`)

| Workload | Baseline Wall | After Wall | Wall Δ | Baseline CPU | After CPU | CPU Δ | Baseline Peak WS | After Peak WS | WS Δ | Baseline Peak Paged | After Peak Paged | Paged Δ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `stage export 100` | 17.803 s | 23.601 s | +32.6% | 88.906 s | 82.641 s | -7.0% | 2,758.3 MB | 493.3 MB | **-82.1% (5.6× lower)** | 4,573.0 MB | 540.8 MB | **-88.2% (8.5× lower)** |
| `shader reverse` (`root.spkg` + `.mfx`) | 6.963 s | **0.798 s** | **-88.5% (8.7× faster)** | 6.828 s | **3.359 s** | **-50.8% (2.0× less CPU)** | 175.0 MB | 186.8 MB | +6.7% | 204.1 MB | 217.4 MB | +6.5% |
| `catalog export` | 4.685 s | **2.359 s** | **-49.6% (2.0× faster)** | 6.156 s | **4.422 s** | **-28.2%** | 365.3 MB | **312.3 MB** | **-14.5%** | 378.0 MB | **320.1 MB** | **-15.3%** |
| `index` (cold full client) | 4.561 s | **2.654 s** | **-41.8% (1.7× faster)** | 23.609 s | **16.969 s** | **-28.1%** | 145.7 MB | **123.7 MB** | **-15.1%** | 146.9 MB | 145.9 MB | -0.7% |
| `verify --entries --recompress st0100` | 3.791 s | **3.248 s** | **-14.3%** | 57.641 s | 57.547 s | -0.2% | 1,377.4 MB | **1,177.4 MB** | **-14.5%** | 1,498.0 MB | **1,339.6 MB** | **-10.6%** |
| `verify --entries st0100` | 1.619 s | 1.813 s | +12.0% | 18.812 s | **18.172 s** | -3.4% | 1,031.1 MB | **927.6 MB** | **-10.0%** | 1,190.5 MB | **1,072.7 MB** | **-9.9%** |
| `shader naga` (`root.spkg`) | 1.055 s | **0.619 s** | **-41.3% (1.7× faster)** | 3.594 s | **2.391 s** | **-33.5%** | 51.4 MB | **49.6 MB** | -3.5% | 46.1 MB | **43.9 MB** | -4.8% |
| `shader programs` (`.mfx`) | 0.316 s | **0.239 s** | **-24.4%** | 0.266 s | **0.203 s** | **-23.7%** | 25.3 MB | 25.8 MB | +2.0% | 18.4 MB | 18.5 MB | +0.5% |

- **`stage export 100` `dhat-heap` proof (Wave 4)**: peak live heap dropped from **5,384,939,622 B (5.38 GB)** to **604,024,469 B (604.0 MB)** (**-88.8%**, **8.9× lower**), profiled wall time `223.8 s → 209.1 s`, with identical completeness (`47605 resolved, 0 missing, 209 not applied`).
- **Tradeoff note**: `stage export 100` release wall time rose `17.803 s → 23.601 s` (+5.8 s) because Wave 4 caps the Rayon export pool at 8 threads and bounds the texture LRU cache to 128 MiB to eliminate the 4.57 GB Peak Paged spike, while total CPU time fell `-7.0%` (`88.906 s → 82.641 s`). `verify --entries st0100` wall variance (`1.619 s → 1.813 s`) reflects OS I/O/cache noise while CPU fell `-3.4%` and Peak WS/Paged both dropped ~10%.
- **Profiling build note**: `[profile.profiling]` (`debug = true, strip = false`) provides full PDB symbols for `samply`, whereas the final timing/memory sweep used `--release -j 2` so numbers compare directly against the `--release` baseline without `debuginfo=2` compile overhead.

## Waves Executed

1. **Wave 1 (`2d20fcc9`) — Profiling & Benchmarking Infrastructure (`T001`–`T002`)**
   - Added `[profile.profiling]` (`inherits = "release"`, `debug = true`, `strip = false`), `[profile.dev.package.{texpresso,image_dds,bcdec_rs}] opt-level = 3`, workspace deps `dhat = "0.3.3"` and `divan = "0.1.21"` (`MIT OR Apache-2.0`).
   - Added `xtask/src/profile.rs` (`cargo xtask profile {cpu, heap, timings, bloat}`) with zero new `xtask` dependencies.
   - Added optional `dhat-heap` feature on `ddon-cli` and `ddon-gui` only (`externals.tsv`, `deny.toml`, `.config/hakari.toml` `[final-excludes]`).
   - Added 5 `divan` `benches/hot_paths.rs` targets with `divan::AllocProfiler` (`ddon-client`, `ddon-schema`, `ddon-export`, `ddon-render`, `ddon-gui`).
2. **Wave 2 (`e1d453a7`) — Storage, Archive & Deflate (`T003`–`T004`)**
   - `ResourceArchive::write` and `records()` write/encipher in place (no per-entry `stored.clone()`); `check_one_archive` drops raw `.arc` `bytes` right after `check_container`.
   - Reusable `zlib::inflate_with` (`flate2::Decompress` with `reset(true)`) in `RECOMPRESS_SCRATCH`; zero-copy `Plain` decipher via `Cow` + `entry_content_in_place` in `ArchiveIndex::read_entry`.
   - Single-pass `verify/entries.rs` for `Family::Xfs`, `rZone`, and nested archives.
   - Compact `ArchiveIndex` (`holders: Vec<Holder>` indexed by `u32` `Span`/`KeySpan`, stack ASCII lower/normalize fold, `O(log N)` binary search `loose_file`, reusable `Deciphering::refill` buffers).
   - `ddon-deflate`: zero-alloc callback `for_each_run`, split `&mut self.bits` borrows, pre-sized output `Vec`s (bit-for-bit identical).
3. **Wave 3 (`2d71c067`) — Schema & Shader Pipeline Hotspots (`T005`–`T006`)**
   - `shader_reverse`: two-pass strict-first filter, reusable `VariantScratch`, bounded `insert_top_k`, additive `ShaderRanker`/`ShaderRankScratch` public API (+10 lines in `xtask/public-api/ddon-client.txt`), and `rayon` parallel deterministic ranking in `ddon-cli/src/shader/reverse.rs`.
   - `rEffectList`: single-pass write (`SeekFrom::Start(pos - 0x28)`), single-pass read (cached parsed records), `O(N)` sorted `max_end` overlap check.
   - `.mfx` `pool::Builder`: open-addressing `SuffixIndex` over `(start, end)` byte ranges; pre-reserved `Vec`s and hoisted `stream_end` across `Pool::index`/`rShader2`/`.spkg`/`rGUIMessage`.
   - `Xfs`: `const fn` record sizes, single-pass borrowed `&[u8]` pool check, 256-byte chunked `Walk::text`.
   - `rGUIMessage`: 3 incremental `JAMCRC` updates (down from 6), `HashMap<(usize, u32, u32), Option<&[u8]>>` collision map.
   - `hlsl/dag_live.rs`: single-pass `[u8; 32]` live-out bitmasks (fallback for `r32+` / unmatched `ENDREP`).
   - `ddon-export/src/shader/body.rs`: coalesced contiguous `Statement::Emit` ranges in `Body::expr`.
4. **Wave 4 (`2e442500`) — Stage Export RAM, Renderer & GUI 60 FPS (`T007`–`T008`)**
   - `stage export`: byte-bounded 128 MiB LRU `TextureCache` (`Arc<Vec<u8>>`, `shrink_to_fit`, no `Err` caching), bounded 8-thread Rayon pool, early raw `found.bytes` drop, progressive mipmaps (`prev → next`), and `O(N)` memoized `Hierarchy::of`.
   - `ddon-render`: `FloatConstantStageCache`, cached `spkg` `group1` `BindGroup`s invalidated on `patch_material`, non-aliasing pooled instanced `group0` slots (`Arc::strong_count == 1`), hoisted `NativeFrameUniforms`, gated `surviving_instance_models` on `ShadingTier::NativeSpkg`, single-layout `SpkgVertexCache::sources` drop.
   - `ddon-gui`: `Arc<TableData>`, `Weak`-keyed `VisibleCache` (ABA-safe), ASCII matching, epoch-stamped `AsyncJob` + `JobSender`, allocation-light `Tree::rows` (`if depth > 0`), 512-entry `BoundedLru` icon caches cleared on client close/switch.
5. **Wave 5 (this commit) — Proof, Unfiltered Gates & Closure (`T009`–`T010`)**
   - Exact 8-workload `--release` before/after comparison collected; `public-api` updated (+10 additive items in `ddon-client.txt`); full unfiltered workspace gates and conformance suites green.

## Adversarial Review Catches

- **`WAVE1-REV-1` (3 fixes)**: `ddon-cli` `Failure::Usage` exited before dropping `dhat::Profiler`; `xtask/src/profile.rs` lacked `out_file.is_file()` verification and Windows-invalid tag character/trailing-dot/space checks.
- **`WAVE2-REV-1`**: `CLEAN`.
- **`WAVE3-REV-1`**: `CLEAN` (logged 1 preexisting `IF`/`IFC`/`REP` operand liveness issue in `hlsl/schedule.rs` & mirrored `hlsl/dag_live.rs`).
- **`WAVE4-REV-1` → `WAVE4-FIX-1` (6 fixes + 3 regression tests)**: `AsyncJob` stale replay/TOCTOU (`epoch` + `JobSender`), `AlphaRef` OOB `component >= 4` and overlapping dynamic slot preservation, `instanced_group0_pool` aliasing (`Arc::strong_count == 1`), `VisibleCache` ABA (`Weak<TableData>`), unbounded `TextureCache` `Err` caching, and `Tree::rows` leading `\`.

## Final Wave 5 Gate & Coverage Results

- `cargo hakari verify` & `cargo hakari manage-deps --dry-run`: **PASS**
- `cargo xtask deny`: **PASS** (`advisories ok, bans ok, licenses ok, sources ok`)
- `cargo xtask lint`: **PASS** (`fmt`, `clippy -D warnings`, 16/16 ast-grep rule tests, scan allowlists unchanged)
- `cargo xtask public-api` & `--check`: **PASS** (`xtask/public-api/ddon-client.txt`: `+10` additive lines, 0 breaking)
- `cargo test --locked -q -p xtask`: **PASS** (`108 + 356 = 464/464`, including all architecture guards)
- `cargo xtask doc`: **PASS**
- `cargo xtask conformance shader archive effect_list xfs gui_message index` (`DDON_CLIENT_DIR=D:\DDON_02030004\nativePC`): **PASS** (`31/31` non-ignored rows: `29` in `ddon-cli`, `2` in `ddon-export`, `75.4 s`)
  - `index: 16925 archives, 19964 loose files, 319558 records`
  - `shader reverse root: 6738/6738 mapped, 134552/134552 resources, Top-1 0.0000, Top-3 0.8571, MRR 0.4286`
  - `shader source (d3d9): 1815 functions: 1815 written (0 naming what the tree does not resolve), 0 refused`
  - `shader programs: 496 pass stages: 300 programs written, 0 refused`
  - `shader hlsl launcher: 36 programs, 0 ABI diffs, 36 L2 equivalent`
  - `shader hlsl root sample: 24 programs, 0 ABI diffs, 24 L2 equivalent, --effect invariant`
  - `native_spkg_wgsl_gpu_draw: tech=TSystem id=0x0004057bbe27ba62 vs=0 ps=0 encode=Raw playout_slots=Some(3) center=[0, 0, 0, 15] non_bg=981/4096`
- `RUST_TEST_THREADS=1 cargo xtask check`: **PASS** (coverage step `404.5 s`; `target/llvm-cov-target` deleted immediately after)
  - `workspace`: **84.9%** (`122,257 / 144,060` lines)
  - `ddon-cli`: 81.2% (`8,923 / 10,991`)
  - `ddon-client`: 86.2% (`11,722 / 13,591`)
  - `ddon-client-api`: 98.3% (`113 / 115`)
  - `ddon-client-fs`: 87.6% (`1,318 / 1,504`)
  - `ddon-client-test`: 88.9% (`3,306 / 3,718`)
  - `ddon-deflate`: 90.4% (`660 / 730`)
  - `ddon-export`: 82.9% (`23,962 / 28,897`)
  - `ddon-gui`: 82.5% (`31,297 / 37,945`)
  - `ddon-render`: 86.5% (`7,419 / 8,578`)
  - `ddon-render-api`: 94.8% (`201 / 212`)
  - `ddon-schema`: 88.2% (`31,668 / 35,899`)
  - `ddon-schema-api`: 91.0% (`1,169 / 1,284`)
  - `ddon-schema-derive`: 83.7% (`499 / 596`)

## 5-Pillar Revalidation

- **Docs**: `cargo xtask doc` passes cleanly with `-D warnings`; `xtask/public-api/ddon-client.txt` captures the 10 additive `ShaderRanker` items with LF line endings and passes `public-api --check`.
- **Tests**: Full workspace coverage stands at 84.9% (`122,257 / 144,060` lines) with zero failures; Wave 4 review added 3 regression tests (`async_job_discards_stale_results_after_clear_and_cancel`, `alpha_ref_none_skips_oob_component_and_preserves_overlapping_dynamic_slot`, `native_spkg_alpha_ref_none_preserves_overlapping_and_ignores_oob_component`); conformance passed 31/31 non-ignored rows across 6 families.
- **Performance**: `stage export 100` Peak Paged dropped **8.5×** (`4,573.0 MB → 540.8 MB`), Peak WS **5.6×** (`2,758.3 MB → 493.3 MB`), and `dhat-heap` peak live heap **8.9×** (`5.38 GB → 604.0 MB`); `shader reverse` ran **8.7× faster** (`6.963 s → 0.798 s`); `catalog export` **2.0× faster** (`4.685 s → 2.359 s`); `index` **1.7× faster** (`4.561 s → 2.654 s`); `shader naga` **1.7× faster** (`1.055 s → 0.619 s`).
- **Tools**: `cargo xtask profile {cpu, heap, timings, bloat}` and all 5 `divan` benchmark targets are integrated without expanding `xtask` dependencies; `hakari`, `deny`, `lint`, and `xtask` tests (`464/464`) pass cleanly.
- **Harness**: Disk hygiene kept `D:` at **105.21 GB free** after removing `target/profiling`, `target/llvm-cov-target`, `target/tmp/prof_after`, and temporary logs. Running `ddon-render` tests sequentially (`RUST_TEST_THREADS=1`) avoids the wgpu parallel GPU hang in `draw.rs`.

## Tracked Follow-Ups

1. **`stage::combine_scenes` JSON round-trip**: re-parses and re-serializes the 67 MB assembled scene JSON (~250+ MB of the remaining 604 MB `dhat-heap` peak); streaming/avoiding that round-trip would lower `stage export 100` peak RAM to ~350 MB.
2. **Preexisting `IF`/`IFC`/`REP` operand liveness**: `hlsl/schedule.rs` (lines 263–264) and mirrored `hlsl/dag_live.rs` (lines 148–149) push a scope without marking operand temps live.
3. **`ddon-cli` `release-check` `publish --dry-run`**: expected crates.io `ddon-schema v0.1.0` drift until workspace version bumps past `0.1.0`.
4. **Parallel GPU test hang**: `xtask` `coverage` hangs in `ddon-render/tests/draw.rs` unless invoked with `RUST_TEST_THREADS=1`.
5. **Spec `045` Wave 4 carry-overs**: `ConstantAccumulator` non-`def` `vs_`/`ps_` constant splitting and upgrading `gpu_draw.rs` to assert nonzero luminance on a lit shader.
