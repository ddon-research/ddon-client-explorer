State: cut short: the format rows that still sit in ddon-cli's conformance (families mixed with `run`, archive and export rows) and ddon-cli's non-conformance tests that call library modules; see "Left". Branch `test-kit-1` in the lane `D:/ddon-client-explorer-wt/model-vertex-1`, tip `c3578c9`: 1 signed commit on explorer main `715a939`, unpushed. The tip holds main: `git merge-tree --write-tree main HEAD` gives `161d0295…`, the tip's own tree.

**Summary**
1. **The kit: `crates/ddon-client-test`** (layer `test-kit`, `publish = false`, a dev-dependency of ddon-schema, ddon-client-api, ddon-client, ddon-client-fs, ddon-export and ddon-cli):
   - `round_trip`: `round_trip`, `word`, `set_word`, `row`, `with_version` (was `ddon-client/tests/support`).
   - `fixture::{archive, model, collision}` and, behind the feature `model`, `fixture::{colour, model_import}` (the four `*_fixture` modules of the cut plus `archive_fixture`). `fixture::archive` gains `ArchiveEntry { path, class, bytes }` and `archive_of`.
   - `client::SyntheticClient`: `new(build)`, `pc(number)`, `.archive(name, &[ArchiveEntry])` (through the library's ARC writer), `.loose(path, bytes)`, `source()` (a `MemorySource`), `version_list()`, `native()`, `install_files()` (paths under the install folder: `nativePC/rom/…`, `nativePC/…`, `dlinfo/versionlist`).
   - `count::Counted` with `Tally { reads, bytes }`: `bytes_read()`, `tally(name)`, `tallies()`. It is ddon-client-api's `Counted`, moved (only tests used it) and widened to count per file. The model rows of ddon-export, `archive_index.rs` and the archive conformance row use it, so there is one counter.
   - `source::{Check, check, Held, Failed, sample}`: the byte-source conformance suite, 8 checks (names, whole, stamp, range, past the end, stream in chunks, stream cut short, missing).
   - `conformance`: `FamilyInfo`, `PC`, `rom`, `walked`, `WALKED`, `format_of`, `widths_differ`, `cross`, `shown`, `archive_names`, `Stripped`, `every_file_writes_back_stripped`, `has_extension`, `listed`, `read`, and `rayon` re-exported for the rows of a pure crate.
2. **Moved down:** `ddon_client_fs::walk` (was `ddon_cli::verify::walk`, which re-exports it).
3. **The rows moved:** `crates/ddon-schema/tests/conformance` holds 11 families (tbl2, xfs, effect, enemy, item, model, montage_color, parts, tables, text, vertex) and the whole folder's crossing and version-status milestone row, 32 rows. Every family's `FAMILY` (what it adds to the whole folder's checks) lives there; edit, framed, gui, motion, shader, sound, stage and texture have a module holding only it, as their rows stay in ddon-cli. ddon-cli's conformance keeps 143 rows: the unread-classes row, the JSON and YAML milestone row and 21 families.
4. **The runner:** `xtask conformance` finds the suites from `cargo metadata`: every crate with `tests/conformance/main.rs` (`check::conformance_packages`), then lists and runs them in one `cargo test -p ddon-cli -p ddon-schema --test conformance` call. A family filter selects its module in each crate that has it. New rows in `xtask/tests/check.rs`: none, one and many suites.
5. **The `ByteSource` suite:** `crates/ddon-client-test/tests/source.rs`: the 8 checks over `MemorySource`, `FsSource` on a scratch folder, `Counted` and a boxed source (32 rows), a source that differs failing the check (3), the counts per file (4), the synthetic client (2).

## The test count (`list.py`; `compare.py`'s output in `compare.txt`)

| Crate | main `715a939` | branch |
|---|---|---|
| ddon-cli | 948 | 916 |
| ddon-schema | 6 | 38 |
| ddon-client-test | 0 | 41 |
| xtask | 320 | 323 |
| the others | 3,145 | 3,145 |
| total | 4,419 | 4,463 |

None gone; 32 moved from ddon-cli to ddon-schema; 44 new (the kit's 41, xtask's 3). The conformance targets list 175 tests together, as main's one did.

## Gates

| Gate | Result | Seconds |
|---|---|---|
| Workspace tests, `cargo test --workspace --locked --offline -q`, `DDON_CLIENT_DIR` unset | 199 suites ok, none failed | 96 (built by the count's build before it: 251) |
| `cargo xtask conformance stage stage_deps model archive`, `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC` | 21 pass (18 in ddon-cli, 3 in ddon-schema), 4 milestone rows wait: as on main | 222 (build included) |
| `cargo xtask check` | ok: schemas 0.5, lint 8.8, doc 256.7 (public-api snapshots included), deny 2.3, coverage 554.6 (workspace 88.4%, ddon-client-test 91.3%, ddon-cli 81.2%, ddon-schema 92.2%) | 823 (cold doc and coverage builds) |
| clippy `-D warnings --workspace --all-features --all-targets` | clean | |
| `cargo xtask public-api` | ddon-client-api and ddon-client lose `Counted`; ddon-client-fs gains `walk` | |

## Left (cut short)

- **ddon-cli's conformance still holds format rows.** The 21 families there mix rows: `run_cli` rows (archive, event, modding, pose, shader, sound, texture), export-route rows through ddon-cli's re-exports of ddon-export (camera, collision, material_blend, model_gltf, motion, motion_relayout, texture_paths, framed, gui, scheduler, material, font_export) and archive rows (edit, stage, dependencies, stage_deps use `ddon_client::container`, `index` or `deps`). The next cut: archive rows to a `ddon-client/tests/conformance`, export rows to `ddon-export/tests/conformance`, both found by the runner as they stand; shader_pick needs `shader::packages` moved with it.
- **ddon-cli's other tests** still call `ddon_cli::model`, `motion`, `camera` and others besides `run`; making them drive `run` alone is CLI-HIDE-1's API cut.
- **AGENTS.md** (explorer) names `crates/ddon-cli/tests/conformance` as where families are; the hook refuses the edit, so it is a proposal in `receipt.toml`.

## For the coordinator

- **Changed public items:** `ddon_client_api::Counted` and `ddon_client::index::Counted` are gone (now `ddon_client_test::count::Counted`); `ddon_client_fs::walk` is new; `xtask::check::conformance_step` and `Selection::of` take the packages, and `CONFORMANCE_PACKAGE` is `CONFORMANCE_TARGET` plus `conformance_packages`.
- **Tables:** `crates.tsv` (the kit's row, the dev-dependency column), `externals.tsv` and `deny.toml`'s wrappers (rayon, gltf and image for the kit). The ast-grep rule `conformance-walk-is-milestone` now covers `crates/*/tests/conformance`; its allowlist is unchanged (the same three files).
- **D:** 139 GB free at the end, after `cargo clean --profile dev` (73.2 GiB) and `--profile release`, and `target/llvm-cov-target` removed. The lane keeps `target/xtask` and `target/scratch/test-kit-1` (logs, a few MB).
