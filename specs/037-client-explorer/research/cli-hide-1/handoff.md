State: done. Branch `cli-hide-1` in the lane `D:/ddon-client-explorer-wt/model-vertex-1`, 3 signed commits on explorer main `b2171b5` (b0b1269 the surface and the library-only tests, 8a93587 the conformance rows, 227211e deny's `which` wrapper), unpushed. The tip 227211e holds main: `git merge-tree --write-tree main HEAD` gives 8943e2e6…, the tip's own tree.

**Summary**
1. **`ddon-cli`'s public API is `run`, `Context` and `Failure`** (`xtask/public-api/ddon-cli.txt`, ddon-cli now in `public_api::CRATES`): every module is private, the re-exports of ddon-export are gone, `lib.rs`'s `#[cfg(test)]` module is `tests/run.rs` (its file left `no-test-module-in-src`'s allowlist).
2. **xtask no longer depends on ddon-cli**: it takes `ddon_export::document::json_schemas`, `ddon_export::mod_manifest::manifest_schema`, `ddon_client::catalog::select` and `ddon_client_fs::verify::Files` (`crates.tsv`'s xtask row: ddon-client, ddon-client-fs, ddon-export).
3. **Tests moved, none lost** (`list.py`, `compare.py`, `compare.txt`, `counts.txt`):

| Crate | main `b2171b5` | branch |
|---|---|---|
| ddon-cli | 916 | 619 |
| ddon-client | 2,885 | 2,903 |
| ddon-client-fs | 42 | 96 |
| ddon-export | 35 | 260 |
| the others | 585 | 585 |
| total | 4,463 | 4,463 |

   None gone, none new. ddon-cli -> ddon-export: the export API's test files (camera, enrich, material_view, model_blender, model_edit, model_enemy_colours, model_import, model_import_bounds, model_skin, models, motion, texture_lookup; 189) and the conformance rows below (36); ddon-cli -> ddon-client-fs: verify_entries, verify_levels, verify_unread (53) and the unread-classes row (1); ddon-cli -> ddon-client: conformance edit and stage (18). The 29 lib tests are `tests/run.rs`.
4. **Conformance** (175 tests before and after): ddon-export's suite holds camera, collision, font_export, framed, gui, material_blend, model_gltf, motion, motion_relayout, scheduler, texture_paths and the JSON and YAML milestone row (36; the target needs the features document, font and model, which the runner's one `cargo test -p … --test conformance` call unifies through ddon-cli); ddon-client's holds edit and stage (18); ddon-client-fs's the classes with files and no reader with `unread.txt` (1); ddon-cli's keeps archive, modding, event, pose, shader, shader_pick, sound, texture, dependencies, stage_deps and material (88); ddon-schema's is unchanged (32).
5. **The kit** gains `fixture::{camera_lists, motion_lists, motion_gltf}` (the list builders ddon-cli's mod_check and ddon-export's rows share), `scene` (the exported documents' read-back check, shared by ddon-export's model_gltf rows and ddon-cli's dependency rows), `conformance::dti_id` and a `ddon_client_fs` re-export for the pure crates' rows (as `rayon` is). Dependencies: crc 3 (MIT OR Apache-2.0) and glam 0.34 (MIT OR Apache-2.0) in the kit, both already in the workspace.

## Old -> new (for the GUI lanes)

| Old (ddon-cli) | New |
|---|---|
| `verify::{Files, Report, ClassReport, Level, Lead, UnreadExtension, UnreadTally, Entries, EntryCensus, UnreadEntries, report, unread, verify, print}` | `ddon_client_fs::verify::*`; `report` returns `Result<Report, VerifyError>` (new: `Input`, `Container`) |
| `verify::walk` | `ddon_client_fs::walk` |
| `Context::files: verify::Files` | `Context::files: ddon_client_fs::verify::Files` |
| `modding::{ModManifest, ModFile, manifest_schema}` | `ddon_export::mod_manifest::*` (feature `document`) |
| `fields::select` | `ddon_client::catalog::select` (`ddon_schema::catalog`), refusing with `UnknownClass` |
| `fields::{PerLayout, Source, Field, ClassFields, class_fields}`, `modding::{CheckArgs, DiffArgs}` | private: the `fields` and `mod` commands' own |
| `model::*`, `motion::*`, `camera::*`, `collision::*` | `ddon_export::{model, motion, camera, collision}::*` |
| `document` | `ddon_export::document` |
| `font::{Exported, FontError, Imported, …, browser, export, import, …}` | `ddon_export::font::*` |
| `texture::{ConvertError, Coverage, …, to_dds, to_png}` | `ddon_export::texture::*` |

## Gates (the lane; `DDON_CLIENT_DIR` unset unless named)

| Gate | Result | Seconds |
|---|---|---|
| clippy `--workspace --all-features --all-targets` at the workspace's lints | clean | |
| Workspace tests, `cargo test --workspace --locked --offline -q` | every suite ok, none failed | 72 warm |
| `cargo xtask conformance stage stage_deps model archive`, `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC` | 21 of 175 run, 21 pass (4 ddon-cli, 14 ddon-client, 3 ddon-schema), 4 milestone rows wait: as on main | 265 (build included) |
| `cargo xtask check` | ok: schemas 0.9, lint 118.9, doc 723.4 (public-api snapshots included), deny 5.9, coverage 314.9 (workspace 88.0%, ddon-cli 80.1%, ddon-client-fs 93.9%, ddon-export 87.5%, ddon-client-test 80.6%, ddon-client 83.6%) | 1,164 (cold doc and coverage builds) |

- **D:** 23 GB free at the coordinator's call: the check stopped, `llvm-cov-target` removed, `cargo clean --profile release` (0 files) and `--profile dev` (109.2 GiB) gave 137 GB; the one check ran cold from there. At the end: 137 GB free after `cargo clean --profile dev` (9.1 GiB) and `--profile release` (0 files) and `target/llvm-cov-target` removed.

## For the coordinator

- **Tables changed:** `crates.tsv` (xtask's row), `deny.toml` (`which` may be ddon-export's, for model_blender's Blender run), `.ast-grep/allow/conformance-walk-is-milestone.txt` (the three files' new paths), `.ast-grep/allow/no-test-module-in-src.txt` (ddon-cli's lib.rs out), the workspace's `ddon-cli` dependency entry (unused now) out.
- **model_blender** runs Blender over a scratch folder from ddon-export's tests: its file carries `#![expect(clippy::disallowed_methods, clippy::disallowed_types)]` with the reason, since the pure crate's `clippy.toml` refuses `std::fs` and `std::process`.
- **Left in ddon-cli's conformance with no `run`:** material (its census lists the native folder's other folders through `std::fs::read_dir` and `walk`), shader_pick (shares `shader::packages` with the shader rows), dependencies (the folder adapter's dependency trees; it now takes `scene` from the kit). They read the folder through the adapter, which the pure crates' suites can reach only through the kit's re-export; a follow-up can move them to ddon-client-fs's suite.
- **AGENTS.md** (explorer) names where the families live; the proposed text is in the receipt.
