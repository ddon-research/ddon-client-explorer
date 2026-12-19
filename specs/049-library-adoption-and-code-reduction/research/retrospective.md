# Spec 049 Retrospective: Library Adoption & Self-Implemented Code Reduction

**Status**: Closed  
**Branch**: `main`  
**Commits**: Wave 1 `c864614a`, Wave 2 `769c513a`, Wave 3 `189ef9af`, Wave 4 `6f1890f7`, Wave 5 closure (this commit)

## Summary

Spec `049` audited all 15 workspace crates for hand-rolled algorithms, codecs, parsers, data structures, and utility boilerplate, replaced 13 audited categories with maintained, MIT-compatible Rust crates (evaluating and explicitly rejecting `nucleo-matcher` after adversarial review reproduced 3 upstream substring bugs), preserved zero breaking public API changes, and verified full conformance and workspace coverage (`84.9%`).

## Code & Dependency Delta (`d6298a25..6f1890f7`)

- **Production source (`crates/*/src/**`)**: `51 files changed, 945 insertions(+), 970 deletions(-)` (**−25 net LOC**; Waves 1–3 deleted ~300+ lines of hand-rolled codecs, parsers, flags, and GPU byte-packing loops, while Wave 4 added Unicode-safe `memchr` offset folding and lazy `obvhs` BVH caching with an axis-aligned fallback).
- **Tests (`crates/*/tests/**`)**: `6 files changed, 160 insertions(+), 3 deletions(-)` (**+157 net LOC**, adding targeted regression coverage for all `WAVE4-REV-1` findings).
- **Total code + config (`crates/`, `Cargo.toml`, `deny.toml`, `xtask/`, `.config/`)**: `67 files changed, 1,164 insertions(+), 984 deletions(-)`.
- **Crates newly exposed from existing `Cargo.lock`**: `bytemuck 1.25.2`, `rustc-hash 2.1.4`, `memchr 2.8.3`, `bytes 1.12.2`, `smallvec 1.16.6`, `bitflags 2.13.2`, `csv 1.4.0` (wired into `ddon-gui`), `tempfile 3.27.0` (promoted in `ddon-client-fs`), `base16ct 1.0.0` (wired into `ddon-client`).
- **Crates added / replaced**:
  - Added: `symphonia-codec-vorbis 0.6.1` (`MPL-2.0`, scoped to `ddon-export`), `font8x8 0.3.1` (`MIT`, 0-dep `no_std`, optional on `gui`), `hashlink 0.12.3` (`MIT OR Apache-2.0`), `fastbloom 0.17.0` (`MIT OR Apache-2.0`, `default-features = false, features = ["std"]`), `fast_image_resize 6.2.0` (`MIT OR Apache-2.0`, `only_u8x4`, scoped to `ddon-export`/`ddon-render`), `obvhs 0.4.0` (`MIT OR Apache-2.0`, `default-features = false`, `rayon` OFF, scoped to `ddon-gui`, substituting `bvh`).
  - Removed: **`lewton 0.10.2`** (unmaintained since 2020, replaced by `symphonia-codec-vorbis`).
  - Evaluated & dropped before commit: **`nucleo-matcher 0.3.1`** (upstream bugs dropped Japanese/non-ASCII 2+-char suffixes, numeric-prefix ASCII needles, and combining marks).
  - Substituted before edit: **`bvh 0.13.0`** (required `nalgebra 0.35` + `rayon` + `wide` and Rust 1.90) and **`bvh-arena 1.4.0`** (no ray traversal API) → **`obvhs 0.4.0`** (native `glam 0.34.3`, iterative PLOC/SAH `Bvh2` + `ray_traverse`).
- **MSRV note**: During Wave 4 execution the user confirmed `MSRV 1.89` is no longer a constraint going forward (latest stable Rust is `1.100+`). `obvhs 0.4.0` remains preferred regardless of MSRV because it matches our existing `glam 0.34.3` with zero `nalgebra` bloat.

## Waves Executed

1. **Wave 1 (`c864614a`) — Core & Export Drop-Ins (`T001`–`T002`)**
   - `tempfile` (`ddon-client-fs/src/fxc.rs`), `base16ct` (`ddon-client/src/server_catalog.rs`), `bitflags` (`ddon-schema/src/shader_package/sm3/replace.rs`, `ddon-client/src/shader_reverse/features_stage.rs`).
   - `symphonia-codec-vorbis 0.6.1` replacing `lewton` + Xiph extradata glue (`ddon-export/src/sound.rs`, `src/sound/blocks.rs`).
   - `font8x8 0.3.1` replacing hardcoded 95-glyph 5×7 table (`ddon-export/src/map_stitch/bitmap_font.rs`).
2. **Wave 2 (`769c513a`) — Hashing, `O(1)` LRUs, Bloom Filter & Buffers (`T003`–`T004`)**
   - `hashlink` `O(1)` `LruCache`/`LinkedHashMap` (`ddon-gui/src/state/lru.rs`, `ddon-export/src/model/textures.rs`).
   - `rustc-hash` (`FxHashMap`/`FxHashSet`) across 15+ private internal lookup files (`ddon-client`, `ddon-schema`, `ddon-export`, `ddon-render`, `ddon-gui`), keeping `BTreeMap` for all public/serialized collections.
   - `fastbloom 0.17.0` replacing hand-rolled 16 MiB 4-probe SplitMix64 Bloom filter (`ddon-client/src/shader_enum/matcher.rs`), seeded with deterministic non-zero `BLOOM_SEED` after `WAVE2-REV-1`.
   - `bytes` (`ddon-export/src/model/textures.rs` internal `Arc<Vec<u8>>` → `Bytes`) and `smallvec` (`ddon-client/src/index/storage.rs` stack-first path normalization).
3. **Wave 3 (`189ef9af`) — Zero-Copy GPU Packing & SIMD Mipmaps (`T005`–`T006`)**
   - Safe zero-copy `bytemuck::bytes_of`/`cast_slice`/`cast` across `ddon-render/src/` (0 `.to_le_bytes()` remaining, 0 `unsafe`, 0 `#[derive(Pod)]`).
   - SIMD `fast_image_resize` (`only_u8x4`) replacing scalar `downsample_rgba` (`ddon-render/src/scene/image.rs`) and `imageops::resize` (`ddon-export/src/texture/import.rs`).
   - Reclaimed **133.21 GB** by wiping `target/debug`, `target/xtask`, and `target/tmp` (`D:` jumped `28.15 GB → 161.36 GB` free).
4. **Wave 4 (`6f1890f7`) — GUI CSV/TSV, SIMD Substring Search & BVH Picking (`T007`–`T008`)**
   - `csv 1.4.0` replacing hand-rolled CSV/lossless-TSV parser & writer (`ddon-gui/src/handlers/table_delimited.rs`, keeping direct `format_lossy_tsv` for lossy badge export).
   - Shared `SubstrFinder`/`SubstrScratch` backed by `memchr::memmem::Finder` across `palette.rs`, `search.rs`, `pick.rs`, and `ux/text_nav.rs` (zero per-keystroke `.to_lowercase()` allocations, exact Unicode/combining-mark parity).
   - Lazy `Weak<Scene>`-keyed `obvhs::bvh2::Bvh2` cache for 3D stage click-picking (`ddon-gui/src/stage_scene.rs`, `stage_scene/pick.rs`), with linear fallback for axis-aligned rays (`|dir| <= f32::EPSILON`).
5. **Wave 5 (this commit) — Final Gates & Closure (`T009`–`T010`)**
   - All unfiltered gates, `public-api --check`, `doc`, conformance suites, and coverage green.

## Adversarial Review Catches

- **`WAVE1-REV-1` (0 HIGH, 0 MEDIUM, 1 LOW)**: `symphonia-codec-vorbis` remaps 6-channel Vorbis into SMPTE/WAVE order (`FL, FR, FC, LFE, RL, RR`) rather than `lewton`'s raw Vorbis order (`FL, FC, FR, RL, RR, LFE`) and rejects >8-ch streams. SMPTE/WAVE ordering is standards-compliant for WAV/FLAC export and self-consistent with `import_stream`.
- **`WAVE2-REV-1` (0 HIGH, 0 MEDIUM, 2 LOW — fixed)**: `fastbloom` with unseeded `FxBuildHasher` mapped `crc0 == 0` to `[0, 0, 0, 0]` and degraded probe 0 on 32-bit targets. Fixed by switching to `BloomFilter::with_num_bits(BLOOM_BITS).seed(&BLOOM_SEED).hashes(BLOOM_HASHES)`.
- **`WAVE3-REV-1`**: **`CLEAN`** (0 reproduced defects; all 20 `bytemuck` sites and `fast_image_resize` edge cases verified).
- **`WAVE4-REV-1` → `WAVE4-FIX-1` (2 HIGH, 2 MEDIUM, 2 LOW — all 6 fixed + 20 regression tests)**:
  - Dropped `nucleo-matcher 0.3.1` completely after reproducing 3 upstream bugs: 2+-char non-ASCII suffix drops, 2+-non-letter-prefix ASCII needle drops, and combining-mark dropping / simple-only case folding.
  - Added `intersect_linear` fallback in `stage_scene/pick.rs` for axis-aligned rays where `obvhs::Ray::safe_inverse` clamps `±1/f32::EPSILON`.
  - Handled lossy TSV 0-col header / 1-col empty row directly (`"\n"`, not `"\"\"\n"`).
  - Rejected Unicode match starts inside expanded lowercase chars (`find_text_matches("İ", "\u{307}") == []`).

## Final Wave 5 Gate & Coverage Results

- `cargo hakari verify` & `cargo hakari manage-deps --dry-run`: **PASS**
- `cargo xtask deny`: **PASS** (`advisories ok, bans ok, licenses ok, sources ok`)
- `cargo xtask lint`: **PASS** (`fmt`, `clippy -D warnings`, 16/16 ast-grep tests, scan allowlists unchanged, 800-line pin ok)
- `cargo xtask public-api --check`: **PASS** (0 breaking changes across all 10 snapshots)
- `cargo test --locked -q -p xtask`: **PASS** (`108 + 356 = 464/464`)
- `cargo xtask doc`: **PASS**
- `cargo xtask conformance sound sound_import texture shader map index` (`DDON_CLIENT_DIR=D:\DDON_02030004\nativePC`): **PASS** (`34/34` non-ignored rows: `32` in `ddon-cli`, `2` in `ddon-export`, `270.6 s`)
- `RUST_TEST_THREADS=1 cargo xtask check`: **PASS** (coverage step `556.8 s`; `target/llvm-cov-target` and `target/doc` deleted immediately after)
  - `workspace`: **84.9%** (`122,338 / 144,122` lines)
  - `ddon-cli`: 81.2% (`8,923 / 10,991`)
  - `ddon-client`: 86.3% (`11,693 / 13,553`)
  - `ddon-client-api`: 98.3% (`113 / 115`)
  - `ddon-client-fs`: 87.6% (`1,311 / 1,496`)
  - `ddon-client-test`: 88.9% (`3,306 / 3,718`)
  - `ddon-deflate`: 90.4% (`660 / 730`)
  - `ddon-export`: 83.0% (`23,943 / 28,833`)
  - `ddon-gui`: 82.5% (`31,483 / 38,165`)
  - `ddon-render`: 86.4% (`7,365 / 8,526`)
  - `ddon-render-api`: 94.8% (`201 / 212`)
  - `ddon-schema`: 88.2% (`31,672 / 35,903`)
  - `ddon-schema-api`: 91.0% (`1,169 / 1,284`)
  - `ddon-schema-derive`: 83.7% (`499 / 596`)

## 5-Pillar Revalidation

- **Docs**: `cargo xtask doc` passes cleanly with `-D warnings`; `xtask/public-api/*.txt` snapshots match with 0 breaking changes.
- **Tests**: Workspace coverage `84.9%` (`122,338 / 144,122` lines), +157 LOC of targeted regression tests across 5 GUI test modules covering every `WAVE4-REV-1` case, and `34/34` conformance rows green.
- **Performance**: Replaced `O(N)` `TextureCache` touch and `O(log n)` `BoundedLru` with `O(1)` `hashlink`, switched 15+ private maps to `rustc-hash`, eliminated `.to_le_bytes()` GPU packing copies via `bytemuck`, adopted SIMD `fast_image_resize` and `memchr::memmem`, and replaced brute-force stage click-picking with cached `obvhs::bvh2::Bvh2`.
- **Tools**: `hakari`, `deny`, `lint`, `externals.tsv`, and `xtask` (`464/464`) all pass cleanly; `ddon-render-api` remains 0-dep `std`-only and `ddon-render` remains `serde`-free (direct) and `workspace-hack`-free.
- **Harness**: Disk hygiene reclaimed **133.21 GB** mid-spec and wiped `target/llvm-cov-target`/`target/doc`/logs after Wave 5, leaving `D:` at **116.38 GB free**.
