Slots: none.

# Brief: plan-CONFORMANCE-SPLIT-1: the conformance test split into one file per class family (037 B50)

Role: implementer, plan-CONFORMANCE-SPLIT-1. Time box: 1.5 hours. At 1.25 hours, commit and end with a handoff.

IDA: none.

Usage: 037 runs beside 036 by the user's order. Every category branch today conflicted in one file; this removes that cost for every later branch.

## Where you work

The kept explorer worktree `D:/ddon-client-explorer-wt/core-1` (its target/ on D is warm), on a new branch from the explorer's main: `git -C D:/ddon-client-explorer-wt/core-1 switch -c conformance-split-1 main` (main has every category and MOD-GMD-1, MOD-REFS-1 merged; check `git -C D:/ddon-client-explorer log -1 main`). Work only there, with absolute paths; never push. Scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/conformance-split-1/`. The explorer's `AGENTS.md` is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build).

The user's rules, as they stand in that AGENTS.md: comments state what the code is now, with no reference to the reconstructor, task ids or provenance; dev tooling lives in xtask; shared behaviour through traits, generics and macros rather than per-class copies; tests in `tests/` against the public API.

No other explorer branch is open while you work: this is the window the split needs.

## Why

`crates/ddon-cli/tests/conformance.rs` is one file every category package edits (its `VERSIONED` list, its per-family tests), so every second branch merge conflicted there on 2026-12-01 (SNGW-1, TEXTURE-1 twice, STAGE-1, MOTION-1, SHADER-1).

## Do

1. Record the current conformance run's per-test counts on main (release), as the before.
2. Split it into `crates/ddon-cli/tests/conformance/` with one file per class family (tbl2, text, sound, effect, motion, model, xfs, stage, texture, shader, and any other family the file holds), a shared helper module for the walk, the round trip, the crossing and the version status, and `main.rs` (or the test target's root) declaring them. Each family's entry in a version list moves into its family's file, so a new class touches only its family's file (a registry the families add to, rather than one shared list, if the current list is shared).
3. The same tests, the same names where they make sense, and the same counts: the after-run's per-test counts equal step 1's, byte for byte in what they report.
4. Keep the 800-line pin per file.

## Done

The tip with `cargo xtask check` green, the before and after counts side by side in the handoff, and the new layout's file list. Hand back the tip; the coordinator reviews and merges into the explorer's main.
