Slots: none.

# Brief: plan-LIB-API-1: the manifests, the API docs and the cut's guards (037 B2162, B2163)

Role: implementer, plan-LIB-API-1. Backlog B2162 and B2163 (037). Size M (two S packages). Time box: 2 hours 30. At 2 hours 15, commit and end with a handoff.

IDA: none.

## Why

**The user's direction (2026-12-04):**
- a publishable season 2 client library with a clean cut: "a clean -api module, -impl module and a -test module ... the library surface, schema surface and cli and gui surfaces";
- "Rust API docs generation";
- the cut lands before any GUI package.

**The plan is LIB-API-0's** report: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/lib-api-0/report.md`, with `cut.tsv`, `practices.tsv` and `packages.tsv` beside it. The user's rulings are in `decisions.md` there. This package is its packages 1 and 2, the two that can start while other lanes run.

**The count:** moves none of 037's counts.

## Do

1. **B2162, LIB-API-1:**
   - **Manifests:** licence MIT, a LICENSE and README per crate, `include` lists, and the docs.rs metadata (all features, `--cfg docsrs`, Windows and Linux targets).
   - **rustdoc lints:** `missing_docs`, `rustdoc::broken_intra_doc_links` and `rustdoc::private_intra_doc_links`, in `[workspace.lints]`.
   - **`cargo xtask doc`:** `cargo doc -D warnings --all-features`, then `cargo test --doc`, run in `xtask check` and in ci.yml.
   - **A crate example per library crate,** as a doc test.
   - **`cargo package --list`:** before and after, per crate.
   - **No `rust-version` and no versions on path dependencies yet.** Those are PUBLISH-READY-1's.
2. **B2163, LIB-GUARD-1:**
   - **The allowed edges:** an xtask test over `cargo metadata` checks each crate's dependencies against the allowed-edges table in `cut.tsv`. It fails naming the edge, and a planted edge fails it.
   - **Dependency bans:** `deny.toml` bans with `wrappers` keep each heavy dependency in its adapter. Verify the `wrappers` semantics first; LIB-API-0 did not.
   - **Pure crates:** a per-crate `clippy.toml` refuses fs, env and process calls in the pure crates (`disallowed-methods`).
   - **Public API:** committed snapshots, through `cargo public-api` if it installs as a pinned tool, else an rg-based list. Say which.
   - The guards cover the crates as they are now. The splits that follow (SCHEMA-SPLIT-1 and the rest) extend the table.

## Where you work

- **The lane:** the explorer is its own repository. Use the idle lane `D:/ddon-client-explorer-wt/core-1`: `git -C D:/ddon-client-explorer-wt/core-1 switch -c lib-api-1 main` (main is c853551 or later).
- **Build on D:** use the lane's own `target/` on D, with no `CARGO_TARGET_DIR`. Stop under 60 GB free.
- **Files and handoff:** anything the handoff cites is committed under `specs/037-client-explorer/research/lib-api-1/` on your agent worktree's branch.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - tests go in `tests/`, as rstest tables;
  - no `unwrap`, no `#[cfg(test)]` in `src/`.
- **Other lanes:** STAGE-2, RENDER-0 and TOC-1 run beside you. Touch manifests, `deny.toml`, `clippy.toml`, xtask and ci.yml, and crate docs only. Merge main before you hand back.

## Gates

| Gate | Seconds |
|---|---|
| The guard rows and their plants | under a minute |
| `cargo xtask doc` | measure it |
| The xtask's `check` | about 320 to 810 |

- Commits are signed. Push nothing; never publish, never `cargo publish`. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- the manifests, docs build and lints, with `cargo package --list` before and after;
- the guards with their plants;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/lib-api-1/handoff.md`, with each gate's seconds.
