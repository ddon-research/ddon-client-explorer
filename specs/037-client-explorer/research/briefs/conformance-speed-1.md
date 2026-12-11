Slots: none.

# Brief: plan-CONFORMANCE-SPEED-1: the explorer's release conformance suite cut, starting with its slowest test (037 B2045)

Role: implementer, plan-CONFORMANCE-SPEED-1. Backlog B2045 (037). Size S-M. Time box: 2 hours. At 1.75 hours, commit, write the handoff and end. Push nothing.

IDA: none.

Usage: land speed comes first, and every explorer package's `cargo xtask check` with `DDON_CLIENT_DIR` set runs the release conformance suite:

| package | conformance |
|---|---|
| FRAMED-2 | 3,287 s |
| TEXTURE-RESOLVE-1 | 3,966 s |
| EDIT-COLOR-APPLY-1 | 2,815 s |
| FRAMED-2's suite run in parallel | 2,171 s |

`every_loose_file_of_a_known_class_round_trips` finishes last. Its PC to PS4 to PC step walks the files one at a time: by FRAMED-2's measure, about 30 of the test's at most 36 minutes.

## Where you work

Your lane `D:/ddon-client-explorer-wt/stage-readers-1` (FRAMED-2 merged as d1a9e95): `git -C D:/ddon-client-explorer-wt/stage-readers-1 switch -c conformance-speed-1 main`, the same `CARGO_TARGET_DIR`. Scratch under your agent worktree's `target/scratch/conformance-speed-1/`.

## Do

1. **Measure first:** one release conformance run with the client folder, each test's wall from the harness's own timing (`--report-time` on nightly libtest, or a timer around each test's body that you remove after). Write the table, slowest first, under your scratch. Say what else ran on the machine (the board's agents) beside the numbers.
2. **The cut:** the PC to PS4 to PC step of `every_loose_file_of_a_known_class_round_trips` runs over the files in parallel, as the other loose-file tests do (rayon, already a dependency if they use it), with the same verdicts: every file's outcome collected, the same assertion messages, and the failures sorted by path so the output is deterministic. Then the next slowest test, if one stands above 10 minutes and has the same one-at-a-time shape; name the rest in the handoff.
3. **Tests:** the verdict must not change. Plant a crossing that fails on one file and see the parallel run name that file, as the serial one does.
4. **Measure again:** the same run, the suite's wall and the test's wall before and after, on a machine as loaded as step 1's (say if it was not).

## Files

`crates/ddon-cli/tests/conformance/**` (the loose-file test and whatever helper it calls), and only that. Running beside you: RESOLVE-1 (core-1; adds `conformance/dependencies.rs` and a `families!` line, so you may meet it at merge), FONT-EXPORT-2 (font-read-1; may add a `conformance` row), STAGE-STREAM-2 (nav-read-1; `conformance/stage.rs` and the ratchet in `conformance/main.rs`). Keep your change inside the loose-file test's own code.

## Gates

The explorer's `cargo xtask check` with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`. Commits signed.

## Done

Step 1's table; the cut with its plant; the suite's and the test's walls before and after; `cargo xtask check` green; the tip, merged with main or `merge-tree` clean against it; the handoff with the next slowest tests named.
