Slots: none.

# Brief: plan-CONFORMANCE-GATE-1: the explorer's package gate without the whole-client suite (037 B2089, step 2)

Role: implementer, plan-CONFORMANCE-GATE-1. Backlog B2089 (037). Size M. Time box: 100 minutes. At 90 minutes, commit and end with a handoff.

IDA: none.

## Why

The user, 2026-12-03: "what the heck is "65-minute conformance"? This didn't exist before. You produced something that artificially slows us down. Have a researcher investigate this and get rid of the waste. We were progressing at great speeds before."

Every explorer package ran `cargo xtask check` with `DDON_CLIENT_DIR` set, and that runs the whole-client conformance suites in release: 140 tests, 4,080 s on 2026-12-03 (EDIT-COLOR-APPLY-2's gate, 73 minutes for a package whose own rows run in seconds). MOTION-IMPORT-NODES-1's own proof, 33 unit rows and the five `motion_relayout` conformance rows, passes in 2 s in a built debug binary; its gate ran 35 minutes without reaching them. `verify` reads every file of every read class and writes it back byte for byte in 85 s. The rule this restores: a suite that walks the whole client is a milestone run, never a package's gate; a package proves itself with its own rows.

A researcher is judging every conformance test now (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/briefs/conformance-waste-1.md`; its outputs `research/conformance-waste-1/tests.tsv` and `report.md`, due about 22:05Z). Step 1 below does not wait for it. Step 2 is its change list, which the coordinator sends you by message.

## Where you work

The explorer is its own repository. Your code lane is `D:/ddon-client-explorer-wt/core-1`, on branch `conformance-speed-3` at 6cc54ff, holding the uncommitted edits of a paused package (`xtask/src/check.rs`, `xtask/src/main.rs`, `xtask/tests/check.rs`: a `--families` package mode for the check; `crates/ddon-cli/tests/conformance/archive.rs`: a sampled archive repack). Read that diff first (`git -C D:/ddon-client-explorer-wt/core-1 diff`), keep what serves this brief and restore the rest. Rename the branch (`git -C D:/ddon-client-explorer-wt/core-1 branch -m conformance-gate-1`), commit what you keep, and merge `main` (2d65f6d or later). Build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/stage-readers-1` (warm for the debug profile; no other agent uses it). Scratch goes under your agent worktree's `target/scratch/conformance-gate-1/`. The explorer's `AGENTS.md` binds you.

## Do

**Step 1, now:**

1. `cargo xtask check` runs no whole-client suite, whatever `DDON_CLIENT_DIR` says: schemas, lint, deny and coverage as today (coverage already runs without the client folder), then one line naming the two commands below. Each step prints its wall as it ends.
2. `cargo xtask conformance <filter>...` runs only the conformance tests whose path matches a filter (a family module such as `motion_relayout`, or a test's name), passed through to the test binary, and prints how many ran of how many exist. With no filter it is the whole suite, the milestone run, and says so in its first line. An unknown family is refused with the list of families (the suite's `FamilyInfo` rows, or the module names). Choose the profile of a filtered run by measuring it: the motion family's five rows take 0.5 s in a built debug binary; time two heavier families (one texture family, one model family) in debug, and say whether a filtered run stays under 60 s there. If debug holds, a filtered run is debug and the whole suite stays release.
3. Rows through the xtask's public entry, as `xtask/tests/check.rs` has them: `check` with the client folder set and unset plans no conformance step; `conformance` with no filter, one family, two families, an unknown family (refused with the list).
4. The explorer's `AGENTS.md` and README, where the check is described: a package's gate is `cargo xtask check` and `cargo xtask conformance <the families it touched>`, each with its measured seconds; the whole suite and `verify` over the client folder are the milestone run on main. State the rule for new tests in the Tests section in two sentences: a package's new test is a unit row or a row over one file or a stated sample; a test that walks every file of the client needs a reason that nothing cheaper gives, written beside it.

Commit step 1 on its own. If the coordinator's message has not arrived, read `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/conformance-waste-1/tests.tsv` if it exists and go on; if it does not exist yet, end your turn with one line (the message wakes you).

**Step 2, the researcher's change list** (by message): for each conformance test its verdict: `verify-covers` and `unit` leave the suite (a `unit` verdict names the unit row that already gives the proof, or you add that one row); `milestone` stays and runs only in the whole suite; `package` stays as a family row. Apply it file by file. Where you disagree with a verdict after reading the test, keep the test and say why in the handoff; never delete a test whose proof nothing else gives.

## Files

`xtask/src/**`, `xtask/tests/**`, `crates/ddon-cli/tests/conformance/**`, `crates/ddon-client-fs/tests/conformance*`, the unit test files a moved row lands in, `AGENTS.md`, `README.md`. No reader, writer or CLI behaviour changes. No other package runs in the explorer now.

## Gates

This package's gate is the one it builds: `cargo xtask check` (no client suite), the xtask's tests, and `cargo xtask conformance` filtered to the families whose files you changed. Put each step's seconds in the handoff. Do not run the whole suite: the coordinator runs the milestone command once on main after the merge. Never set `DDON_CLIENT_DIR` for a debug `cargo test` of the whole workspace.

Commits signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand outside your branch's tracked changes. `D:` has 2 GB free: build only into the target folder named above. C has about 150 GB free and new builds stop under 75 GB. The machine may restart at any time: commit after each step and keep the handoff current.

## Done

- `cargo xtask check` with its steps' seconds, no client suite in it;
- `cargo xtask conformance` with its filter rows and the profile's measurement;
- the change list applied: tests before and after by verdict, each removed test with what still gives its proof;
- the `AGENTS.md` and README lines;
- the tip, holding main, with its `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/conformance-gate-1/handoff.md` (if the write is refused, commit it on your agent worktree's branch and name the commit): what ran with its seconds, what did not, what is left.
