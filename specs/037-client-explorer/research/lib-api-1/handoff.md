# LIB-API-1 handoff (037 B2162, B2163)

**State:** done. The explorer's branch `lib-api-1` in the lane `D:/ddon-client-explorer-wt/core-1`, tip `5fd6a1a`, holds explorer main `98aa232` (merged in; `git merge-tree --write-tree main lib-api-1` gives `c8d2aada1e3f`, the tip's own tree). Nothing pushed, nothing published.

**Build target on C:** `C:/ddon-dwarf-reconstructor-rust/target/explorer-lib-api-1` (CARGO_TARGET_DIR, the coordinator's ruling), 65 GiB (debug, coverage's instrumented build, rustdoc JSON, xtask, cargo-public-api's install build). Clean it at the landing. The lane's own `target/` on D stayed empty: every xtask run went through `cargo run --target-dir <C>/xtask`.

**The count:** moves none of 037's counts.

## The gates, with their seconds

| Gate | Command | Seconds | Result |
|---|---|---|---|
| The architecture rows and their plants | `cargo test -p xtask --test architecture` | 1.2 (25 tests) | pass |
| The public API comparison rows | `cargo test -p xtask --test public_api` | 0.02 (9 tests) | pass |
| `cargo xtask doc` (docs `-D warnings`, doc tests, snapshot check), warm | `cargo xtask doc` | 63.8 (of which `public-api --check` about 48) | pass |
| `cargo xtask doc`, first run (doc tests' build cold) | | 358 | pass |
| `cargo xtask lint`, clippy warm | | 23 (6.4 with nothing changed) | pass |
| `cargo xtask check`, warm | | 349: schemas 0.5, lint 6.4, doc 63.8, deny 3.0, coverage 275.3 | pass |
| `cargo xtask check`, after merging main (doc, coverage rebuilt) | | 750: schemas 0.7, lint 23.2, doc 409.6, deny 6.0, coverage 308.9 | pass |
| `cargo xtask check` on the tip (main `98aa232` merged) | | 522: schemas 0.4, lint 5.0, doc 116.9, deny 6.8, coverage 363.7 | pass |
| coverage | | workspace 88.3% (32,180 of 36,428 lines on the tip); after the first merge ddon-cli 84.9, ddon-client 90.9, ddon-client-derive 83.5, ddon-client-fs 94.0, ddon-render 93.1 | pass |
| `cargo deny check bans` | | 1.2 | `bans ok` |

## B2162, LIB-API-1: the manifests and the API docs

- **Manifests** (`crates/*/Cargo.toml`, `[workspace.package]`): `keywords` (workspace), `categories`, `readme`, `documentation` (docs.rs), `include = ["src/**", "LICENSE", "README.md"]`, and `[package.metadata.docs.rs]` with `all-features = true`, `rustdoc-args = ["--cfg", "docsrs"]`, targets `x86_64-pc-windows-msvc` and `x86_64-unknown-linux-gnu`. A LICENSE (the root's MIT text) and a README beside each of ddon-client, ddon-client-derive, ddon-client-fs and ddon-cli. No `rust-version`, no versions on path dependencies, `publish = false` kept (PUBLISH-READY-1's). ddon-render (landed from RENDER-0 during this package) is not published and gets no manifest fields.
- **`cargo package --list`, before and after** (`package-lists/`, offline, locked):

  | crate | before (79494df-era main c853551) | after (tip) |
  |---|---|---|
  | ddon-client | 295 files (109 tests) | 188 (sources, LICENSE, README) |
  | ddon-client-derive | 9 | 11 |
  | ddon-client-fs | 12 (3 tests) | 13 (sources incl. main's new `cache.rs`, `tree.rs`) |
  | ddon-cli | 475 (298 JSON schemas, 90 tests) | 91 |

  ddon-cli's JSON schemas leave the package: nothing in `src/` includes them (rg `include_str!|include_bytes!` finds none); they stay in the repository.
- **rustdoc lints** in `[workspace.lints]`: `rust.missing_docs`, `rustdoc.broken_intra_doc_links`, `rustdoc.private_intra_doc_links`; `unexpected_cfgs` knows `cfg(docsrs)`.
  - `missing_docs` found 4,853 undocumented public items (4,609 fields, 239 variants): tbl2 2,293 (generated), framed 264, the rest across 95 modules. Documented by hand: the kernel (`Error`'s variants and fields, `Text`, `Ctx`, `Computed`, `RelBounds`, `Parsed`, `Ps4Route::Refused`), xtask (30), ddon-render's `RenderError` (3) and the derive test's synthetic class (6). Every other module carries `#[expect(missing_docs, reason = "public fields and variants not yet documented")]` on its `mod` line: 87 in ddon-client's `lib.rs`, 9 in ddon-cli's, 3 in ddon-render's. An `expect` warns once its module is whole, so the list only shrinks.
  - The rustdoc lints found 25 links (to private items, an ambiguous `model`, `s32[8]` read as a link, a quoted `[cBase]`): each made a code span, `mod@model`, or escaped.
  - The doc comments change the document schemas' descriptions: `cargo xtask schemas` regenerated 297 files (+595 lines, `Text`'s two forms described), committed.
- **Crate examples as doc tests:** ddon-client (an ability list written, read back, its version status, the PS4 bytes the same), ddon-client-fs (`ClientFolder::resolve` over a fake directory test), ddon-client-derive (`#[derive(FieldTable)]` on a record with a pointer-wide word, its rows in both layouts; the crate gains dev-dependencies `binrw` and `ddon-client`, a dev-only cycle cargo accepts). 3 doc tests, each under 0.3 s.
- **`cargo xtask doc`:** `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features --locked`, then `cargo test --doc --workspace --all-features --locked` without the client folder, then `public-api --check`. A step of `check` (between `lint` and `deny`; `xtask/tests/check.rs`'s row updated) and of ci.yml's MSVC job (with `cargo install --locked cargo-public-api` beside ast-grep's).

## B2163, LIB-GUARD-1: the architecture tests and their backstops

The user's direction (ArchUnit-style tests) is the primary form; the lint-level guards stay as backstops.

- **`xtask/tests/architecture.rs`**, one named test per rule over `cargo metadata --no-deps` and the pure crates' sources, through `xtask::architecture` (pure functions returning `Violation { rule, what }`):
  - `each_crate_depends_only_on_the_workspace_crates_its_row_allows` (`xtask/architecture/crates.tsv`: each crate's layer, allowed dependencies, allowed dev-dependencies; a crate with no row fails);
  - `a_crate_depends_only_on_the_layers_its_layer_may_use` (pure → pure; adapter, app, test kit → pure, adapter; tool → pure, adapter, app; a test kit only as a dev-dependency);
  - `a_heavy_third_party_crate_stays_in_the_crates_its_row_names` (`xtask/architecture/externals.tsv`: rayon, walkdir, clap, globset, which, image, image_dds, ddsfile, texpresso, gltf, wgpu, hound, flacenc, the four symphonia crates, bmfont_rs, serde-saphyr);
  - `a_pure_crate_touches_no_file_system_environment_process_or_network` (syn's visitor over every `use` tree and path: no `std::fs`, `std::env`, `std::process`, `std::net`).
  - **Plants:** an rstest table of 7 planted edges (each rule's, with the edge the failure must name), 4 allowed rows that pass, a crate with no row, 6 planted paths (a `use`, a group, a call by path, a type by path, a leading `::`, a glob) and 3 clean sources. Planted live once and taken out: `rayon` in ddon-client's `[dependencies]` failed exactly the heavy rule ("ddon-client -> rayon (dependency); xtask/architecture/externals.tsv allows it in ddon-cli, ddon-client-fs") and cargo-deny; `std::fs::read` in `wave.rs` failed exactly the pure rule and clippy (`use of a disallowed method std::fs::read`).
  - **Per-version modules:** every rule is per crate, so a crate's modules (one per format version range) depend on whatever their crate may; the snapshot check refuses only items gone, never items added (below).
  - **ArchUnit-style crates:** crates.io has `rust_arkitect` 0.3.7 (MIT), `archunit` 0.0.4, `arch_test_core`/`cargo-archtest-cli` 0.2.6, `guarding` 0.2.6, `archaven` 1.1.0. Not taken: rust_arkitect states rules on the modules inside a project's sources (the others were not examined), while these rules are on the crate graph (`cargo metadata`) and on every path, which one syn visitor (60 lines) covers; syn 2 is already a workspace dependency (MIT OR Apache-2.0), with its `visit` feature added for xtask.
- **cargo-deny `wrappers`, verified:** `deny = [{ crate, wrappers }]` lets only the named crates depend on the banned crate *directly*; a crate reaching it through a wrapper passes (xtask through ddon-client-fs to rayon passed). A non-wrapper direct parent fails with `error[banned]` plus `warning[unmatched-wrapper]: direct parent 'ddon-client' of banned crate 'rayon' was not marked as a wrapper` (the planted run). Third-party direct parents are wrappers too (`image_dds` of `image` and `ddsfile`; the symphonia crates of `symphonia-core`). Dev-dependencies count.
- **Pure crates' `clippy.toml`** (ddon-client, ddon-client-derive): `disallowed-methods` (std::fs read/write/read_dir/create_dir_all/metadata, std::env var/var_os/vars/args/current_dir, std::process::exit) and `disallowed-types` (File, OpenOptions, Command, TcpStream, TcpListener, UdpSocket). Clippy reads the crate's file in place of the workspace's, so it repeats the budgets.
- **Public API:** cargo-public-api 0.53.0 (MIT) installed with `cargo install --locked`, run under the workspace's nightly; `cargo xtask public-api` writes `xtask/public-api/{ddon-client,ddon-client-derive,ddon-client-fs}.txt` (25,257, 4 and 197 lines, `-sss`); `--check` fails on an item gone or changed and lists the count added. After merging main, the check reported "ddon-client-fs: 29 item(s) added" and passed, then the snapshots were rewritten.

## Coupling for the other lanes

- **New public items need doc comments** in modules without an `expect` (lib.rs items, `core`, xtask, ddon-client-fs, ddon-client-derive), or clippy fails at `-D warnings`. A new format module gets docs or the `expect` line on its `mod`.
- **A new crate needs its row** in `xtask/architecture/crates.tsv`, a heavy dependency a row in `externals.tsv` and a `deny.toml` entry, or `coverage` (the architecture tests) and `deny` fail.
- **Doc comments on `#[model]` types change the JSON schemas:** run `cargo xtask schemas`.
- **The snapshots:** a lane that removes or renames a public item rewrites them with `cargo xtask public-api`; additions need nothing. ddon-client's snapshot is 2.1 MB, so two lanes rewriting it conflict in that file alone; the rewrite is the resolution.
- **SCHEMA-SPLIT-1 and the rest** extend `crates.tsv` (the new crates and their layers), `CRATES` in `xtask/src/public_api.rs`, and the `clippy.toml` copies; an "api crate exposes no impl crate's types" rule needs api crates first.

## Proposed (the explorer's AGENTS.md is the coordinator's)

The hook refused the commit of the explorer's `AGENTS.md`; the how-to the coordinator asked for is `agents-md-proposed.diff` here, to apply as is: the `doc | public-api` commands, `check`'s `doc` step, the tool list with cargo-public-api, and an **architecture tests** bullet under Architecture (the four rules, how a new crate, heavy dependency, pure crate or rule is added, and the two backstops). `check`'s timings in that file's Commands section are stale after this package: warm, 349 s (schemas 0.5, lint 6.4, doc 63.8, deny 3.0, coverage 275.3); the `doc` step adds 64 s to a warm check, 48 of them `public-api --check` rebuilding the three crates' rustdoc JSON.

## Files

Lane commits (`git -C D:/ddon-client-explorer-wt/core-1 log c853551..lib-api-1`): `b8e94f1` (manifests, docs, guards), `3b683c9` (merge main), `531c35a` (ddon-render rows), `794d43f` (schemas), `5fd6a1a` (merge main `98aa232`). Here: `package-lists/` (before and after per crate), `agents-md-proposed.diff`.
