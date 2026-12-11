Slots: none.

# Brief: plan-E2-SCHEMA: the schema conventions, the generic rTbl2 and XFS, `verify` per class (037 B3)

Role: implementer, plan-E2-SCHEMA. Time box: 3 hours. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

## Where you work

- **Only** in the explorer's worktree `D:/ddon-client-explorer-wt/e2-schema` (branch `e2-schema`, made from `main`). Never modify `C:/ddon-dwarf-reconstructor-rust` or `D:/ddon-client-explorer` (the main checkout), and never push: the coordinator merges your branch into `main`.
- That repository's rules are its `AGENTS.md`. Read it first and follow it. Its gate is `cargo xtask check`.
- **This is not the reconstructor's process** (the user, 2026-11-30). There are no receipts, trains, corpus or golden. The checks are unit tests (rstest case tables, synthetic files the schema writes) plus conformance tests on the real client folder, `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`. That folder holds the loose resource files beside the archives, and a test reports `unavailable` without it. If a hook of the reconstructor asks for a receipt, answer with your handoff.
- **The architecture and engineering practices are the reconstructor's** (the user, 2026-11-30), as the explorer's AGENTS.md states them. Facts come from the reconstructor, never a code dependency.

## The work (the scope's E2)

The scope: `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe section C:/ddon-dwarf-reconstructor-rust/specs/031-hybrid-reconstruction/research/scripts/explorer-scope-0/scope.md 'The phases'`, with `'The prototype's results'` (rTbl2's `rAIPawnOrder` was prototyped) and `'The CLI's modes and crates'`.

1. **The conventions in `ddon-schema`,** which E3's class batches will follow:
   - a `Layout` argument for the PC 32-bit and PS4 64-bit widths;
   - serde on every type;
   - a field-table export (each field's name, type, offset and width), for the docs check and the "schema beside values" view.
   Document them in the crate's docs.
2. **The generic rTbl2:** 160 classes; the census in `C:/ddon-dwarf-reconstructor-rust/resources/format-census.txt` and the client docs' class pages in `D:/ddon-data-s2/docs` name them and their element classes. Each element's fields come from a cited source: the class page, the golden's `load`/`save` bodies, or DWARF.
3. **The generic XFS** (MtSerializer): 22 classes, both widths, with the writer's layout pass. The reconstructor's harness does the same walk in `crates/reconstructor-harness/src/xfs.rs` and `xfs/` (about 1,650 lines with tests): port its logic as facts, with no dependency on it.
4. **`verify <rom>` per class** for the loose files, with a report like the census's: files read, files round-tripped, and the first differing byte. Put the subcommand in its own module, with one registration line in `main.rs` (E1 adds `extract` and the archive `verify` beside it; share one `verify` command with a per-kind report if that reads better, and say so in your handoff).

## Done

- rTbl2 and XFS round-trip every file of 10 classes each in the conformance test, with the counts.
- `verify` reports per class.
- `cargo xtask check` passes, and the commits are signed on `e2-schema`.
- Your final message: what works, the counts, the crates added (with version and licence), and what is left.
