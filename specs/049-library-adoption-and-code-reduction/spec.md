# Feature Specification: Library Adoption & Self-Implemented Code Reduction

**Feature Branch**: `main`

**Created**: 2026-12-19

**Status**: Active

**Input**: Replace hand-rolled algorithms, codecs, parsers, data structures, and utility boilerplate across all workspace crates with maintained, high-performance, MIT-compatible Rust crates (`MSRV <= 1.89`, `unsafe_code = "forbid"`), reducing self-implemented code surface while keeping zero breaking public API changes and full byte-for-byte conformance parity.

**Prerequisites**: Spec `048` closed (`d6298a25`), pushed to `origin/main`; `D:` clean (**105.2 GB free**).

## User Scenarios & Testing *(mandatory)*

### User Story 1 — Core & Export Drop-Ins (`Wave 1`, Priority: P1)

As a maintainer, I want `ddon-client-fs`'s `TempDirGuard` replaced with `tempfile`, `ddon-client`'s SHA-256 hex loop replaced with `base16ct`, `ddon-export`'s unmaintained `lewton` + Xiph extradata glue replaced with `symphonia-codec-vorbis` (`0.6.1`), `map_stitch`'s hardcoded 95-glyph table replaced with `font8x8`, and manual `1 << N` flag constants replaced with `bitflags`.

### User Story 2 — Hashing, `O(1)` LRU Caches, Blocked Bloom Filter & Buffers (`Wave 2`, Priority: P1)

As a maintainer and user, I want `ddon-gui::BoundedLru` and `ddon-export::TextureCache` backed by `O(1)` `hashlink`, private lookup `HashMap`/`HashSet`s switched to `rustc-hash` (`FxHashMap`/`FxHashSet`), `shader_enum`'s unblocked 16 MiB Bloom filter replaced with cache-line-blocked `fastbloom`, and internal `Arc<Vec<u8>>`/stack-buffer boilerplate simplified with `bytes` and `smallvec`.

### User Story 3 — Zero-Copy GPU Packing & SIMD Mipmaps (`Wave 3`, Priority: P1)

As a 3D viewer user and maintainer, I want `ddon-render`'s manual `.to_le_bytes()` serialization loops across 11 files replaced with zero-copy safe `bytemuck::cast_slice`, and scalar mipmap/resize code in `ddon-render` and `ddon-export` replaced with SIMD `fast_image_resize`.

### User Story 4 — GUI CSV/TSV, SIMD Fuzzy Search & BVH Stage Picking (`Wave 4`, Priority: P1)

As a GUI user, I want `ddon-gui`'s hand-rolled CSV/TSV parser/writer replaced with `csv`, command palette/search/text-nav upgraded to `nucleo-matcher` and `memchr::memmem`, and brute-force ray-triangle stage picking replaced with a cached `bvh`.

### User Story 5 — Full Gates, Retrospective & Closure (`Wave 5`, Priority: P1)

As a maintainer, I want unfiltered workspace gates, `public-api --check`, conformance parity across `sound texture shader map_stitch index`, and a 5-pillar retrospective before resuming Spec `045` Wave 4.

## Requirements *(mandatory)*

- **FR-001**: Every new/exposed dependency MUST pass `cargo xtask deny` (MIT-compatible licenses, no unmaintained/yanked crates), match resolved `Cargo.lock` floors (loose caret), and satisfy `MSRV 1.89`.
- **FR-002**: `ddon-render-api` MUST remain 0-dep `std`-only; `ddon-render` MUST remain `serde`-free and `workspace-hack`-free.
- **FR-003**: No `unsafe` code and no `#[derive(Pod)]` in workspace crates (`unsafe_code = "forbid"`).
- **FR-004**: `xtask/architecture/externals.tsv` and `deny.toml` `[bans] deny` MUST stay synchronized for heavy crates (`symphonia-codec-vorbis`, `fast_image_resize`, `bvh`; `lewton` removed).
- **FR-005**: Zero breaking public API changes (`cargo xtask public-api --check`) and full byte-for-byte/behavioral conformance parity.

## Success Criteria *(mandatory)*

- **SC-001**: All 14 Tier 1 + Tier 2 replacements landed across Waves 1–4 with adversarial review sign-off before each commit.
- **SC-002**: Unfiltered `hakari`, `deny`, `lint`, `public-api --check`, `xtask`, `doc`, `conformance sound texture shader map_stitch index`, and `RUST_TEST_THREADS=1 cargo xtask check` all pass.
- **SC-003**: Net LOC reduction, crate delta, review catches, and 5-pillar revalidation recorded in `research/retrospective.md`.
- **SC-004**: All landed commits ED25519-signed and pushed to `origin/main`.
