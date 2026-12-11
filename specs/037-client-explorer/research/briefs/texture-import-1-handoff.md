Slots: none.

# Brief: plan-TEXTURE-IMPORT-1 (handoff): `texture --from dds|png --like` rebased past CRATES-1, then the font and GUI encoders and the unchanged-page rule (037 B45)

Role: implementer, plan-TEXTURE-IMPORT-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: the first run (brief `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/briefs/texture-import-1.md`) left two commits on branch `texture-import-1`, based on 5112e79, before CRATES-1 (f121e24). GUI-EXPORT-RESEARCH-1 (`research/gui-export-research-1/report.md` §3a and §4 package 3) folded TEXTURE-ENCODE-1 into this package: the font pages and GUI atlases need encoding back, and an unchanged page must keep its original bytes.

## What the branch holds (read the diff, not only this list)

- **fa1972c** `deps: texpresso 2.0` (MIT, pure Rust BC1-BC5; libm 0.2, MIT OR Apache-2.0): `Cargo.toml`, `crates/ddon-cli/Cargo.toml`, `Cargo.lock`.
- **4c6119b** `texture --from dds|png --like`: `crates/ddon-cli/src/texture.rs` (+182), `texture/format.rs` (+149), a new `texture/import.rs` (203), `tests/textures.rs` (+138), `tests/conformance/texture.rs` (+233), `src/lib.rs`, `README.md`.
  - The DDS route keeps every level's blocks; width, height, depth and level count from the DDS, the other header fields, the SH factors and the version from `--like`. The commit claims 81,927 of 81,927 PC textures back byte for byte: re-run it after the rebase; no handoff recorded the run.
  - The PNG route: one PNG per layer at `--like`'s size, the inverse transform (`untransform`), mips by `image`'s triangle filter, then `Encoder::of`: BC1-BC3 (and the BCX formats stored as those blocks) through texpresso, RGBA8/BGRA8/B4G4R4A4/R8/R32_FLOAT by their DXGI layouts; BC5_SNORM and BC7 refused by name.
  - Conformance holds a per-format mean-error table (`PNG_TOLERANCE`, a 50-file sample per format): 0.0 for the uncompressed formats, BC1 0.06, BC1_SRGB 0.01, BC2_SRGB 0.3, BC3_SRGB 0.03, BCX_GRAYSCALE 0.08, BCX_NH 0.04, BCX_NM2 0.03, BCX_YCCA_SRGB 1.6.

## Where you work

The kept worktree `D:/ddon-client-explorer-wt/model-vertex-1` (branch `texture-import-1`, tip 4c6119b), with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/model-vertex-1` (warm) in every cargo call. Scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/texture-import-1/`. The explorer's `AGENTS.md` is binding; the gate is `cargo xtask check` plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build). Never push; never write into the client folders.

## Do

1. **Rebase onto main** (f121e24 or later): `git rebase main` in the worktree. CRATES-1 touched the same files (`Cargo.toml`, `crates/ddon-cli/Cargo.toml`, `src/lib.rs`, `texture.rs`, `texture/format.rs`, `tests/conformance/texture.rs`, `tests/textures.rs`): keep main's renamed lines and your additions. Rename the branch's new `use` lines: `ddon_schema::` becomes `ddon_client::` (six lines: `texture.rs` `use ddon_schema::texture::{Image, Texture}`, `format.rs` `use ddon_schema::texture::{Header, Image}`, `import.rs` `use ddon_schema::Layout` and `use ddon_schema::texture::{Header, Image}`, `tests/conformance/texture.rs` `use ddon_schema::core::{FieldTable, Resource}` and `use ddon_schema::texture::Texture`). `cargo xtask check` green before step 2; keep the dependency commit on its own.
2. **Re-measure what the commit claims:** the DDS route over every PC `.tex` (81,927 expected) and the PNG tolerance table, with the counts per format.
3. **The unchanged-page rule:** `texture --to png` records each PNG's decode hash (a maintained hash crate; the hash of the decoded RGBA, not of the PNG bytes) beside it, in the sidecar `--to png` already writes or a new one, named in the README. `--from png --like <tex>` whose PNGs all decode to their recorded hashes writes `--like`'s bytes unchanged. Check it on every PC `.tex` of the sample and on the 271 font pages and the GUI atlases (`hud00_ID`, `window_ID`, the title pages): N of N byte-identical.
4. **The formats the fonts and GUI need:**
   - BC3_UNORM_SRGB and B8G8R8A8: covered; show them on the GUI atlases.
   - BCX_YCCA_SRGB: the font pages store coverage in luma (Y), with alpha about 1 (measured on `ddo_font_vivi` page 00: alpha min 0.906, mean 0.999998). A PNG whose coverage is in alpha (the BMFont convention FONT-EXPORT will write) maps alpha into luma before the inverse transform; take that as an explicit option (`--coverage alpha`), never a guess from the pixels. Measure the error on the 271 font pages, and set its tolerance from that.
5. **Tests:** rows in the existing rstest tables: an unchanged PNG (hash equal) gives the original bytes; one changed pixel re-encodes; a missing hash re-encodes; `--coverage alpha` on a YCCA page and on a non-YCCA format (refused by name).

## Files

The branch's files only (`crates/ddon-cli/src/texture.rs`, `texture/format.rs`, `texture/import.rs`, `crates/ddon-cli/tests/textures.rs`, `tests/conformance/texture.rs`, `Cargo.toml`s, `Cargo.lock`, `deny.toml` if a licence needs adding, the README's `texture` row).

## Never

- No change outside the worktree; no push; no write into the client folders.
- No claim that the PNG route is byte-identical except through the recorded hash; the BCX transforms are inferred (B10), and the PNG route says so.
- No model call.

## Done

- The rebase on main, `cargo xtask check` green.
- The DDS route N of 81,927 with every failure class named; the PNG tolerances per format with the measured errors; the unchanged-page rule N of N on the font pages and GUI atlases; the YCCA coverage error on the 271 font pages.
- A handoff with the counts and the tip. The coordinator reviews and merges.
