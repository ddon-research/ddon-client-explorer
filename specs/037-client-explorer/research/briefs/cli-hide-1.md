Slots: none.

# Brief: plan-CLI-HIDE-1: `ddon-cli` exposes only `run`, `Context` and `Failure`; its tests drive `run`; the rest of TEST-KIT-1's row moves (037 B2168, B2167's rest)

Role: implementer, plan-CLI-HIDE-1. Backlog B2168 (037), with B2167's rest. Size M. Time box: 2 hours 30. At 2 hours 15, commit and end with a handoff (`cut short: …` with what is left).

IDA: none.

## Why

**The user (2026-12-04):** "fix the architecture in 037 first so we are prepared for publishing the library. Then move on to the GUI." This is LIB-API-0's package 7 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/lib-api-0/packages.tsv`, row 7): `ddon-cli` exposes only `run`, `Context` and `Failure`; its tests drive `run`; the converters live in `ddon-export`.

**TEST-KIT-1** is merged on explorer main (191de21; handoff `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/test-kit-1/handoff.md`): the `ddon-client-test` kit, the pure-format conformance rows in `ddon-schema`, the runner over every crate's suite. **Its rest is this package's:**
- ddon-cli's conformance families still mix in rows that need archive access (they belong in `ddon-client`'s suite) or an export route (in `ddon-export`'s);
- ddon-cli's other tests still call library modules besides `run`.

**The count:** moves none. PUBLISH-READY-1 (B2169) and GUI-0 (B2155) follow.

## Do

1. **Measure:** the test count per crate on main (TEST-KIT-1's `list.py`), and ddon-cli's public items (`cargo public-api` or the `xtask/public-api` listing).
2. **The rows:** archive rows to `ddon-client/tests/conformance`, export rows to `ddon-export/tests/conformance`, with the kit as their dev-dependency; ddon-cli's suite keeps only rows that drive `run`.
3. **The surface:** ddon-cli's `lib.rs` exposes `run`, `Context` and `Failure`; the re-exports LIB-SPLIT-1 and -2 left for the old paths go, each caller moved to `ddon-export` or `ddon-client`; any converter still in ddon-cli moves to `ddon-export`.
4. **The proof:** test count before equals after (moved, none lost); the conformance stages pass as on main; the public-API listing of ddon-cli is the three items.

## Where you work

- **The lane:** `D:/ddon-client-explorer-wt/model-vertex-1`: `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c cli-hide-1 main`, main at b2171b5 or later.
- **Disk:** D: had 139 GB free after TEST-KIT-1. Stop and hand back if D: falls under 60 GB. Before you hand back: `cargo clean --profile dev` and `--profile release`, and remove `target/llvm-cov-target`.
- **Memory:** `CARGO_BUILD_JOBS=12`; one heavy gate at a time.
- **The explorer's `AGENTS.md` binds you:** comments state what the code is now, with no references to the reconstructor or its packages; development tooling stays out of the product crates; tests drive the public API, in `tests/` as rstest tables; no `unwrap`, no `#[cfg(test)]` in `src/`; public items documented.
- Files the handoff cites are committed under `specs/037-client-explorer/research/cli-hide-1/` on your agent worktree's branch.

## Gates

| Gate | Seconds |
|---|---|
| The workspace tests | about 100 warm, 450 cold |
| `cargo xtask conformance stage stage_deps model archive` | about 220 |
| The xtask's `check` | about 820 |

- Commits are signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand outside your lane's `target/`.

## Done

- The rows moved, ddon-cli's surface at three items, the test counts before and after, the tip holding main (`git merge-tree --write-tree main HEAD`), the handoff with each gate's seconds and D:'s free space; `done = "B2168 B2167"`.
