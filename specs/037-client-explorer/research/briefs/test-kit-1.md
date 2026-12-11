Slots: none.

# Brief: plan-TEST-KIT-1: one dev-only `ddon-client-test` kit of fixtures, fakes and conformance helpers (037 B2167)

Role: implementer, plan-TEST-KIT-1. Backlog B2167 (037). Size M. Time box: 2 hours 30. At 2 hours 15, commit and end with a handoff (`cut short: …` with what is left).

IDA: none.

## Why

**The user (2026-12-04):** "fix the architecture in 037 first so we are prepared for publishing the library. Then move on to the GUI." The architecture cut is LIB-API-0's packages (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/lib-api-0/packages.tsv`, row 6). LIB-SPLIT-1 and LIB-SPLIT-2 are merged on explorer main (715a939): `ddon-export` holds the document, sound, texture, font and model routes, with a `MemorySink` and a counting source in its model rows (`crates/ddon-export/tests/model.rs`). GUI-0 (B2155) waits on this package.

**Package 6, as LIB-API-0 cut it:** `ddon-client-test`, a dev-dependency only. `tests/support`, the conformance support and the four fixtures move in. The format conformance rows move from `ddon-cli/tests` to `ddon-schema`'s tests, with `ddon-client-fs` and `ddon-client-test` as dev-dependencies. Add a `ByteSource` conformance suite. The check: the test count before equals the count after, and `ddon-cli`'s tests drive `run` only.

**GUI-PREP-1 adds two rows** (`research/gui-prep-1/gaps.tsv` rows 12 and 13):
- a synthetic client builder: archives through the ARC writer, loose files and a versionlist, all in memory;
- a counting `ByteSource` that counts bytes and reads per archive. Fold in the one in `ddon-export`'s model rows rather than keeping two.
- `cargo xtask conformance` takes its families from any crate's tests, so `ddon-gui`'s rows can run under `DDON_CLIENT_DIR`.

**The count:** moves none. It is package 6 of the cut; CLI-HIDE-1 (B2168) and GUI-0 (B2155) follow.

## Do

1. **Measure first:** the test count per crate on main (`cargo nextest list` or `cargo test -- --list`), kept in the handoff.
2. **The kit:** a new `crates/ddon-client-test` (`publish = false` until PUBLISH-READY-1 decides, a dev-dependency only), holding the fixtures, the fakes, the synthetic client builder and the counting source.
3. **Move the rows:** the format conformance rows go to `ddon-schema`'s tests; `ddon-cli`'s tests keep only what drives `run`.
4. **The runner:** `xtask conformance` finds families in any crate's tests.
5. **A `ByteSource` conformance suite:** one table that every source (`MemorySource`, the fs source, the counting wrapper) passes.
6. **The proof:** the test count before equals the count after (rows moved, none lost), and the conformance stages pass as on main.

## Where you work

- **The lane:** `D:/ddon-client-explorer-wt/model-vertex-1`: `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c test-kit-1 main`, main at 715a939 or later.
- **Disk:** D: had 139 GB free after LIB-SPLIT-2. Stop and hand back if D: falls under 60 GB. Before you hand back: `cargo clean --profile dev` and `--profile release`, and remove `target/llvm-cov-target`.
- **Memory:** `CARGO_BUILD_JOBS=12`; one heavy gate at a time.
- **The explorer's `AGENTS.md` binds you:** comments state what the code is now, with no references to the reconstructor or its packages; development tooling stays out of the product crates; tests drive the public API, in `tests/` as rstest tables; no `unwrap`, no `#[cfg(test)]` in `src/`; public items documented.
- Files the handoff cites are committed under `specs/037-client-explorer/research/test-kit-1/` on your agent worktree's branch.

## Gates

| Gate | Seconds |
|---|---|
| The workspace tests | about 250 warm, 450 cold |
| `cargo xtask conformance stage stage_deps model archive` | about 170 |
| The xtask's `check` (deny and ast-grep included) | about 310 to 715 |

- Commits are signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand outside your lane's `target/`.

## Done

- The kit, the rows moved, the runner and the `ByteSource` suite; the test counts before and after; the tip holding main (`git merge-tree --write-tree main HEAD`); the handoff with each gate's seconds and D:'s free space at the end; `done = "B2167"`.
