Slots: none.

# Brief: plan-DOCS-CHECK-XTASK-1: `docs-check` moves from ddon-cli to xtask (037 B53)

Role: implementer, plan-DOCS-CHECK-XTASK-1. Time box: 1.5 hours. At 1.25 hours, commit and end with a handoff.

IDA: none.

## Why

The user, 2026-12-01: "Why do we still have this docs_check module directly in ddon-cli? ... What is it used for?" `docs-check` (`crates/ddon-cli/src/docs_check.rs` and `docs_check/`, about 1,750 lines, pulldown-cmark) compares the schema's field tables with the client docs' class pages and their headers in the private data repository: a check for whoever maintains the docs, never for a user of the CLI. The explorer's AGENTS.md: development tooling lives in `xtask` or `tools/`, never in a crate users ship. This is CRATES-1's fourth part, pulled ahead of it.

## Where you work

The kept explorer worktree `D:/ddon-client-explorer-wt/core-1` (its target/ on D is warm), on a new branch: `git -C D:/ddon-client-explorer-wt/core-1 switch -c docs-check-xtask-1 main` (main be98c81, MOD-PACK-1 merged). The explorer's `AGENTS.md` is binding; its gate is `cargo xtask check`. Comments state what the code is now, with no reference to the reconstructor, task ids or provenance; tests in `tests/` (xtask's own test layout where xtask has one). Never push; never write into the client or data folders.

## Do

1. Move the command to `cargo xtask docs-check --docs <dir> [--sources <dir>] [--json]`, with the same output and exit codes; ddon-cli loses the `docs-check` subcommand, its module, its tests and the pulldown-cmark dependency. What docs-check needs from ddon-cli (`fields`' `TableForm`, `verify::Files`) moves to the library crate it belongs in or is reached through a public API; never copied. `fields` stays in the CLI (a user command).
2. The tests move with it (lib.rs's docs_check rows and `docs_check/tests*.rs`), still driving the command's entry.
3. Run it on `--docs D:/ddon-data-s2/docs --sources D:/ddon-data-s2` (read-only) before and after: the same disagreement count (131 at TEXTURE-1; say the number you see on main first).
4. README and AGENTS.md command lists updated.

## Done

The tip with `cargo xtask check` green, the before and after counts, and the handoff. Hand back the tip; the coordinator reviews and merges.
