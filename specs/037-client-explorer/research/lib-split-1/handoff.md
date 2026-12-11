State: cut short: `cargo xtask check` was not run, because D: fell to 49 GB free (the brief's floor is 60) after the workspace tests and the conformance subset. It was stopped seconds after it started. Also left: the model route (glTF builder, scene assembler, model, motion, camera, collision) with its lazy material and texture lookup, the folder-or-memory sink, and the two model rows. Branch `lib-split-1` in the lane `D:/ddon-client-explorer-wt/model-vertex-1`, tip `4fe64a8`: 5 signed commits on explorer main `ea7754c`, unpushed.

**Summary**
1. **B2195, done.** The documents are in `ddon-schema` behind the feature `document`:
   - The plain document takes its enricher as a type, the trait `Enrich` (with `Named` and `Unnamed` as associated types), and returns `Enriched { named, unnamed }`. `Plain` is the enricher that names nothing.
   - ddon-client's `Enricher` implements `Enrich` behind ddon-client's own `document` feature.
   - `json_schemas::<E>()` takes the `enriched` section's schema from `E::Named`. The 298 committed schemas are unchanged (`cargo xtask schemas --check`: current).
   - The import reads past `enriched` (`IgnoredAny`), so the enriched route stays on the library side.
2. **B2152, in part.** `ddon-export` is a new crate between the client crates and `ddon-cli`, with additive features and none on by default:
   - `document`: the enriched route, the old `ddon_cli::document` API. The CLI re-exports it as `document`.
   - `sound`: `decode` and `decode_stream`, plus:
     - `WaveBlocks`, a block-wise PCM decoder over a `Read`: ADPCM one block at a time, PCM16 4096 frames at a time;
     - `StreamBlocks`, Ogg Vorbis one packet at a time over a `Read`, through `ReadOnlySource`;
     - `SngwReader`, the `.sngw` transform as a streaming reader, which reuses `sound_source_ogg::decode` with the key turned.
   - `texture`:
     - `Pixels`, whose `images` and `images_as` give RGBA per mip and per layer (a cube map's faces are its 6 layers);
     - `MtFormat`, `Transform`, `Fidelity`, `import`, `to_dds`, `to_png`, `PixelHash`;
     - `decode_png`, the codec for ddon-render's `Input.decode`, and `encode_png`.
   - `font`:
     - the BMFont `export` and `import`, and the browser font's;
     - `pages(font, textures, layout)`, which gives `FontPage { texture, image: RgbaImage, glyphs: Vec<Glyph { code, x, y, width, height }> }`;
     - `page_textures` and `sidecar_class` for the CLI.
3. **What stays in the CLI:** argument parsing, file placement, the pixel-hash sidecar files and WAV and FLAC encoding.
   - clap's `ValueEnum` left the library types. The CLI parses `--to` (the text form) and `--coverage` through `PossibleValuesParser` with the same values and help.
   - ddon-cli no longer depends on symphonia, image_dds, texpresso, encoding_rs or bmfont_rs (bmfont_rs stays a dev-dependency of its tests).
   - The workspace's `ddsfile` entry is gone: it was unused, since image_dds brings its own.
4. **The rules and their rows** are in `xtask/tests/architecture.rs`, `xtask/architecture/{crates,externals}.tsv` and `xtask/public-api/ddon-export.txt`:
   - `ddon-export pure ddon-client ddon-client-api -`, and ddon-cli may depend on ddon-export.
   - `the_export_reads_the_client_through_its_ports_never_the_folder`: planted edges `ddon-export -> ddon-client-fs` and `-> ddon-cli` fail `ALLOWED_EDGES`; edges to ddon-client and ddon-client-api pass.
   - `the_export_touches_no_file_system_environment_or_process`: planted `std::fs`, `std::env::var` and `std::process::Command` each fail `PURE_SOURCES`.
   - `FS_LIBRARY` has a planted `std::fs::write` in ddon-export, which fails.
   - `PATHLESS` now holds ddon-export: its public API names no `Path`.
   - externals:
     - serde-saphyr may now be in ddon-schema, since the document needs it;
     - symphonia-*, image_dds, texpresso and bmfont_rs moved to ddon-export;
     - image is allowed in ddon-cli, ddon-export and xtask.
   - The public-API snapshots are taken with `--all-features` (`xtask/src/main.rs`); `public_api::CRATES` lists 7.

## The rows (`crates/ddon-export/tests/`)

| Row | File | Cases |
|---|---|---|
| A document imports as the file it was exported from | `document.rs` | JSON and YAML, plain and enriched; a plain export equals the enriched route without an enricher; the schema holds `enriched` and `Named` |
| A wave's blocks add up to the whole decode | `sound.rs` | ADPCM whole blocks, a shorter last block, one block, no data; PCM16 over a block, no data; a bad last block ends the blocks with the whole decode's error |
| A decode cut short by `take(n)` reads only the blocks it took | `sound.rs` | none (0 bytes read), one block (36 bytes), three (108), all and past the end (191); bytes counted by a counting reader |
| A `.sngw` file reads as its Ogg stream | `sound.rs` | pages and the pattern alone, read 3 bytes at a time so a read starts at each key byte; a file shorter than its key fails `UnexpectedEof` |
| Each layer of a mip decodes to RGBA | `texture.rs` | mip 0 and mip 1, two layers, a cube map's 6 faces, a mip past the levels |
| A PNG decodes to the pixels it was encoded from | `texture.rs` | the same `PixelHash` and size |
| Each font page decodes to RGBA with its glyphs | `font.rs` | glyphs on both pages, a page with none; pages short of the font's count are refused |

Not done: a model exported from an `.arc` through `MemorySource` into a memory sink, and the lazy material lookup counted in bytes. Both wait for the model route.

## Gates

| Gate | Result | Seconds |
|---|---|---|
| Workspace tests, `cargo test --workspace --offline -q`, `DDON_CLIENT_DIR` unset | 194 suites ok, none failed | 995 (cold dev build, on a loaded machine) |
| `cargo xtask conformance stage stage_deps model archive`, `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC` | 21 pass, 4 milestone rows ignored | 226 (build included) |
| `cargo xtask schemas --check` | 298 files current | 105 (build included) |
| clippy `-D warnings`, `--all-targets --all-features`, on ddon-export, ddon-schema, ddon-client, ddon-cli and xtask | clean | |
| `cargo xtask check` | **not run**: stopped at once when D: was at 49 GB free | |
| The tip holds main: `git merge-tree --write-tree main HEAD` | `3750b6a3…`, the tip's own tree | |

Each feature alone builds (`cargo check -p ddon-export` with no features, `--features document`, `sound`, `texture`, `font`). cargo-hack is not installed in the lane.

## Byte identity (main `ea7754c` against the branch, release builds)

`exports.sh` (beside this file) runs each CLI over the named samples, all under `D:/DDON_02030004/nativePC`:
- documents: ENRICH-1's subset (`rom/base`, `rom/game_common`, `rom/quest`, `rom/stage/st0100/lot`), plain and `--enrich rom`, and `rom/quest` as YAML;
- textures: `rom/equip_preset_coordinate03` (`--to png` and `--to dds`);
- sounds: `rom/character_edit_select/sound` (`.xsew`) and `sound/stream/sfx/id_start` (`.sngw`) to WAV;
- fonts: `rom/launcher/ui/l_gui_cmn/ui/00_font/ddo_font_jpn.gfd` and the browser font `fontjpn00.bft` with `fontjpn01.bft`;
- `--help` of `export`, `texture`, `sound`, `font export`, `font import` and `mod diff`.

The results:
- `compare.py` (CLIENT-PORTS-1's; output in `compare-all.txt`): 26,595 files on each side, 26,587 byte-identical and 0 only on one side.
- The 8 others are the two document runs' logs and the 6 help texts. Each names its own exe or output folder. With those names made the same (`compare_names.py`, output in `compare-normalised.txt`), all 8 are identical.
- Both document runs exit 1 on ENRICH-1's 4 duplicate-output findings, the same on both sides.

The export times are noise from the machine's load: alternating runs gave YAML 2.8 to 38.9 s and enrich 7.1 to 41.0 s for either exe. The branch's exe is 97.2 MB against main's 91.6 MB. That is not explained yet: it may be the generic document route or the re-exports.

## For the coordinator

- **D:** 49 GB free after the tests and the conformance run: the lane's `target/debug` held 88 GB. After `cargo clean --profile dev` (87.4 GB) and `--profile release` (1.7 GB), D: has **138 GB free**.
  - There was no `target/llvm-cov-target`.
  - The lane keeps `target/xtask` (12 GB) and `target/scratch` (4.1 GB). `target/scratch/lib-split-1` (3.2 GB) holds the exes, `out-base`, `out-new`, the timing outputs and `main-src`, and can go once this handoff is read. `export-main` and `export-branch` are CLIENT-PORTS-1's.
  - `check` needs about 90 GB of build (debug and coverage), so it fits only while D: stays above about 150 GB free.
- **What is left of B2152:**
  - the model route into ddon-export: `gltf_builder`, `scene`, `model`, `motion`, `camera` and `collision`, which share the builder, with `model::Container` used by `gltf_builder`;
  - the lazy lookup: `model/client.rs::export` already looks up the material at the model's path and each texture by path, then always builds `lookup::tree`, the whole dependency tree. The library route should build the tree only on request, and look up through `Resolver::references`;
  - the folder-or-memory sink;
  - the two model rows.
- **Changed signatures for other lanes:**
  - `ddon_cli::document` is now `ddon_export::document`, re-exported at the same path.
  - `TextForm` no longer derives `ValueEnum`, and `TextForm::of(&Path)` is now `TextForm::of_extension(&str)`.
  - `texture::Coverage` no longer derives `ValueEnum`.
  - `ddon_cli::texture` and `ddon_cli::font` re-export the moved items, so the CLI's tests are unchanged.
  - `ddon_schema::document::{export_viewed, Views, Exported}` are generic over `E: Enrich`.
