# Implementation Plan: Library Adoption & Self-Implemented Code Reduction

## Summary

Replace 14 audited categories of hand-rolled algorithms, codecs, parsers, data structures, and utility boilerplate across the workspace with maintained, high-performance, MIT-compatible crates across 4 sequential implementation waves and 1 final verification/closure wave. Every wave runs `hakari`, `deny`, `lint`, `xtask` architecture guards, targeted tests/conformance, and an adversarial `ddon-reviewer` before an ED25519-signed commit and push to `origin/main`.

## Technical Context

- **Language / Toolchain**: Rust Edition 2024, MSRV `1.89`, `unsafe_code = "forbid"`, clippy `-D warnings`.
- **Already in `Cargo.lock` (exact floors)**: `bytemuck = "1.25.2"`, `rustc-hash = "2.1.4"`, `memchr = "2.8.3"`, `bytes = "1.12.2"`, `smallvec = "1.16.6"`, `bitflags = "2.13.2"`, `csv = "1.4.0"`, `tempfile = "3.27.0"`, `base16ct = "1.0.0"`.
- **New/swapped crates**: `symphonia-codec-vorbis = "0.6.1"` (replaces `lewton = "0.10.2"`), `font8x8`, `hashlink`, `fastbloom`, `fast_image_resize`, `nucleo-matcher`, `bvh`.
- **Test strategy**: Unit tests per modified crate (`ddon-render -- --test-threads=1`), real-client conformance (`sound`, `texture`, `shader`, `map_stitch`, `index`), `cargo bench --locked --no-run`, and unfiltered `RUST_TEST_THREADS=1 cargo xtask check` in Wave 5.

## Constitution Check

- **Hexagonal Architecture**: Heavy crates (`symphonia-codec-vorbis`, `fast_image_resize`, `bvh`) remain confined to adapter/app crates listed in `xtask/architecture/externals.tsv` and `deny.toml` `[bans] deny`.
- **Boundary Invariants**: `ddon-render-api` stays 0-dep `std`-only; `ddon-render` stays `serde`-free and `workspace-hack`-free.
- **No `unsafe`**: `bytemuck` uses safe `cast_slice` on primitive/array slices only (no `#[derive(Pod)]`).
- **Determinism**: `rustc_hash::FxHashMap`/`FxHashSet` are used strictly for private internal lookups; all public/returned collections remain `BTreeMap` or sorted `Vec`.
- **API Stability**: Zero breaking changes under `cargo xtask public-api --check`.

## Project Structure

- **Wave 1 (`T001`–`T002`)**: `crates/ddon-client-fs/src/fxc.rs`, `crates/ddon-client/src/server_catalog.rs`, `crates/ddon-export/src/sound.rs`, `crates/ddon-export/src/map_stitch/bitmap_font.rs`, `crates/ddon-schema/src/shader_package/sm3/replace.rs`, `crates/ddon-client/src/shader_reverse/features_stage.rs`.
- **Wave 2 (`T003`–`T004`)**: `crates/ddon-gui/src/state/lru.rs`, `crates/ddon-export/src/model/textures.rs`, 15 private `HashMap`/`HashSet` sites across `ddon-{client,schema,export,render,gui}`, `crates/ddon-client/src/shader_enum/matcher.rs`, `crates/ddon-client/src/index/storage.rs`.
- **Wave 3 (`T005`–`T006`)**: 11 GPU byte-packing files in `crates/ddon-render/src/`, `crates/ddon-render/src/scene/image.rs`, `crates/ddon-export/src/texture/import.rs`.
- **Wave 4 (`T007`–`T008`)**: `crates/ddon-gui/src/handlers/table_delimited.rs`, `crates/ddon-gui/src/{palette,search,pick}.rs`, `crates/ddon-gui/src/ux/text_nav.rs`, `crates/ddon-gui/src/stage_scene/pick.rs`.
- **Wave 5 (`T009`–`T010`)**: Full unfiltered workspace gates, `specs/049-library-adoption-and-code-reduction/research/retrospective.md`, and closure.
