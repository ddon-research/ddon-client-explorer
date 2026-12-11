State: cut short: the documents' move into `ddon-schema` behind `document` (Do 5) is not done; everything else in the brief is. Branch `client-ports-1` in the lane `D:/ddon-client-explorer-wt/model-vertex-1`, tip `30d09e0`, 11 signed commits on main `77d73fd`, unpushed.

**Summary**
1. **`ddon-client-api`** (new, pure, depends on `ddon-schema-api` only):
   - `ByteSource`: `read_range`, `stamp`, `names`, and by default `read` (the whole file) and `stream` (a `Box<dyn Read + Send>` that reads in 64 KiB chunks as asked, so `take(n)` reads only the chunks it reaches; dropping it reads no more). `Send + Sync`; a `Box` or an `Arc` of a source is a source.
   - `SourceName::Archive(path under rom)` / `Loose(path under the folder)`, strings with `/`, never `Path`. `Stamp { size, modified }`.
   - `Counted<S>`: a source that counts the bytes its ranges and streams give.
   - `ResourceIndex`: `build()` and `holders(key)`, with the key and holder as associated types.
2. **`ddon-client`** now holds, over the ports: the index (`index`: build, `read_entry`, `open_entry`, which inflates and deciphers a stream as it is read), the cache (`TableCache` read and write; the stamps come from the source), the stage logic, the resolver (`resolve`), and `MemorySource::new(build, files)` (`source`).
   - `ArchiveIndex` carries its `ClientBuild` and implements `ResourceIndex<Key = ResourceKey, Holder = Held>`.
   - The loose files beside `rom` with the extensions `sngw`, `mfx` and `spkg` are in the index (`loose()`, `Held::Loose`).
   - `build_cached` returns `Rescan { added, removed, changed }`; `index --rescan` prints them.
   - `Resolver::references(key, reading)`: one resource's references, one level, each with where `locate` finds it, none read.
3. **`ddon-client-fs`** keeps the folder: `FsSource` (`client`, `archives`, `folder`, `files`), the walk, `stamps`, and the build: `ClientDirs::version_list(read)` gives `Recorded`, `Absent` or `Malformed`; `ClientDirs::build`/`ClientFolder::build(read, given)` give the platform (`nativePS4` or else PC) and the number, refused as `BuildError::Disagrees` when the given number differs from the recorded one.
4. **The CLI:** one global `--client-build`, checked before any command against the context folder's versionlist read through `Context.files.read`; a disagreement is refused as `--client-build 01000000 disagrees with the client folder's dlinfo/versionlist, 02030004`. `export --enrich <rom>` fills `build:` from that folder's versionlist.
5. **The rules** (`xtask/tests/architecture.rs`, `xtask/src/architecture.rs`), each with planted rows:
   - `a_pure_crate_s_public_api_names_no_path_or_path_buf` (`NO_PATH_API`, over `ddon-schema`, `ddon-client`, `ddon-client-api`): 9 planted failing spellings (an argument, a result, inside `Option`, a public method, a trait's method, a trait impl's method, a public field, a variant's field, a public module) and 7 passing ones.
   - `only_ddon_client_fs_among_the_library_crates_touches_the_file_system` (`FS_LIBRARY`, over the pure and adapter crates): 3 planted failing uses and 2 passing.
   - `the_client_api_depends_only_on_the_schema_api`: planted edges to `ddon-schema`, `ddon-client` and `ddon-client-fs` fail `ALLOWED_EDGES`; to `ddon-schema-api` passes.
   - `crates.tsv`: `ddon-client-api pure ddon-schema-api -`, and `ddon-client` may use it. The public-API snapshots are rewritten, `ddon-client-api.txt` new (`public_api::CRATES` lists 6).
   - `.ast-grep/allow/document-types-through-model.txt` (new) names `index/cache.rs`, `resolve.rs` and `resolve/node.rs`: their `Deserialize` types (the postcard cache, a lookup's route and tree) moved under the rule's files and are no resource document.

## The rows

| Row | Where | Cases |
|---|---|---|
| A model's document read straight from an `.arc`, nothing written, bytes counted | `ddon-cli/tests/conformance/archive.rs` `a_model_s_document_reads_straight_from_its_archive` | through `FsSource` and through `MemorySource` (the `.arc` read into memory): `om/om502612.arc`'s first rModel, 91,496 of 2,001,456 bytes read (the table and the entry), a 79,989-byte document, the same both ways |
| A stream of a large entry stops after `take(n)` | `ddon-client/tests/archive_index.rs` `a_streamed_entry_stops_where_its_reader_does` | 1 MiB of noise in an ARCC: whole (reads exactly its stored bytes), 16 bytes and 0 bytes (each at most one 64 KiB chunk read) |
| The versionlist | `ddon-client-fs/tests/client_folder.rs` | `Recorded` (with and without a line end), `Absent`, `Malformed` (7 digits, not digits, empty, unreadable); the build: recorded alone, given alike, given unlike (refused), absent with and without a given number, malformed with and without, the PS4 folder, no folder |
| The flag against the folder | `ddon-cli/tests/client_build.rs` | no flag, agreeing, disagreeing (refused by name), no versionlist, a malformed one, no folder; a flag of other than 8 digits is a usage error |
| The one-level lookup | `ddon-cli/tests/resolve.rs` `the_one_level_lookup_names_each_reference_with_its_route` | a model (its material file in the own archive, the effect file loose in the native source, its montage absent), one texture, one absent, a render target, a material naming itself (one level, no cycle), an unreadable file |
| A rescan | `ddon-client/tests/archive_index.rs` `a_cached_table_is_taken_while_its_archive_s_stamp_holds` | no cache, nothing changed, resized, touched, gone (`removed`), added (`added`); each names its `Rescan` |
| The loose files | `archive_index.rs` `the_loose_files_beside_the_archives_are_indexed` | a sound stream, any case and separator, the effect file, a file not beside |
| The ports | `ddon-client-api/tests/source.rs` | each read through a plain, boxed, shared and counted source; a range streamed in chunks (whole, middle, nothing, past the end); a file shorter than its stamp; the count over ranges and streams |

The index rows moved from `ddon-client-fs/tests/index.rs` to `ddon-client/tests/archive_index.rs` and read a `Counted<MemorySource>` in place of a closure.

## Gates

| Gate | Result | Seconds |
|---|---|---|
| The workspace tests, `cargo test --workspace --locked -q`, `DDON_CLIENT_DIR` unset | all pass | 247 (warm) |
| `cargo xtask conformance stage stage_deps model archive`, `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC` | 21 of 175 pass, 4 milestone rows wait for the run with no filter | 375 (build included, beside a `check`) |
| `cargo xtask check` on `30d09e0` | ok: schemas, lint, doc (rustdoc, doc tests, `public-api --check`), deny, coverage (workspace 88.3%; ddon-client-api 98.7%, ddon-client 83.2%, ddon-client-fs 90.5%, ddon-cli 85.1%) | 652 (lint 13, doc 142, coverage 493) |
| Earlier `check` runs | failed in rustfmt, then clippy (`single_match_else`, `then_some`, a case-sensitive extension, `panic`/`unreachable` in tests, items after the test module), then the document-types rule (the moved files), then rustdoc (a private link), then the index command's rows (the new `loose` line), then coverage (`ddon-client-api` 62.3%, no rows of its own); each fixed | 22, 116, 555, 1,301 |
| Export of ENRICH-1's subset (`rom/base`, `rom/game_common`, `rom/quest`, `rom/stage/st0100/lot`), main `77d73fd` against the branch, release builds | plain: 9,599 files byte-identical. `--enrich D:/DDON_02030004/nativePC/rom`: 128 byte-identical, 9,471 identical but `"build": null,` → `"build": "02030004",`, 0 otherwise. Both exit 1 on ENRICH-1's 4 duplicate-output findings, the same summary | main 4 + 3, branch 8 + 7 |
| The tip holds main: `git merge-tree --write-tree main HEAD` | `ba20ed59…`, the tip's own tree | |

The comparison: `compare.py` beside this file, its output in `compare-plain.txt` and `compare-enrich.txt`.

## Not done: the documents' move (Do 5)

SCHEMA-SPLIT-1's route stands. What the move needs, as read here:
- `TextForm` derives clap's `ValueEnum`: the schema side gets a plain enum and the CLI its `ValueEnum` wrapper.
- `Document.enriched: Option<BTreeMap<String, Named>>` and `Exported.unnamed: Vec<Unnamed>` come from `ddon_client::enrich`: the plain document takes the view as a type parameter or a `serde_json::Value`, and `export_viewed` stays in the CLI over it.
- `DocumentError::Schema` wraps `ddon_client::Error`, which is `ddon_schema_api::Error`: unchanged.
- `json_schemas`, the `schemas` folder and xtask's `schemas` step follow the move.

## For the coordinator

- **D: fell to 38 GB free during the gates** (the brief's floor is 60 GB); the lane's `target` held 99 GB (`debug` 55, `llvm-cov-target` 32). After the last `check`, `cargo clean --profile dev` and cleans of the coverage build, the release profile and the base build left D: at 127 GB free. The lane keeps `target/xtask` (6.9 GB) and `target/scratch` (the two exports, 0.95 GB). The documents' move was not started, because D: was under the floor.
- `ddon-client-fs` re-exports the moved items (`ArchiveIndex`, `Resolver`, `ClientArchives`, …) from `ddon_client`, so other lanes' `ddon_client_fs::` paths still build; their signatures changed: `ArchiveIndex::build(source, names, cipher, build)`, `build_cached(source, stamped, cipher, cache, build)`, `read_entry(holder, source, cipher)`, `ClientArchives { index, source, cipher, own: Option<&str> }`, `Resolver { roots: Vec<Box<dyn ByteSource>>, native: Option<&dyn ByteSource>, .. }`, archive names as `&str`.
- `export_viewed` takes a `ClientBuild` in place of a `Layout`.
