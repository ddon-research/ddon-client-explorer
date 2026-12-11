
**Summary**
1. The explorer has no library export mode yet. Every crate says `publish = false`, path dependencies have no `version`, and the git fork `zlib-bitexact-rs` alone blocks crates.io. `ddon-cli` mixes the converters with clap.
2. The cut has four surfaces and 11 crates: schema (`-api`, `-derive`, impl), library (`-api`, impl, the fs adapter, `ddon-export`), CLI, GUI (`ddon-gui`, `ddon-render`), and one `ddon-client-test` kit. The tables are `cut.tsv`, `practices.tsv` and `packages.tsv`.
3. Reading and writing season 2 files needs only `ddon-schema`. Archives add `ddon-client`, a client folder adds `ddon-client-fs`, and the exports come from `ddon-export` behind additive features.
4. Eight packages lead to publishable. SCHEMA-SPLIT-1 waits on STAGE-2 and ENRICH-4, CLIENT-PORTS-1 on TOC-1, and LIB-SPLIT-1 on STAGE-2 and RENDER-0.
5. LIB-SPLIT-1's `ddon-export` stays, with two changes: it depends on `ddon-client` and its ports, never on `ddon-client-fs`, and each format is a feature.

**Mirror.** `git pull --ff-only` took the mirror from `382ecb8707b8` (2026-11-13) to `188274cc81de` (2026-12-03); 11 book files changed. The book is now at `doc/book/src/`; the brief's `src/doc/src/` no longer exists. I read:
- `guide/index.md` and `reference/index.md`;
- `guide/continuous-integration.md` and `reference/publishing.md`;
- `semver.md`, `features.md`, `rust-version.md`, `manifest.md`, `workspaces.md`, `specifying-dependencies.md` and `man/cargo-package.md`.

The live pages are https://doc.rust-lang.org/cargo/{guide/index.html, reference/index.html, guide/continuous-integration.html, reference/publishing.html}, read 2026-12-04.

The CI guide covers four jobs: latest dependencies, rust-version through cargo-hack, warnings, and the lockfile. Neither cargo-semver-checks nor minimal-versions appears in the guide, `publishing.md` or `semver.md` (rg). Minimal versions is an unstable `-Z` flag, which the explorer's nightly can use.

**The explorer as it is** (79494df; `scripts/pub_surface.py` writes `scripts/out/`; cargo-public-api is not installed, so these are rg counts)

| crate | lines | pub items | I/O | leaks |
|---|---|---|---|---|
| ddon-client | 61,187 | 2,040 (117 pub mods, 868 structs, 361 enums, 4,745 pub fields) | none | binrw (2,011 attribute sites; `parse_binrw`/`emit_binrw` bounds; a public `From<binrw::Error>`), glam (18 pub lines), serde/schemars on every `#[model]` |
| ddon-client-derive | 806 | 3 macros | none | its output names `ddon_client::core` (17 sites) |
| ddon-client-fs | 1,521 | 70 | fs, env, rayon, walkdir | `ReadRange` is `dyn Fn(&Path,…) -> io::Result`; `object_table` returns `Result<_, String>` |
| ddon-cli | 25,859 | 211 (10 pub mods) | fs, process, rayon | `serde_json` |

- **What is pub only for tests and xtask:** `ddon-cli`'s pub surface is reached by 61 test files and 3 xtask files. The converters (glTF, image, sound, font) sit inside clap modules (`scripts/out/cli_modules.tsv`; `model.rs` alone is 7,680 lines).
- **Nothing is marked for SemVer:** no `#[non_exhaustive]` and no `#[doc(hidden)]` anywhere.
- **Packages:** `cargo package --list` (offline, locked) lists 789 files, none of them LICENSE or README. ddon-client is 3.15 MB, 0.93 MB of it tests. ddon-cli is 6.36 MB, of which 4.40 MB is the 298 JSON schemas.

**The cut (`cut.tsv`)**
- **Schema:**
  - `ddon-schema-api` holds `core`, Layout, Error, Text and FieldRow (2,322 lines). It depends only on `bytes`, `float` and `pc32`, and the derive output names only `core`, so the split is not circular.
  - `ddon-schema-derive` is the renamed derive crate.
  - `ddon-schema` holds the ~85 formats, catalog, dti, tbl2, xfs and framed. It also takes the JSON Schema documents out of `ddon-cli`, behind a `document` feature.
- **Library:**
  - `ddon-client-api` holds the ports: `ByteSource` and `ResourceIndex`.
  - `ddon-client` stays pure: archives, cipher, zlib, the index and the resolver built over the ports, deps, enrich, pose, and a `MemorySource`.
  - `ddon-client-fs` keeps the folder and an `FsSource`.
  - `ddon-export` holds the converters.
- **CLI:** `ddon-cli`, exposing only `run`, `Context` and `Failure`.
- **GUI:** `ddon-gui` and `ddon-render`.
- **Test:** `ddon-client-test`, a dev-dependency only.
- **How the edges are enforced:**
  - an xtask test over `cargo metadata` checks each crate against an allowed-edges table;
  - deny.toml bans with `wrappers` keep each heavy dependency inside its adapter;
  - a per-crate `clippy.toml` refuses fs, env and process calls in the pure crates;
  - committed public-api snapshots catch surface changes.

**Where api/impl/test adds nothing:**
- An api/impl split per format is impossible. The orphan rule keeps the binrw impls with their types, so the model *is* the API, and the split falls between the kernel and the formats instead.
- The CLI and GUI have no API to split; an app's API is its commands.
- `ddon-client-api` is thin: two traits and about six key types. The smallest cut keeps it as a `ddon_client::port` module.
- One test kit, not four: the CLI and GUI tests drive `run` and kittest.

**Best practices not followed (`practices.tsv`, with sizes)**
- **The publish blockers:** the git fork, the path dependencies without `version`, the missing LICENSE, and no `include` list.
- **SemVer, the error types and the public surface:**
  - SemVer 0.y with a changelog and tags.
  - `#[non_exhaustive]` on the errors and the enums that grow; the model structs stay exhaustive.
  - An error type per crate.
  - binrw, serde, schemars and glam re-exported where they leak.
  - The derive's support items under `#[doc(hidden)]`.
- **API docs:**
  - Today there is no `cargo doc` in ci.yml or xtask, no rustdoc lints, no docs.rs metadata, and no Rust doc tests (one yaml fence).
  - Crate-level docs exist: ddon-client has 117 `//!` lines, mostly its module list.
  - Item docs are good: 1,784 of 1,879 pub items in ddon-client have doc comments, and all of them in fs (65) and cli (179).
  - The fix:
    - `missing_docs` and `rustdoc::{broken,private}_intra_doc_links` in `[workspace.lints]`;
    - a `cargo xtask doc` (`-D warnings --all-features` plus `cargo test --doc`) in `xtask check` and ci.yml;
    - a crate example per library crate;
    - docs.rs `all-features`, `--cfg docsrs`, and Windows plus Linux targets.
  - No API docs are published today; the client docs in ddon-data-s2 describe formats, not the API.
- **Conflicts with the explorer's AGENTS.md:**
  - "no `rust-version`" conflicts with publishing; this is yours to decide (my proposal: published crates only).
  - The git fork rule loses to crates.io's rule for published crates.
  - "Tests drive the public API" wins: it is met by moving the logic out of the CLI, not by exposing CLI modules.

**Packages to publishable (`packages.tsv`)**
1. LIB-API-1 (S): manifests and docs.
2. LIB-GUARD-1 (S): the guards.
3. SCHEMA-SPLIT-1 (L): starts after STAGE-2 and ENRICH-4 land.
4. CLIENT-PORTS-1 (M): starts after TOC-1, whose single-entry read becomes `ByteSource`.
5. LIB-SPLIT-1 (L): starts after STAGE-2, with RENDER-0 landed first or targeting `ddon-export`.
6. TEST-KIT-1 (M).
7. CLI-HIDE-1 (M).
8. PUBLISH-READY-1 (S, plus your answers).

1 and 2 can start now. A facade re-export keeps main building through 3.

**Not verified**
- cargo-deny's `wrappers` semantics.
- That the crates build on stable (0 `#![feature]` found; no MSRV run).
- Multi-crate `cargo publish`.

**Name check.** The crates.io sparse index on 2026-12-04T17:51Z answered 404 for all 15 proposed `ddon-*` names, so all are free. `zlib-bitexact-rs` is taken (upstream 0.131.1).

**Questions for you**
1. The crate names, and whether the GUI and CLI are published.
2. The crates.io owner: a `ddon-research` GitHub team or a person.
3. The licence: MIT, or MIT OR Apache-2.0 like the export.
4. The version policy, and when 1.0 comes.
5. `rust-version` against the AGENTS.md rule.
6. The level-6 zlib patch: upstream it or publish the fork.
7. API docs on GitHub Pages between releases.

**Leftovers:** `scripts/scratch-target/` (2 cargo cache files) and the `scripts/out_idx_*.txt` files are left in place; the brief forbids deleting by hand.
