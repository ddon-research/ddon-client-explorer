State: done, except the move of the documents into `ddon-schema` behind `document`, which goes to CLIENT-PORTS-1 by the route below. Tip `b3fed41` on the explorer's `schema-split-1`.

D: filled up during the first `check` (`target/debug` had reached 126 GB). The coordinator cleaned it, and `check` then passed on b3fed41. After it, `cargo clean --profile dev` and a clean of `target/llvm-cov-target` emptied the lane's build folders.

**Summary**
1. Three crates replace `ddon-client-derive` and the schema half of `ddon-client`:
   - `ddon-schema-api`: the kernel.
   - `ddon-schema-derive`: the derives, re-exported by the api.
   - `ddon-schema`: the format modules.
   `ddon-client` keeps the archives, `deps`, `enrich` and `pose`, and re-exports `ddon_schema::*`. The CLI, `ddon-client-fs` and xtask build with their `ddon_client::` paths unchanged.
2. The build types are in, and every format module reads through `ReadContext`.
3. Every existing layout is cited for 02030004 to 02030010 only, with its module as its source.
4. Exporting ENRICH-1's subset gives the same files as main's build. Each of the 9,471 documents gains one line, `"build": null,`. The other 128 files are byte-identical.
5. The three schema rules are in LIB-API-1's architecture tests, each with planted rows.

## The crates (explorer `crates/`)

- **`ddon-schema-api`** (pure; depends on `ddon-schema-derive` only) holds:
  - `core`: `Resource`, `ReadContext`, the binary blocks, the crossing (`Crossing`, `Refused`), the field tables, and `Text`'s NUL-terminated read and write;
  - `Layout`, `Error`, `Text` and `FieldRow`;
  - `bytes` and `float` (`#[doc(hidden)]`);
  - the build types (`build.rs`).

  The helpers that format modules call (`position`, `refused`, `derived`, `JAMCRC`, `Error::moved`, `wide`, …) are now `pub` and `#[doc(hidden)]`.
- **`ddon-schema-derive`** emits `::ddon_schema_api` paths.
- **`ddon-schema`** (pure; depends on `ddon-schema-api`) holds the format modules, `catalog`, `dti`, `tbl2`, `xfs`, `framed`, `enemy` and the PS4 crossings (`pc32`).
  - It also holds `parts_display`, which the cut gave to `ddon-client`: `character_edit` and `item_list` use its `Scars` and `Slot`.
- **`ddon-client`** keeps the tests of its 98 test files where they were. They run through the re-export.
  - The kernel's tests (`core`, `derive`, the lib's `Layout`/`Text` table) moved to `ddon-schema-api/tests/`, with the new `build.rs`.
  - The four shared fixture modules keep the format tests in `ddon-client` until TEST-KIT-1.

## The build (VERSIONS-0's API rows)

- **The types:**
  - `BuildNumber`: exactly 8 ASCII digits through `FromStr`. It displays and serialises as its 8 digits.
  - `Platform { Pc, Ps4 }`.
  - `ClientBuild { platform, number: Option<BuildNumber> }`, with `layout()`.
  - `BuildRange { from, to }`: inclusive, either end open.
  - `VersionInfo { word, builds, source }`.
  - `SEASON2`: 02030004 to 02030010.
- **`ReadContext { build }` replaces `Ctx`:**
  - `layout()`, `as_pc()` (a PS4 file's PC image, the build number kept), `build_in(range)` and `of_layout(layout)` (no number).
  - `Resource::parse` and `emit` take `&ReadContext`, and binrw takes it by value.
  - `read` and `write` take `impl Into<ReadContext>`: `&ReadContext`, `ReadContext` or a `Layout`. A `Layout` means a build whose number is not known, so other lanes' `read(bytes, Layout::Pc)` still compiles. CLIENT-PORTS-1 can drop the `Layout` form once callers pass a build.
- **`Resource::VERSIONS`** replaces `SEASON2_VERSION`, and `ClassInfo.versions` replaces `season2_version`.
  - The source is `module_path!()`: the module that defines and cites the layout, as VERSIONS-0's `classes.tsv` names it.
  - `#[resource]` takes no `season2 = …` any more. It was removed from 273 sites and from xtask's tbl2 generator, which still emits the same classes.
- **`#[builds(from = 02030004, to = …)]`** on a version variant. Without it, the variant is cited for `SEASON2`. A build number must be written as exactly 8 unsuffixed digits.
  - Two variants of one word whose ranges overlap do not compile. Planted in `tests/build.rs` (`from = 01500000` against `01000000..=01999999`): `error: version 2's builds overlap Early's: a build reads one layout of a version`. Reverted.
  - When a word has several variants, each variant reads only in its own range (binrw `pre_assert`). A build none of them covers, or no build number, is refused as `Error::UnknownBuild { class, build }`. The error adapter picks the first of several identical refusals.
- **`VersionStatus`** is now `Expected`, `OtherBuild(BuildRange)` or `Uncited(word)`, relative to `&ReadContext`.
  - A cited word read without a build number counts as `Expected`.
  - XFS: every minor under major 15 is `Expected`, since its layout is the file's own database. This replaces the old `Other(minor)`.
  - The conformance row's labels are now `expected`, `other build` and `uncited`.
- **`Unknown { version, bytes }`** still round-trips. `Resource::cited(self, &ctx)` refuses it as `Error::UncitedVersion { class, word, build }`.
- **Documents** carry `build:` after `layout:`:
  - `null` on export, because the CLI knows no build until CLIENT-PORTS-1;
  - `#[serde(default)]` on import, and `import` writes in that build's context;
  - the 297 JSON Schemas were regenerated.

## The architecture rules (`xtask/tests/architecture.rs`, `xtask/architecture/crates.tsv`)

- The rows:
  - `ddon-schema-derive pure - ddon-schema-api`;
  - `ddon-schema-api pure ddon-schema-derive -`;
  - `ddon-schema pure ddon-schema-api -`;
  - `ddon-client pure ddon-schema -`.
- `the_schema_api_depends_on_no_impl_crate`: planted `ddon-schema-api -> ddon-schema` and `-> ddon-client` against the real tables. Each fails `ALLOWED_EDGES`.
- `only_the_schema_api_depends_on_the_derives`: planted `ddon-schema` and `ddon-client -> ddon-schema-derive` fail, and the api's edge passes. It also checks that only the api's row lists the derive crate.
- `the_schema_touches_no_file_system_environment_or_process`: `ddon-schema` and `ddon-schema-api` are `pure` in the table. Planted `std::fs`, `std::env::var` and `std::process::Command` in a `crates/ddon-schema` source each fail `PURE_SOURCES`.
- `document-types-through-model` now also covers `crates/ddon-schema{,-api}/src`. The allowlist and xtask's `dti`, `tbl2` and `framed` paths name the files' new crates.
- Both new crates have `clippy.toml` (copied from `ddon-client`), a LICENSE, a README, docs.rs metadata, and a public-API snapshot (`xtask/public-api/`; `CRATES` lists all 5 libraries).

## Not done: the documents' move (CLIENT-PORTS-1)

- **The plan, per the coordinator's note:**
  - `document.rs` and `document/schema.rs` (646 lines) move from `ddon-cli` into `ddon-schema` behind the feature `document` (serde_json and serde-saphyr). The `schemas` folder and xtask's `schemas` step follow.
- **What blocks a plain move:**
  - `Document` holds `enriched: Option<BTreeMap<String, Named>>`. `Named`, `Enricher` and `Unnamed` live in `ddon_client::enrich`.
  - `export_viewed` also uses `material::EffectNames` (schema-side, fine) and the texture sidecar.
- **The route:**
  - The plain document takes its views as an argument, a `serde_json::Value` or a trait `View`, which the CLI fills from `Enricher`.
  - The `enriched` field's schema comes from the caller's type.
  - Until then the enriched route stays in `ddon-cli`, unchanged.
- It did not fit the time box next to the merge of LIB-API-1, which arrived mid-package.

## Gates

| Gate | Result | Seconds |
|---|---|---|
| Workspace tests, `cargo test --offline --workspace --no-fail-fast` (`DDON_CLIENT_DIR` unset) | all pass | 462 (build included) |
| api crate alone, `cargo test -p ddon-schema-api` | 28 + 33 + 31 + 11 + 10 pass | under 1 once built |
| Conformance, `cargo xtask conformance stage stage_deps model framed tbl2 tables` (rom of 02030004) | 29 pass, 3 milestone ignored | 109 |
| Export, main 98aa232 (`base.exe`) | exit 1 (ENRICH-1's 4 duplicate-output findings), 9,599 files | 4.4 cold, 3.2 warm |
| Export, the branch | exit 1, same findings, 9,599 files | 92 cold (first run after the builds), 3.0 warm |
| Export diff (`scripts/compare.py`, output in `scripts/compare.txt`) | 128 byte-identical; 9,471 identical except the one line `  "build": null,`; 0 otherwise different | |
| `cargo xtask check` on b3fed41 (after the coordinator's clean) | ok: schemas, lint, doc (rustdoc, doc tests, `public-api --check`), deny and coverage (workspace 88.4%; ddon-schema 92.2%, ddon-schema-api 92.7%, ddon-schema-derive 84.1%, ddon-client 80.3%, ddon-cli 85.0%) | 715 (lint 153, doc 297, coverage 261; cold rebuild) |
| The first `check` on b3fed41 | coverage failed on `no space on device` (D: full) | 418 |
| Earlier `check` runs on this branch | they failed in clippy (`single_match_else`, `must_use`, needless borrows, a stale `expect`), then on stale allowlist paths, then on the 800-line pin's generated files, now named by their new paths; each was fixed | 12, 5, 8 |
| The tip holds main 68eb655: `git merge-tree --write-tree main HEAD` | `7a0c7ca0…`, which is the tip's own tree | |

The export used `rom/base`, `rom/game_common`, `rom/quest` and `rom/stage/st0100/lot`. The output is under this worktree's `target/scratch/schema-split-1/` and is not committed.

## For the coordinator

- **Branch `schema-split-1`** in `D:/ddon-client-explorer-wt/model-vertex-1`, unpushed and signed:
  - `a285d80`: the split;
  - `cb3ae16`: the merge of main 68eb655;
  - `016cb32`, `6602c52` and `b3fed41`: the lint fixes, the allowlist paths, and xtask's generated-file paths and document rule.
- **Other lanes:** `ddon_client::core::Ctx` is now `ReadContext`. `Ctx::new(layout)` becomes `ReadContext::of_layout(layout)`, and `ctx.layout` becomes `ctx.layout()`.
  - A module's own `Resource` impl changes `parse`, `emit`, `VERSIONS` and `version_status(&self, ctx)`.
  - `#[resource]` refuses `season2 = …`.
  - Every other call through `ddon_client::` paths is unchanged.
- **The scratch folder** (`target/scratch/schema-split-1/`) holds `out-base`, `out-new`, `out-base2` and `out-new2` (about 0.9 GB) and the two exes. Nothing cites them beyond `compare.txt`; they can go.
