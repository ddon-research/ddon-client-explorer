State: done. Branch `lib-split-2` in the lane `D:/ddon-client-explorer-wt/model-vertex-1`, tip `a584d9e`: 2 signed commits on explorer main `df05610`, unpushed. The tip holds main: `git merge-tree --write-tree main HEAD` gives `b41bf9ea…`, the tip's own tree.

**Summary**
1. **The model route is in `ddon-export`** behind the feature `model` (`texture` plus gltf, glam, base64 and serde_json):
   - `gltf_builder`, `gltf_read`, `scene` (with `placed`), `model` (every module but `client` and `lookup`), `motion`, `camera` and `collision`.
   - ddon-cli keeps its commands, arguments, file reading and printing, and re-exports each module at its old path (`pub use ddon_export::model::*;` and so on), so `ddon_cli::model::…`, `ddon_cli::motion::…`, `ddon_cli::camera::…` and `ddon_cli::collision::…` hold.
   - What moved out of the library: clap's `PartArg` and the `--edit` read (`model/edit_read.rs`), `lookup::Client`, `Entry`, the pinned files and loose roots, `report`, and `ImportFiles`.
2. **Lazy lookups:** `ddon_export::model::resolved`.
   - `Lookups { resolver, path, layout, effect }`:
     - `references()`: the model file's own references, one level, through `Resolver::references`;
     - `found(references, edge)` and `materials(references)`: the material file (and the montage) the model's file names;
     - `texture(path)`: one texture, looked up when the export reaches it;
     - `tree(sidecar)`: the whole tree, marked with what the export found.
   - `resolved::export(lookups, model, applied, container, name, Dependencies::Direct | Tree)`. The tree is walked only with `Tree`.
   - The CLI's routes:
     - `npc`, `enemy` and `model export --client` ask for the tree, so their output is unchanged;
     - `render` now asks for `Direct`, so a thumbnail no longer builds the tree.
   - `materials::Applied` is now public, with `Default`.
3. **The sink:** `ddon_export::sink`:
   - `Sink::put(&File { part, name, bytes })`, where `Part` is one of `Document`, `Buffer`, `Image` or `Sidecar`;
   - `MemorySink` holds the files by name;
   - `model::Exported::write_to(name, container, sink)` puts the document, the buffer, the images and the sidecar, in that order.
   - ddon-cli's folder sink (`Beside` in `model.rs`) writes each file beside the document's path, with its `wrote` line, as before. Nothing in ddon-export writes the file system.
4. **The rules:** the architecture tests pass, 68 rows including `PURE_SOURCES`, `PATHLESS` and `ALLOWED_EDGES`, with no new rule needed:
   - `collision::Kind::of(&Path)` became `Kind::of_extension(&str)`;
   - `edit_textures::path_of` takes the archive index;
   - the edit's palettes are read from a `ByteSource` and an archive name (`EditRead`).

   The table changes:
   - `gltf` is allowed in ddon-export (`externals.tsv`, `deny.toml`).
   - deny's wrappers now follow LIB-SPLIT-1's move: image, image_dds, texpresso, the symphonia crates and bmfont_rs to ddon-export, and serde-saphyr to ddon-schema. Before this, `cargo deny check` failed on main with 9 bans.
   - `crates/ddon-schema/src/document.rs`, the document's envelope types, is on the `document-types-through-model` allowlist with its reason. ast-grep found 6 findings there on main.

## The rows (`crates/ddon-export/tests/model.rs`)

The fixture is one archive held in a `MemorySource`. It holds a model, its material file, the texture the material names, and a 64 KiB texture nothing names, whose bytes do not compress.

| Row | Cases |
|---|---|
| A model of an archive in memory exports into a memory sink | a GLB (document, image, sidecar); a glTF with its buffer; the texture's origin is the own archive, record 2; the sidecar in the sink reads back as the export's |
| The lookups read the direct references unless the tree is asked for | `Direct`: the bytes a `Counted` source gives during the export equal the bytes of looking up the model's file, its material file and its texture, and the sidecar has no tree; `Tree`: more bytes, and the tree is in the sidecar |

- The archive builders (`texture`, `material_file` and `archive`) moved from `ddon-cli/tests/resolve.rs` into `ddon-cli/tests/archive_fixture/mod.rs`.
- ddon-export's row reads that file and `model_fixture` through `#[path]`, so neither is copied. TEST-KIT-1 can take both into the test kit.

## Gates

| Gate | Result | Seconds |
|---|---|---|
| Workspace tests, `cargo test --workspace --offline -q`, `DDON_CLIENT_DIR` unset | 195 suites ok, none failed | 442 (cold dev build) |
| `cargo xtask conformance stage stage_deps model archive`, `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC` | 21 pass, 4 milestone rows ignored | 167 (build included) |
| `cargo xtask check` | ok: schemas 0.3, lint 8.3, doc 91.5, deny 2.6, coverage 206.1 (workspace 88.3%, ddon-export 87.6%, ddon-cli 81.3%) | 310 (third run; the first two failed on main's deny bans and ast-grep findings, then took 532 s to the deny step) |
| clippy `-D warnings --all-targets --all-features` on ddon-export and ddon-cli | clean | |
| `cargo xtask public-api` | `ddon-export.txt` taken in (+597 lines, nothing removed) | |

## Byte identity (main `df05610` against the branch, release builds)

`exports.sh` (beside this file) runs each exe over named samples under `D:/DDON_02030004/nativePC`:
- `model export` of `rom/Human/obj/pl/pl000000/model/pl000000_00.mod`: loose with `--effect`; with `--client` as glTF; with `--client --strict-applied` as GLB;
- `enemy export em010100 --client`;
- `motion export`: `em010100_at.lmt` with `--model none`, and `m0000_sp.lmt` on the loose model's document;
- `camera export` of `st0120ev045`'s `camera.lcm`;
- `collision export`: `lb000_00_e00.sbc` (glTF), `lb000_00_h00.sbc` (GLB) and `em010313.col`;
- `stage deps 200 --json` and `stage export 200 --client`;
- the `--help` of each of those exports.

The results:
- `compare.py` (LIB-SPLIT-1's; output in `compare-all.txt`): 3,475 files on each side, 3,458 byte-identical, 0 only on one side.
- The 17 others are the run logs and help texts, which name their own exe and output folder. With those names made the same (`compare_names.py`, output in `compare-normalised.txt`), all 17 are identical.
- Every run exits 0 on both sides (`times-main.txt`, `times-branch.txt`).

The release exe is 97.29 MB on the branch against 97.21 MB on main.

## For the coordinator

- **D:** 139 GB free at the end. `cargo clean --profile dev` (46.0 GB once, then 8.4 GB after `check`) and `--profile release` were run, and `target/llvm-cov-target` was removed. The lane keeps `target/xtask` (15 GB) and `target/scratch/lib-split-2` (the logs, a few MB).
- **Changed signatures for other lanes:**
  - `ddon_cli::collision::Kind::of(&Path)` is now `Kind::of_extension(&str)`.
  - `model::distance` takes `&model::ImportSource` and `motion::distance` takes `&motion::ImportSource`. ddon-cli's `ImportFiles::distance(built)` builds the model's.
  - `model::exported` (ddon-cli) takes a `resolved::Dependencies`.
  - `edit_textures::path_of(Option<&ArchiveIndex>, id)`.
  - `read_edit` takes `EditRead { shown, palettes: &dyn ByteSource, archive: &SourceName, part: EditPart, variants, layout }` and returns `Result<ReadEdit, String>`. ddon-cli's `edit_read::read_with_palettes` reads from a path as before.
  - A model export's sidecar refusal (it never happens) is now an output error rather than a refusal.
  - A bad palette archive's message shows the archive as `FsSource` shows it.
- **Left as it was:**
  - The moved modules keep the `#[expect(missing_docs)]` the CLI had: `model`, `motion`, `camera`, `collision`, `gltf_builder` and `scene`.
  - A texture is looked up by the path its material names (`Resolver::lookup`, which compares an indexed entry with its other holders for the sidecar's `differing`), not through the material file's `references`, so the sidecar keeps that field.
