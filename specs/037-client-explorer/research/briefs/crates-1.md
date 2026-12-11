Slots: none.

# Brief: plan-CRATES-1: ddon-schema renamed ddon-client, ddon-container folded in, ddon-explorer split (037 B29)

Role: implementer, plan-CRATES-1. Time box: 3 hours. At 2.75 hours, commit the steps that are done and end with a handoff.

IDA: none.

Usage: the user's order for 037 puts the GUI first (B39), and every GUI package (TOC-1, MEDIA-1, GUI-0) waits on this crate layout (EXPLORER-DESIGN-1 §4, §5 step 4). Its docs_check part is already done (DOCS-CHECK-XTASK-1, 0d49bfe). No output changes: this is a move.

## Where you work

The kept explorer worktree `D:/ddon-client-explorer-wt/core-1`, on a new branch: `git -C D:/ddon-client-explorer-wt/core-1 switch -c crates-1 main` (main 5112e79). Its target/ on D is warm; before the first build check `df -h /d`, and if D has 20 GB free or less, build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/core-1` instead. Scratch goes under `C:/ddon-dwarf-reconstructor-rust/target/scratch/crates-1/`. The explorer's `AGENTS.md` (Architecture, Writing, Tests, Coverage, Never) is binding. Comments state what the code is now, with no reference to the reconstructor, task ids or provenance; the game's own function names are domain words. Dev tooling lives in xtask. Tests drive public entries. Never push; never write into the client folders.

TEXTURE-IMPORT-1 may run beside you in `model-vertex-1` (the CLI's texture module and one new dependency). Whichever lands second redoes the mechanical rename over the other's new lines, so record each step's commands.

## The invariant

After every step: `cargo xtask check` passes, and conformance prints the same lines as before. Record the baseline first, at main, then compare after each step:

```
DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked --workspace -- --nocapture 2>&1 | rg '^conformance:' > <scratch>/conformance-<step>.txt
```

Sort each file before comparing, because the tests run in parallel. The only allowed difference is a test binary's name; no line's text changes. The generators also stay green: `cargo xtask tbl2 --check` and `dti --check` need their sources, so if those are not at hand, say `unavailable`, and `xtask/tests/dti.rs` and `schemas.rs` still pass.

## Do

Each step is one commit that builds. Put the mechanical commands in the commit message (`git mv`, and `sd -F` over `rg -l`) so that a rebase can run them again rather than resolve conflicts.

0. **The baseline:** `conformance-main.txt` at 5112e79, and the per-crate coverage lines from `cargo xtask coverage`.
1. **Rename ddon-schema to ddon-client** (78 files and 311 references name `ddon_schema`):
   - `git mv crates/ddon-schema crates/ddon-client`, and set the package name;
   - the root `Cargo.toml`'s members and `[workspace.dependencies]`, and ddon-cli's and xtask's manifests;
   - `extern crate self as ddon_client;` (lib.rs:40), and the derive's 22 `::ddon_schema::` paths (`ddon-client-derive/src/resource.rs`, `field_table.rs`);
   - every `ddon_schema` and `ddon-schema` in code and comments;
   - xtask's `TABLE` path (`xtask/src/tbl2.rs:22`) and the doc lines in `xtask/src/main.rs` and `tbl2/emit.rs`;
   - the ast-grep rule `document-types-through-model.yml`'s glob, which would otherwise stop finding its files without failing, and the paths in `.ast-grep/allow/*.txt`;
   - `Cargo.lock`: update the workspace's names once without `--locked`, and check that `git diff Cargo.lock` shows only the member renames.
   - Done when `rg -n 'ddon[-_]schema' crates xtask .ast-grep Cargo.toml` finds nothing.
2. **Fold ddon-container into `ddon_client::container`:**
   - move `archive, cipher, cipher_key, format, verify, zlib` to `crates/ddon-client/src/container/`;
   - the crate's `lib.rs` becomes `container.rs`, keeping its module doc, `ContainerError`, `slice_at` and the re-exports;
   - inside the moved files, `crate::` becomes `super::`;
   - the container's dependencies (adler2, binrw, blowfish, byteorder, flate2, modular-bitfield, zlib-bitexact-rs) move to ddon-client's manifest;
   - its tests go to `crates/ddon-client/tests/container_*.rs`; the `slice_at` table in `lib.rs`'s `#[cfg(test)]` moves to `tests/` too (it is `pub`), and its allowlist line goes;
   - `ddon_container::` becomes `ddon_client::container::` (17 files);
   - `ContainerError` stays its own type: merging the error types is out of scope.
3. **Split ddon-explorer:**
   - the DTI table (`dti.rs`, `dti_table.rs`) moves into the domain as `ddon_client::dti` (`DtiClass`, `class_of`, `extension_of`, `type_id_of`), and `cargo xtask dti` writes the new path (`xtask/src/dti.rs:16`, `xtask/tests/dti.rs:90`);
   - the rest becomes the adapter crate: `git mv crates/ddon-explorer crates/ddon-client-fs` (`ClientFolder`, `CLIENT_DIR_VAR`, `archive_paths`, the entry paths, `verify_archives`), and `ddon_explorer::` becomes `ddon_client_fs::` or `ddon_client::dti::` (22 files);
   - its archive conformance test stays in its `tests/`;
   - the new crate keeps 80% line coverage.
4. **Close:**
   - `rg -n 'ddon[-_](schema|container|explorer)\b' --glob '!Cargo.lock'` over the worktree finds nothing;
   - each crate's `description` says what it is now;
   - the README's command table and AGENTS.md need no change unless they name a crate.

If the time box ends after step 2, hand back steps 0-2 and leave step 3 for a follow-up package (CRATES-1b).

## Files

`Cargo.toml`, `Cargo.lock`, `crates/ddon-schema/**` → `crates/ddon-client/**`, `crates/ddon-container/**` → `crates/ddon-client/src/container/**` and `crates/ddon-client/tests/container_*.rs`, `crates/ddon-explorer/**` → `crates/ddon-client-fs/**` and `crates/ddon-client/src/dti*`, `crates/ddon-client-derive/src/{resource,field_table}.rs`, the `use` lines of `crates/ddon-cli/**` and `xtask/**`, `xtask/src/{tbl2,dti,main}.rs`, `xtask/src/tbl2/emit.rs`, `xtask/tests/dti.rs`, `.ast-grep/rules/document-types-through-model.yml`, `.ast-grep/allow/*.txt`.

The open branch `e3g-classes` (3dc55a2, never to be merged) keeps the old paths. That is expected: B21's redo reads it with `git show e3g-classes:<old path>`.

## Done

The tip with `cargo xtask check` green, and the sorted conformance lines identical to `conformance-main.txt` after each step (give the diff command and its empty output). Also give the per-crate coverage before and after, and the step commits with their commands, then the handoff. Hand back the tip; the coordinator reviews and merges.
