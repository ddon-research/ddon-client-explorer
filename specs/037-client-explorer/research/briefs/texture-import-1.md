Slots: none.

# Brief: plan-TEXTURE-IMPORT-1: `texture --from dds|png --like <tex>` writes an rTexture (037 B45)

Role: implementer, plan-TEXTURE-IMPORT-1. Time box: 2.5 hours. At 2.25 hours, commit and end with a handoff.

IDA: none.

Usage: the user wants textures in common formats and back for modding (MODEL-SHADER-RESEARCH-1, `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/model-shader-research-1/report.md`). `texture --to dds|png` exists (E5, TEXTURE-1 9bdb14d): 81,927 of 81,927 `.tex` read and written byte for byte. Nothing yet goes the other way.


**Ruling (the coordinator, 2026-12-01):** DDS is the byte-exact route; the PNG import's inverse BCX transforms rest on the inferred transforms (B10), so the PNG route is reported as inferred, never as byte-identical. TEXTURE-IMPORT-1 may run beside CRATES-1: whichever lands second redoes the mechanical rename over its new lines.

## Where you work

The kept explorer worktree `D:/ddon-client-explorer-wt/model-vertex-1`, on a new branch: `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c texture-import-1 main`, with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/model-vertex-1` (warm) for every cargo call. Scratch goes under `C:/ddon-dwarf-reconstructor-rust/target/scratch/texture-import-1/`.

The explorer's `AGENTS.md` is binding, and its gate is `cargo xtask check` plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build). Comments state what the code is now, with no reference to the reconstructor, task ids or provenance. Dev tooling lives in xtask. Tests drive public entries. Never push; never write into the client folders.

CRATES-1 runs beside you in `core-1`. It renames `ddon_schema` to `ddon_client` in every `use` line. Keep your edits inside the CLI's texture module and `texture.rs`'s writer, and add your dependency in its own commit. If CRATES-1 merges first, rebase and rename your new `use` lines the same way.

## Do

1. **Measure first: the DDS route.** `texture --to dds` then `texture --from dds --like <tex>` must give each of the 81,927 `.tex` back byte for byte. The DDS keeps every level as stored; the header fields DDS cannot carry come from `--like`. Count the files per MT format code, and name every failure class. This is the byte-exact route, and it needs no encoder.
2. **The PNG route:**
   - Decode each PNG (one per layer, as `--to png` names them), apply the inverse of the channel transform `--to png` applied (the `Transform` table in `texture/format.rs`), encode to the format `--like` has, and build the mips the `--like` texture has.
   - Encoder: a maintained crate. image_dds 0.7's `encode` feature (intel_tex_2, BC1-BC7) is the first candidate. Check its licence with `cargo deny`, and check that the CI's `x86_64-pc-windows-gnu` build job still links. texpresso (pure Rust, BC1-BC5) is the fallback for the formats it covers.
   - Name the crate, its version and its licence in the commit.
3. **Tolerance:** for each format, measure the error of PNG to tex to PNG on a sample. Name the sample: every format, and at least 50 files each where the client has them. Set the tolerance per format from that measurement, and a test holds it.
   - GRAYSCALE's transform keeps only green, so its inverse writes the grey into every channel.
   - The BCX transforms are inferred, not cited (B10). Their inverse is "the inverse of what export applies", and a comment says nothing more than that.
4. **Refusals** (one rstest table):
   - a PNG whose size differs from `--like`;
   - a layer count or cube that does not match;
   - a DDS whose DXGI format is not the one `--like`'s MT format stores;
   - a format with no encoder, by name.
5. **Conformance:** the DDS route over every PC `.tex`, as one count line.

## Files

`crates/ddon-cli/src/texture.rs`, `crates/ddon-cli/src/texture/format.rs`, a new `crates/ddon-cli/src/texture/import.rs`, `crates/ddon-cli/tests/textures.rs`, `crates/ddon-cli/tests/conformance/texture.rs`, the root and ddon-cli `Cargo.toml`, `Cargo.lock`, `deny.toml` if a licence needs adding, and the README's `texture` row. The domain's `texture.rs` changes only if it lacks a constructor the CLI needs.

## Done

The DDS route gives 81,927 of 81,927 byte for byte, or every failure class named. The PNG route meets its tolerance per format, with the measured errors. `cargo xtask check` is green, and the handoff is written. Hand back the tip; the coordinator reviews and merges.
