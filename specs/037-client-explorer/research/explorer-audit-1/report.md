
Summary (five lines):
1. Writing: 78 comment or doc lines in 41 files refer to the reconstructor, its harness, task ids, plan ids, user rulings or how a fact was found (about 75 after removing false positives). Another ~90 lines say "DWARF's member offset"; that wording should become a description of the domain.
2. Architecture: four product crates. `ddon-container` and `ddon-schema` are pure, and should merge into one domain library. `ddon-explorer` and `ddon-cli` are adapters plus a composition root, and should merge into the binary crate. `docs_check`, which hard-codes the reconstruction's headers, goes to `tools/`.
3. Tests: there are 36 test modules inside `src/`. 22 reach only public items and can move to `tests/` unchanged. 14 reach private items and need rewriting through a public entry.
4. Rust rules: compared with this repository, the explorer lacks 5 lints, every ast-grep rule (about 12 of them apply to any Rust code) and a test that keeps the domain library pure. typos goes.
5. Docs: the README is a status log. `docs/research` is project history. There is no Diátaxis or arc42 site. The refactor is cut into packages A to F; C and D wait for E3G-CLASSES.

# Explorer audit 1: the explorer measured against this repository's architecture, test and writing practices

**Input:** `D:/ddon-client-explorer`, main `621bce9`, read only.
**Scripts and outputs:** `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/explorer-audit-1/scripts/`
- `outside_refs.py` and `outside_refs.txt`: the broad scan, 168 lines in 58 files.
- `strict_refs_filtered.txt`: the strict scan, 78 lines in 41 files (excluding `docs/research`).
- `test_reach.py` and `test_reach.txt`: the private items each test module in `src/` reaches.

## Summary (≤300 words)

**Writing**
- The explorer's comments often record where a fact came from instead of what the code does:
  - the reconstructor's harness;
  - task and plan ids: `031 plan-HOST-SERDE-3`, `E3E's scratch measure`, `037 E3F-BYTES`;
  - user rulings;
  - counts of PC files measured.
- The README is a progress log with task ids (E1, E2, E5B, E5C).
- `docs/research/` holds project-history measurements.

**Architecture**
- `ddon-container` and `ddon-schema` are both pure: no file system, process or environment access.
- They split by format, while this repository splits crates by kind (pure, adapter, composition root) and by rebuild cost (025 D11). Containers belong as a module of one domain library.
- `ddon-explorer` mixes domain data (the DTI table) with an adapter (it reads `DDON_CLIENT_DIR` at `lib.rs:55` and walks folders).
- `ddon-cli` holds three development tools inside the product binary:
  - `docs_check`, which hard-codes the reconstruction's header comment form;
  - `fields`;
  - the regex and pulldown-cmark dependencies those two need.

**Tests**
- 36 test modules are inside `src/`.
- 22 use only public items and can move to `tests/` as they are.
- 14 reach `pub(crate)` or private items:
  - `stream::Reader` and `record::size` in 5 schema modules;
  - `float::array`, `dti::TABLE`, `effect_provider::ELEMENT`;
  - `docs_check::diff::{agree, Agreement}`;
  - xtask's 4 modules.

**Rust rules**
- The explorer already ports most of this repository's clippy set and the 800-line pin.
- It lacks:
  - `panic_in_result_fn`, `unwrap_in_result`, `unreachable`, `print_stdout`, `impl_trait_redundant_captures`;
  - every ast-grep rule;
  - an architecture test that keeps the domain library free of I/O.

**Target**
- `crates/ddon-formats`: the pure domain library (containers, resources, DTI, conversions).
- `crates/ddon-client-explorer`: the client-folder adapter, the commands and the binary.
- `tools/ddon-docs-check`.
- `xtask`, holding the gates and both generators.
- `zlib-bitexact-rs` becomes a git dependency on a GitHub fork.

**Packages**
- A, hygiene: now.
- B, docs_check out: after A.
- C, schema writing and tests: waits for E3G-CLASSES.
- D, crate merge: after B and C.
- E, guards: after D.
- F, docs site: after D.

## Findings

Severity:
- **H**: breaks a rule this repository enforces.
- **M**: a convention.
- **L**: wording.

| # | Sev | File:line | Quote | Rule broken (source here) | Fix |
|---|---|---|---|---|---|
| W1 | H | `crates/ddon-cli/src/docs_check/sources.rs:1` | "The reconstruction's headers as the third witness" | Comments state what the code does, not provenance (the user, 2026-11-30); `.claude/rules/docs.md` ("Specs give intent and history; … document the code") | "Header member declarations, each with its offset in a trailing `// offset: 0x…` comment, parsed so a claimed name, offset or type is checked against its declaring line." |
| W2 | H | `crates/ddon-schema/src/pc32.rs:1,6-9` | "whose records E3C keeps as PC bytes … the reconstructor's host translations (`crates/reconstructor-harness/src/pc32/` …, 031 plan-HOST-SERDE-1 to -4) … were checked there" | same; task ids are refused on explanation pages (`docs/how-to/write-documentation.md` §3) | "The PS4 layouts of the classes whose records the model keeps as PC bytes: … Each module widens a PC image to the PS4 layout (`to_ps4`) and narrows it back (`to_pc`); each table cites its records' source." |
| W3 | H | `crates/ddon-schema/src/pc32/motion.rs:44-50` | "the reconstructor's host keeps … (031 plan-HOST-SERDE-3's receipt). A search over the readings (E3E's scratch measure) gave 11 of them back…" | same | Keep the first sentence (the refusal's reason). Cut everything from "545 of the 1,818" to the end. |
| W4 | H | `crates/ddon-schema/src/pc32/{material,montage,motion,scheduler}.rs:1-3`, `pc32/material/animation.rs:1` | "ported from the reconstructor's `pc32/material.rs` (031 plan-HOST-SERDE-1 to -3)" | same | "rMaterial (`.mrl`): the PS4 layout of …; the layouts are those of `rMaterial.h` and `nDrawMaterial.h`." Drop the port origin and the PC-file count. |
| W5 | H | `crates/ddon-container/src/cipher_key.rs:3-4` | "Copied from the reconstructor's harness (…fixtures.cpp…); the user ruled on embedding it on 2026-11-28" | same | "The PC client's public ARCC key, which the client asks its host for through `mpGetCipherKey`. Never printed or logged." |
| W6 | H | `crates/ddon-schema/src/xfs.rs:7-9,36,81,96,111`; `xfs/values.rs:3,7,18` | "The reconstructor's harness walks the same layouts … (031 plan-HOST-SERDE-XFS)"; "the harness's 64,972 such properties"; "(the harness's PC layout …)" | same | Describe each layout as a fact: "4 bytes in a PC file, 8 on the PS4 (`MtProperty::getBytes`)". Cut the harness and plan references and the counts. |
| W7 | H | `effect_list.rs:17-18`, `collision.rs:11,15`, `gui_message.rs:18`, `sound_bank.rs:8`, `sound_request.rs:15`, `texture.rs:11` | "(037 E3F-BYTES, left). The reconstructor's harness loads…"; "(the reconstructor's harness, `pc32/gui_message.rs`, every PC file…)" | same | State the width or layout ("a `u32` in PC files, a `u64` in PS4 files"). Cut the parenthesised provenance. An open gap goes to the tracker, not a comment. |
| W8 | M | `crates/ddon-schema/src/lib.rs:3,22-23,27`; `catalog.rs:76`; `crates/ddon-explorer/src/lib.rs:5`; `ddon-cli/tests/conformance.rs:23-24` | "E3's class batches follow the same conventions"; "E5 adds the export routes"; "(037 E2) … (037 E3a, E3D)" | same | Cut the phase clauses. In `lib.rs:22`, cite "the client's `load` and `save` bodies, the debug information's members, or a documented format". |
| W9 | M | `xtask/src/main.rs:35`, `xtask/src/tbl2.rs:2`, `tbl2/emit.rs:56`, `tbl2/classes.rs:1`, `tbl2/source.rs:1`, `ddon-schema/src/tbl2.rs:22`, `Cargo.toml:80` | "from the reconstruction's sources" | same | "from a C++ source tree's headers and `loadData` bodies (`--source`)". Name the input, not its origin project. |
| W10 | M | `crates/ddon-cli/src/lib.rs:59-60`, `docs_check.rs:6-7`, `docs_check/pages.rs:5` | "report each disagreement with the side the reconstruction's headers support" | same | "… with the side the declaring header supports". Moves with B. |
| W11 | M | `stage_layout.rs:17`, `texture/format.rs:87` | "is not reconstructed"; "the reconstruction's `nDrawTexture.cpp`" | same | "`cSetInfoOmRange::save` writes these fields" and "`nDrawTexture.cpp`". |
| W12 | L | ~90 lines, e.g. `lib.rs:245`, `fields.rs:40,58`, `material.rs:240`, `record.rs:19,146`, `zone.rs:315` | "DWARF's member offset"; "as DWARF declares them" | Domain wording (`docs/reference/documentation-style.md`) | A field doc says what the value is: "the member's offset in the class in memory". A module's source citation names the header ("`rMaterial.h`"), which the explorer's own Evidence rule wants. |
| W13 | M | `effect_anim.rs:16`, `xfs.rs:15`, `zone.rs:33`, `wave.rs:13`, `gui_message.rs:19`, `pc32/scheduler.rs:16`, `pc32/montage.rs:12` | "(measured 2026-11-30)"; "(all 2,038 measured)" | Counts belong in a status page, not reference text (`write-documentation.md` §1) | Keep the invariant the reader relies on. Cut the date and count, or move them to a test's case name. |
| W14 | H | `README.md:7-45` | "What works today: the archive containers (E1), the schema framework (E2), rTexture (E5) … (E5B) … (E5C)"; "by the reconstructor's host translations" | README as a short entry point; task ids and dating words refused (`write-documentation.md` §3; `.claude/rules/docs.md`) | Rewrite to the outline in "Docs" below. Per-class counts go to `docs/status.md`. |
| W15 | M | `docs/research/` (`e4/disagreements.md`, `recompression.md`, `kept-streams.tsv` 1,524 lines, `verify-recompress.tsv`) | "The measurement behind `ddon-container`'s rewrite route (E1, 2026-11-30)" | Project history stays in specs, not product docs (the user, 2026-11-30) | Move to `specs/037-client-explorer/research/` here, or delete. Keep for users one paragraph in an explanation page ("Rewriting an archive": the level-6 recompression, and an entry no recompression reproduces keeps its stored stream). `e4/` is entirely docs_check history: delete it. |
| A1 | H | `crates/ddon-cli/src/docs_check*` (5 files, ~2,100 lines), `lib.rs:18,62,157` | `pub mod docs_check;` | Development tooling sits beside the product (`docs/explanation/architecture/05-building-blocks.md`: tools/* "development tooling; no product logic") | Move to `tools/ddon-docs-check` (package B). It depends on the domain library, the way `ddon-harness-orchestration` has one listed edge into domain here. `regex` and `pulldown-cmark` leave the product. |
| A2 | M | `crates/ddon-cli/src/fields.rs` | "`fields [<class>…] --format json\|md`" | same, if its consumer is the docs | Its `md` form and `docs_check`'s use of it (`docs_check.rs:15`) go with B. A JSON schema view for users can stay a product command. **The coordinator decides** (unverified who consumes it). |
| A3 | H | `crates/ddon-container` (whole crate) | separate crate for archives | Crates split by kind and layer, not by format (05-building-blocks "Boundaries and their rules"; 025 D11 split domain for rebuild cost, not per topic) | Becomes `ddon-formats::container` (package D). |
| A4 | M | `crates/ddon-explorer/src/dti.rs`, `dti_table.rs` | domain identity table inside the folder adapter | The domain sits below the adapters (05-building-blocks; AGENTS.md Architecture) | `ddon-formats::dti`, joined with `catalog` (two class registries today: the DTI table and `catalog`). |
| A5 | M | `crates/ddon-cli/src/texture/`, `sound/decode.rs` | pure byte conversions (DDS/PNG, ADPCM to WAV/FLAC) inside the binary | Pure computation lives in a library crate with library lints (025 D1) | `ddon-formats::convert::{texture, sound}`, behind cargo features `texture` and `sound` so the domain library builds without `image` and `flacenc` by default. |
| A6 | H | `scripts/dti_table.py` | "Writes crates/ddon-explorer/src/dti_table.rs from ddon-data-s2's extension table" | Rust tooling port; generators are xtask commands here (`xtask/src/data_model/`) | `cargo xtask dti --source <docs> [--check]`, beside `tbl2`, with an outcome test on a two-row input. Delete `scripts/`. |
| A7 | H | `vendor/zlib-bitexact-rs`, `Cargo.toml:37-39` (`path = "vendor/zlib-bitexact-rs"`, `exclude = ["vendor"]`) | "forked under `vendor/` until upstream takes it" | No source-level coupling to a third-party crate (the user, 2026-11-30) | The patch adds `pub fn deflate_raw_level6`, which runs `deflate::deflate_raw_with(input, deflate::LEVEL_6)`, with zlib's `configuration_table[6]` as a `Config` in `src/deflate.rs`. It is the only change; the version is `0.131.1+ddon-level6`. Fork `danifunker/zlib-bitexact-rs` on GitHub, apply it there as a commit on a tag, and depend with `zlib-bitexact-rs = { git = "https://github.com/<org>/zlib-bitexact-rs", tag = "v0.131.1-level6" }`. Drop `exclude`, delete `vendor/`, and in `deny.toml` add the git source under `[sources] allow-git`. |
| A8 | H | `typos.toml`; `xtask/src/main.rs:25,93,115-127`; `.github/workflows/ci.yml:40,44`; `AGENTS.md:11` | `tool(root, "typos", &["--config", "typos.toml"])?;` | This repository dropped typos on 2026-11-29 (B1347, plan-TYPOS-DROP-1: "Drop it entirely") | Delete the file and the step, `typos` from install-action's list and the step name, and `typos-cli` from AGENTS.md's tool line. |
| T1 | H | 14 modules (list in Tests) | `use crate::stream::Reader;`, `use crate::record::{…, size};` | Behaviour, not structure; no whitebox (AGENTS.md Tests; 035 SC3; 035 B215: "not through private functions made `pub`") | Rewrite through `read`/`write`/`field_table` on bytes (see Tests). |
| T2 | M | 22 modules in `src/` with only public reach | `#[cfg(test)] mod tests;` | Tests drive the public API from `tests/` (the user, 2026-11-30) | Move to `crates/<crate>/tests/<module>.rs` unchanged apart from paths. |
| R1 | M | `Cargo.toml` `[workspace.lints]` | missing `panic_in_result_fn`, `unwrap_in_result`, `unreachable`, `print_stdout`, `impl_trait_redundant_captures` | this repository's `Cargo.toml` (034 plan-LINT-RUST, 034 plan-M4) | Port as they are. `print_stdout` is expected at the binary's and xtask's roots. |
| R2 | H | no `.ast-grep/` | n/a | the guards (`.ast-grep/rules/`; `.claude/rules/guards.md`) | Port the generic rules (see Rust rules). |
| R3 | H | no architecture test | n/a | "A pure crate reads no file, spawns no process and reads no environment variable" (05-building-blocks, `architecture_test` `scan`) | A test in `ddon-formats` that scans its `src/` for `std::fs`, `std::process`, `std::env`, `walkdir` and `rayon::`, plus a `layers` check of the manifest's dependencies. |
| D1 | H | no `docs/` site | n/a | `docs/` in Diátaxis and arc42 with `zensical.toml` (`.claude/rules/docs.md`) | Package F (see Docs). |

Strict-scan counts per file (`strict_refs_filtered.txt`):

| Lines | File |
|---|---|
| 8 | `xfs.rs` |
| 6 | `pc32/motion.rs` |
| 5 | `README.md` |
| 4 | `pc32.rs` |
| 3 each | `lib.rs` (schema), `pc32/material.rs`, `pc32/montage.rs`, `pc32/scheduler.rs`, `xfs/values.rs` |
| 2 each | `conformance.rs`, `cipher_key.rs`, `collision.rs`, `effect_list.rs`, `gui_message.rs`, `montage.rs`, `sound_request.rs`, `archives.rs` |
| 1 each | 24 more files |

- Three hits are false positives: the `Recompression::Measure` mode in `verify.rs:58` and `archives.rs:81,103`.
- A multi-line comment counts once, at its matching line, so these numbers are a lower bound on the text to rewrite.
- The `package` hits in `gui_message.rs` are the format's own term and stay.

## Target layout

| Crate | Owns | Reason for the boundary | From |
|---|---|---|---|
| `crates/ddon-formats` (library, `forbid(unsafe)`, no fs/process/env) | `container/` (archive, cipher, cipher_key, format, zlib, verify); `resource/` (every current schema module, `record`, `stream`, `pc32`, `catalog`); `dti` (with `catalog`'s class registry); `document` (serde shapes only); `convert/texture` and `convert/sound` behind features | The domain: one model of the client's bytes, testable without a client folder; the pure-crate rule applies to one crate | merges `ddon-container` and `ddon-schema`, plus `ddon-explorer`'s `dti*` and `ddon-cli`'s `texture/`, `sound/` and the pure half of `document.rs` |
| `crates/ddon-client-explorer` (binary plus `lib` for its `run`) | `client_folder` (resolve, `DDON_CLIENT_DIR`, the archive walk with walkdir and rayon); `inputs`; the commands `extract`, `export`, `import`, `texture`, `sound`, `verify`, `layouts`, `client`; the `Context` with injected files and environment | Composition root plus its adapters: the only crate that touches the file system, the environment and arguments | merges `ddon-explorer` (adapter half) and `ddon-cli` |
| `tools/ddon-docs-check` | `docs_check` (pages, sources, diff), `fields --format md` if it serves the docs | Development tooling, never shipped; it may depend on `ddon-formats` (one listed edge) | `ddon-cli/src/docs_check*`, possibly `fields.rs` |
| `xtask` | the gates (`fmt`, `lint`, `test`, `deny`, `coverage`, `check`, sizes), `tbl2` and `dti` generators | Repository tasks; depends on no product crate, as here | stays, gains `dti` from `scripts/dti_table.py` |

- **Dissolved:** `ddon-container`, `ddon-schema`, `ddon-explorer` and `ddon-cli` (the latter renamed to the binary's name).
- **Not added:**
  - A ports crate: the client folder has one real implementation, so no trait (028 C-3). When the GUI front-end arrives, `client_folder` becomes its own adapter crate shared by both front-ends; that is the inversion the layers then need.
  - A contracts crate: the JSON and YAML document is written and read by the same binary, so no second component reads it.
- **Dependency direction:** binary → formats; tools → formats; xtask → nothing in the product. `ddon-formats` depends on binrw, blowfish, flate2, zlib-bitexact-rs, serde, base64 and thiserror; `image`, `ddsfile`, `hound`, `flacenc` and symphonia sit behind the `texture` and `sound` features.

## Tests (36 modules in `src/`, from `test_reach.txt`)

**Public reach only: 22 modules. They can move to `tests/` as they are.**
- `ddon-schema`:
  - inline in `catalog.rs`, `lib.rs`, `montage.rs`, `motion_list.rs`, `obj_collision.rs`, `quest_text.rs`, `render_target.rs`, `scheduler.rs`;
  - `effect_list/`, `gui_message/`, `material/`, `model/`, `msg_set/`, `stage_layout/`, `stream_request/`, `texture/`, `wave/`, `xfs/`, `zone/`, `tbl2/tests.rs`.
  - Their "private" flags in the raw output are `pub use` re-exports such as `xfs::Class` and `zone::Grid`.
- `ddon-container/src/lib.rs` and `ddon-explorer/src/lib.rs`, inline.
- `ddon-cli/src/lib.rs`: 11 tests through `run`, already outcome tests. `docs_check/tests_read.rs`: public, moves with B.

**Private reach: 14 modules.**

| Module | Reaches | Behaviour or structure | Route |
|---|---|---|---|
| `collision/tests.rs`, `effect_anim/tests.rs`, `sound_bank/tests.rs`, `sound_request/tests.rs` | `stream::Reader` (pub(crate)), `record::size` (private) | partly structure: they assert `size(&NODE_QUAD) == 0x70` | Assert the record widths through the public `field_table(layout)` (the last row's offset plus width), and build inputs with the public writer |
| `record.rs` inline | `Reader`, `Writer`, `field_rows`, `size`, `stream` | structure (the record engine's internals) | Through a class that uses records (`sound_bank` read and write round trip, `field_table`), or keep one module with a `// Kept:` reason (035 SC10 form) |
| `float.rs` inline | `array` (pub(crate)) | private helper | Through a model whose floats round-trip through serde (an `export` document) |
| `bytes.rs` inline | `#[serde(with = "super")]` | private serde adapter | Through a public type carrying bytes (a wave document's JSON) |
| `effect_provider.rs` inline | `ELEMENT` (private const) | structure | Through `field_table` |
| `tbl2/tests_embedded.rs`, `tests_variable.rs` | `f`, `list` (private builders) | helpers only; behaviour is public | Move the builders into the test file |
| `ddon-explorer/src/dti.rs` inline | `TABLE` | structure (table contents) | Through `class_of`/`extension_of`; the `--check` generator test owns the table |
| `docs_check/tests.rs` | `diff::{agree, Agreement}` | 1 case table on a private function | In the tool crate, through `compare` with pages whose types differ |
| `xtask/src/coverage.rs`, `sizes.rs`, `tbl2/tests.rs`, `tbl2/tests_embedded.rs` | private fns of a binary crate | mixed | As here: xtask keeps a few with reasons, or splits a `lib.rs` so `tests/` drives `run` (this repository's xtask has `tests/command_test.rs`) |

**Caveat.** This repository still has `mod tests` in `src/` in 537 files (`git grep -c 'mod tests' -- 'crates/*/src/**.rs'`). Its enforced rule is about *reach* (no whitebox, 035 SC3/SC10), not file location. Moving all tests to `tests/` is the user's stricter rule for the explorer; it is not a fact about this repository.

## Rust rules (Q4)

**Already present in the explorer:**
- clippy all and pedantic, with `unwrap_used` and `panic` denied, `expect_used`, `allow_attributes`, `cognitive_complexity` and `too_many_lines`;
- `unsafe_code` forbid and `unreachable_pub`;
- `clippy.toml` thresholds;
- the 800-line pin (`xtask/src/sizes.rs`);
- typed errors through thiserror: no `Result<_, String>` was found (`rg -c`, 0 hits).
- The cast lints stay **on**, which is stricter than here (here they are allowed). 28 casts carry reasoned `#[expect]`.

**To port:**
- **Lints, as they are:** `panic_in_result_fn`, `unwrap_in_result`, `unreachable`, `print_stdout`, `impl_trait_redundant_captures`.
- **ast-grep rules, as they are** (path globs adjusted): `no-wide-tuple-parameter`, `no-deref-impl`, `no-non-exhaustive`, `no-env-mutation`, `no-sleep-in-test`, `no-wall-clock-assert-in-test`, `no-fixed-temp-in-test`, `no-rpit-outlives-bound`.
- **ast-grep rules, adapted:**
  - `no-string-refusal`: the explorer has `Refused::Layout(&'static str)` (`pc32/motion.rs:53`), a string reason that the rule refuses. Make it an enum of reasons.
  - `no-raw-println-in-core`, aimed at `ddon-formats`; or rely on `print_stdout`.
  - `no-address-default`, aimed at offset fields.
  - `no-bare-tempfile`, if a scratch helper is added.
- **ast-grep rules, not portable:** `name-literal-join`, `comparator-partial-forms`, `no-model-client-from-path`, `no-unseen-command-setting` (tied to this repository's process runner).
- **Unverified:** `std-assert-matches` and `std-trim-affix` may need nightly features; the explorer is on stable.
- **Guards:** the purity scan and the `layers` manifest check, as in core's `architecture_test`.

## Docs (package F)

**README** (about 40 lines, like this repository's 42):
1. what it is (one paragraph);
2. install and build;
3. the commands in one table, linking the CLI reference;
4. the library in one example;
5. documentation links;
6. licence.

No counts, task ids or "today".

**`docs/` with `zensical.toml`:**
- **Tutorials:** "Extract and export your first archive".
- **How-to:**
  - point the explorer at a client folder;
  - extract archives;
  - convert textures;
  - convert sounds;
  - export and import a resource;
  - verify a client;
  - add a resource class;
  - write documentation (the writing contract, adapted).
- **Reference:**
  - `cli.md`;
  - `xtask.md`;
  - `document-format.md` (the JSON and YAML shape);
  - `formats.md` (each class: extension, layouts, refusals);
  - `environment.md` (`DDON_CLIENT_DIR`);
  - `documentation-style.md`;
  - `glossary.md`.
- **Explanation:**
  - `layouts.md` (PC 32-bit and PS4 64-bit, fail closed byte for byte);
  - `rewriting-an-archive.md` (what survives of `recompression.md`).
- **Explanation, arc42 under `explanation/architecture/`:**
  - `index` (goals);
  - `02-constraints` (Windows first, no unsafe, no game files);
  - `03-context` (client folder in, files out);
  - `05-building-blocks` (the table above and its guards);
  - `08-concepts` (Layout, field tables, fail closed);
  - `09-decisions` (crate split, the zlib fork, the embedded key);
  - `10-quality`;
  - `11-risks`.
- **`status.md`:** the per-class round-trip counts, dated: everything the README lists today.

## Proposed `AGENTS.md` additions (text)

```
## Architecture
- `ddon-formats` is the domain: the client's containers and resources, their models, readers,
  writers and conversions. It reads no file, starts no process and reads no environment
  variable; its architecture test fails on `std::fs`, `std::process`, `std::env`, walkdir or
  rayon. Inputs arrive as bytes, outputs leave as bytes.
- `ddon-client-explorer` is the composition root: arguments, the client folder, files in and out.
  A trait is a port only with two real implementations or an inversion the layers need.
- Development tooling (docs checks, generators, gates) lives in `xtask` or `tools/`, never in a
  crate users ship. A generator is an xtask command with `--check`, never a script.
- A new format is a module of `ddon-formats`, not a crate. A crate boundary needs a reason:
  a different kind (pure, adapter, root), a dependency the domain must not carry, or a rebuild cost.
- Third-party code is a dependency (crates.io, or a git dependency on a fork), never a source
  copy in this repository.

## Writing
- A comment or doc string states what the code does and what the data is, as it is now. It
  never names the project or tool a fact came from, a task, plan, phase or package id (E3C,
  plan-…), a ruling, a date, a count of files measured, or how a finding was made. A layout
  cites its source by the header or the function that defines it (`rMaterial.h`,
  `cTextData::load`).
- Domain words, not provenance: "the member's offset in memory", not "DWARF's member offset".
- Counts live in `docs/status.md` with their run's date; the README is an entry point.
- History stays in git and the issue tracker; `docs/` holds no research logs.

## Tests
- Tests live in each crate's `tests/` and drive its public API. No `#[cfg(test)] mod tests`
  in `src/`. A private item is never made `pub` for a test; test the public entry that uses it.
```

## Packages (disjoint files)

| Pkg | Files | Content | Waits for |
|---|---|---|---|
| A, EXPLORER-HYGIENE-1 | `typos.toml`, `.github/workflows/ci.yml`, `xtask/src/main.rs`, `xtask/src/dti.rs` (new), `scripts/`, `crates/ddon-explorer/src/dti_table.rs` (header line), `docs/research/`, `vendor/`, `Cargo.toml`, `Cargo.lock`, `deny.toml`, `AGENTS.md`, `README.md` (interim cut of ids), `crates/ddon-container/src/cipher_key.rs`, `crates/ddon-explorer/src/lib.rs`, `crates/ddon-cli/tests/conformance.rs`, `xtask/src/tbl2*.rs` comments | A6, A7, A8, W5, W8 (non-schema), W9 (xtask), W15, the AGENTS.md text, the zlib fork | none. The fork repository must exist on GitHub first (the user's action) |
| B, EXPLORER-DOCS-CHECK-OUT-1 | `crates/ddon-cli/src/docs_check*`, `crates/ddon-cli/src/fields.rs`, `crates/ddon-cli/src/lib.rs`, `crates/ddon-cli/Cargo.toml`, `tools/ddon-docs-check/` | A1, A2, W1, W10; its tests in `tools/ddon-docs-check/tests/` | A (root `Cargo.toml`) |
| C, EXPLORER-SCHEMA-CLEAN-1 | `crates/ddon-schema/**` | W2-W4, W6, W7, W11-W13 in schema; T1 and T2 for schema; `Refused` reason enum | **E3G-CLASSES** merged |
| D, EXPLORER-LAYOUT-1 | every crate directory, root `Cargo.toml` | A3-A5: merge into `ddon-formats` and `ddon-client-explorer`; move container and explorer tests to `tests/` | B and C |
| E, EXPLORER-GUARDS-1 | `Cargo.toml` lints, `.ast-grep/`, `sgconfig.yml`, `xtask/src/main.rs` lint step, the architecture test | R1-R3 | D (rule globs follow the layout) |
| F, EXPLORER-DOCS-1 | `README.md`, `docs/**`, `zensical.toml` | D1, W14 | D (the building blocks page describes the final crates) |

## Not verified

- Whether `fields --format md` has any consumer besides the client docs. This decides A2.
- That the fork's tag name and GitHub org are as proposed. That `cargo deny`'s `allow-git` is the only `deny.toml` change needed.
- Whether `std-assert-matches` and `std-trim-affix` work on stable Rust.
- The exact line counts behind W12 (~90 is the `spec/oracle` term count of the broad scan, which also includes `typos.toml` and IDA/ELF terms).
- `test_reach.py` resolves names, not paths. A same-named item in two modules may be misjudged; I checked the flagged cases by hand above.
