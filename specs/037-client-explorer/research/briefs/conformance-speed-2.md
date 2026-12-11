Slots: none.

# Brief: plan-CONFORMANCE-SPEED-2: the conformance tests that still walk files one at a time, cut (037 B2051)

Role: implementer, plan-CONFORMANCE-SPEED-2. Backlog B2051 (037). Size M. Time box: 2.5 hours. At 2.25 hours, commit, write the handoff and end. Push nothing.

IDA: none.

Usage: land speed comes first. Every explorer package's `cargo xtask check` with `DDON_CLIENT_DIR` set runs the release conformance suite, and it still costs 34 to 48 minutes per package today:

| package | conformance |
|---|---|
| SCENERY-READ-1 | 2,022 s |
| RESOLVE-1 | 2,246 s (whole check) |
| EVENT-LIST-1 | 2,866 s |

CONFORMANCE-SPEED-1 (B2045, merged as 188c7e5) parallelised the loose-file test's PC → PS4 → PC step. Its handback names what still walks files one at a time:

- `conformance/shader.rs`: 980 to 1,513 s in the suite, no rayon;
- `conformance/stage.rs` and `conformance/model.rs`;
- the loose-file test's first half, `verify::verify` in `crates/ddon-cli/src/verify.rs`, which is product code.

libtest runs the tests side by side on one rayon pool, so a test's wall in the suite is not its own cost.

## Where you work

The lane `D:/ddon-client-explorer-wt/stage-readers-1`. SCENERY-READ-1 is merged as 23a68b7, and the lane's target was cleaned, so the first build is cold. Start with `git -C D:/ddon-client-explorer-wt/stage-readers-1 switch -c conformance-speed-2 main`. Build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/stage-readers-1`. Scratch goes under your agent worktree's `target/scratch/conformance-speed-2/`. The explorer's `AGENTS.md` binds you.

## Do

1. **Measure first:** each conformance test alone, in release with the client folder and `--test-threads 1`, one run per test. Write the table, slowest first, under your scratch, with the board's agents running beside you.
2. **The cut:** each test whose solo wall is minutes, slowest first: `shader.rs`, then `stage.rs`, `model.rs`, and `verify::verify` if it is one of them. Each walks its files in parallel (rayon, already a dependency), with the same verdicts:
   - every file's outcome collected;
   - the same assertion messages;
   - failures sorted by path, so the output is deterministic.

   `verify::verify` is product code: its output order must not change. If parallel collection changes it, sort before printing, and keep its CLI tests green.
3. **Tests:** no verdict may change. For each cut test, plant a failure on one file and check that the parallel run names that file, as the serial run does.
4. **Measure again:**
   - each cut test alone, before and after;
   - the whole suite's wall, before and after, on a machine about as loaded as in step 1 (say if it was not).

## Files

`crates/ddon-cli/tests/conformance/**` and `crates/ddon-cli/src/verify.rs`, nothing else.

Running beside you:
- SHADER-PICK-1 (core-1) adds a shader conformance family, so you may meet it at merge: keep your change inside each test's walk;
- COLLISION-GLTF-1 (font-read-1);
- MOTION-RELAYOUT-1 (model-vertex-1).

## Gates

The explorer's `cargo xtask check` with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`. Commits signed.

## Done

- step 1's table;
- the cuts with their plants;
- each test's and the suite's walls before and after;
- `cargo xtask check` green;
- the tip, merged with main or with `merge-tree` clean against it;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/conformance-speed-2/handoff.md`.
