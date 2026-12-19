---
description: "Task list for Spec 049: Library Adoption & Self-Implemented Code Reduction"
---

# Tasks: Library Adoption & Self-Implemented Code Reduction

**Prerequisites**: `spec.md`, `plan.md`  
**Concurrency Rule**: Strictly **ONE `ddon-implementer` at a time** sequentially per wave, adversarial `ddon-reviewer` (`Model: "inherit"`, Helium) before every wave commit, signed commit + automatic `git push origin main`.

---

## Wave 1: Core & Export Drop-Ins (`US1`)

- [x] T001 [US1] Replace `TempDirGuard` with `tempfile` (`ddon-client-fs`), SHA-256 hex loop with `base16ct` (`ddon-client`), and manual `1 << N` flag constants with `bitflags` (`ddon-schema`, `ddon-client`) (`B3016`)
- [x] T002 [US1] Replace `lewton` + Xiph extradata glue with `symphonia-codec-vorbis` (`0.6.1`, `externals.tsv`/`deny.toml`) and hardcoded 95-glyph table with `font8x8` (`ddon-export`) + `WAVE1-REV-1` review (`B3017`)

## Wave 2: Hashing, `O(1)` LRU Caches, Blocked Bloom Filter & Buffers (`US2`)

- [x] T003 [US2] Replace `BoundedLru` (`ddon-gui`) and `TextureCache::CacheState` (`ddon-export`) with `O(1)` `hashlink`, and switch private `HashMap`/`HashSet` lookups to `rustc-hash` (`FxHashMap`/`FxHashSet`) (`B3018`)
- [x] T004 [US2] Replace unblocked 16 MiB Bloom filter with `fastbloom` (`ddon-client`), and adopt `bytes` (`ddon-export`) and `smallvec` (`ddon-client`) + `WAVE2-REV-1` review (`B3019`)

## Wave 3: Zero-Copy GPU Packing & SIMD Mipmaps (`US3`)

- [x] T005 [US3] Replace manual `.to_le_bytes()` GPU packing across 11 files in `crates/ddon-render/src/` with zero-copy safe `bytemuck::cast_slice` (`B3020`)
- [x] T006 [US3] Replace scalar mipmap/resize code in `ddon-render` and `ddon-export` with SIMD `fast_image_resize` (`externals.tsv`/`deny.toml`) + `WAVE3-REV-1` review (`B3021`)

## Wave 4: GUI CSV/TSV, SIMD Fuzzy Search & BVH Stage Picking (`US4`)

- [x] T007 [US4] Replace hand-rolled CSV/TSV parser/writer with `csv` (`ddon-gui/src/handlers/table_delimited.rs`) and upgrade `palette`/`search`/`pick`/`text_nav` with `memchr::memmem` (`nucleo-matcher` evaluated & dropped in `WAVE4-REV-1` due to upstream non-ASCII/combining-mark bugs) (`B3022`)
- [x] T008 [US4] Replace brute-force ray-triangle stage picking with cached `obvhs` (`0.4.0`, substituting `bvh`, `ddon-gui/src/stage_scene/pick.rs`, `externals.tsv`/`deny.toml`) + `WAVE4-REV-1` review & `WAVE4-FIX-1` (`B3023`)

## Wave 5: Full Gates, Retrospective & Closure (`US5`)

- [x] T009 [US5] Pass unfiltered `hakari`, `deny`, `lint`, `public-api --check`, `xtask`, `doc`, `conformance sound texture shader map_stitch index`, and `RUST_TEST_THREADS=1 cargo xtask check` (`B3024`)
- [x] T010 [US5] Write `research/retrospective.md` with LOC/crate deltas and 5-pillar revalidation across `docs`, `tests`, `performance`, `tools`, and `harness`, close Spec `049`, return `.specify/active-specs.json` to `["045"]`, commit signed & push (`B3025`)

---

## Backlog

- [x] B3016 [high] LIB-CORE-DROPINS (`specs/049-library-adoption-and-code-reduction/tasks.md#wave-1` Wave 1, T001): `tempfile`, `base16ct`, `bitflags`.
- [x] B3017 [high] LIB-AUDIO-FONT (`specs/049-library-adoption-and-code-reduction/tasks.md#wave-1` Wave 1, T002): `symphonia-codec-vorbis` (drops `lewton`) & `font8x8`.
- [x] B3018 [high] LIB-LRU-FXHASH (`specs/049-library-adoption-and-code-reduction/tasks.md#wave-2` Wave 2, T003): `hashlink` `O(1)` LRUs & `rustc-hash`.
- [x] B3019 [high] LIB-BLOOM-BUFS (`specs/049-library-adoption-and-code-reduction/tasks.md#wave-2` Wave 2, T004): `fastbloom`, `bytes`, `smallvec`.
- [x] B3020 [high] LIB-BYTEMUCK (`specs/049-library-adoption-and-code-reduction/tasks.md#wave-3` Wave 3, T005): Safe `bytemuck::cast_slice` in `ddon-render`.
- [x] B3021 [high] LIB-SIMDRESIZE (`specs/049-library-adoption-and-code-reduction/tasks.md#wave-3` Wave 3, T006): SIMD `fast_image_resize` mipmaps/resize.
- [x] B3022 [high] LIB-GUI-CSV-SEARCH (`specs/049-library-adoption-and-code-reduction/tasks.md#wave-4` Wave 4, T007): `csv` & `memchr::memmem` (`nucleo-matcher` dropped after review).
- [x] B3023 [high] LIB-GUI-BVH (`specs/049-library-adoption-and-code-reduction/tasks.md#wave-4` Wave 4, T008): `obvhs` stage click-picking (substitutes `bvh`).
- [x] B3024 [high] LIB-VERIFY-049 (`specs/049-library-adoption-and-code-reduction/tasks.md#wave-5` Wave 5, T009): Unfiltered final gates & conformance.
- [x] B3025 [medium] RETRO-049 (`specs/049-library-adoption-and-code-reduction/tasks.md#wave-5` Wave 5, T010): Retrospective and `docs`/`tests`/`performance`/`tools`/`harness` 5-pillar revalidation.
