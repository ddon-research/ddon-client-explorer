Slots: none.

# Brief: plan-CONFORMANCE-WASTE-1: where the explorer's 68-minute package gate came from, what it cost, and the list that removes it (037 B2089)

Role: researcher, plan-CONFORMANCE-WASTE-1. Backlog B2089 (037). Read-only. Time box: 35 minutes.

IDA: none.

## Why

The user, 2026-12-03, about 21:20Z: "what the heck is "65-minute conformance"? This didn't exist before. You produced something that artificially slows us down. Have a researcher investigate this and get rid of the waste. We were progressing at great speeds before."

What is known, to check and not to take on trust:

- The explorer is `D:/ddon-client-explorer` (main 130723b). Its `cargo xtask check` runs schemas, lint, deny and coverage, and, since CHECK-CLIENT-RELEASE-1 (3e3d933, 2026-12-02), the client conformance suites in release whenever `DDON_CLIENT_DIR` names the client folder (`xtask/src/check.rs`, `CONFORMANCE_PACKAGES`). Every explorer package's brief sets that variable and asks for the check green (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/briefs/*.md`, `rg -n 'DDON_CLIENT_DIR|conformance'`).
- The suite's recorded sizes, from Status lines in `specs/037-client-explorer/tasks.md`: 399 s after CONFORMANCE-SPLIT-1; 75 tests in 1,295 s; 108 tests in 1,742 s (the conformance step 2,995 s); 135 tests in 2,594 s (the step 3,638 s, the whole check 4,116 s); and on 2026-12-03, 19:39Z to 20:52Z, EDIT-COLOR-APPLY-2's gate: 140 tests, the step 4,080 s. That package's own rows run in seconds.
- `verify` reads every file of every read class and writes it back byte for byte in 85 s (`specs/037-client-explorer/research/rethink-037/report.md`, "The gate is the larger cost").
- The standing rules already say it: no full end-to-end run per package, only at milestones; a test runs in well under a second and a suite in seconds (`AGENTS.md`, Tests, in this repository; the explorer's own `AGENTS.md`).
- Three packages tried to make the suite faster (CONFORMANCE-SPEED-1, -2 and the paused -3) and none asked whether a package should run it; CONFORMANCE-SPEED-2 found the suite no faster (`research/conformance-speed-2/handoff.md`).

## Do

1. **The timeline** (`timeline.tsv`, by a script): for each first-parent merge on the explorer's main since the suite began (2026-11-30), the number of conformance tests at that commit (count the test functions under `crates/ddon-cli/tests/conformance*` and `crates/ddon-client-fs/tests/conformance*` with `git -C D:/ddon-client-explorer grep -c` at the commit), and the wall where a Status line, a handoff or a transcript records one. Name the decision points: the commit or brief that made the suite part of `check`, the one that made it a release run, the first brief line that told every package to run it with the client folder, and the ten merges that added the most whole-client tests.
2. **What it cost** (`runs.tsv`, by a script over the agents' transcripts): each run of `cargo xtask check` or of a conformance `cargo test` with the client folder set: the agent, its package, the start, the wall, whether it finished or was stopped. The transcripts are JSONL under `C:/Users/morph/.claude/projects/C--ddon-dwarf-reconstructor-rust/` (the subagents' files beside each session; `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe retro audit --help` and `usage --help` show how the tools find them). Totals per day from 2026-11-30 to 2026-12-03: runs, wall hours, the share of each explorer package's wall time spent in this gate, and the explorer merges per day beside it. Those two columns side by side are the speed the user remembers against today's.
3. **Every test judged** (`tests.tsv`, one row per conformance test: name, file, solo wall where one is recorded, what it walks, what it asserts, verdict, reason):
   - `verify-covers`: its proof is `verify`'s byte-for-byte round trip over the same files. Read what `verify` compares (`crates/ddon-cli/src/verify.rs`) before giving this verdict. It goes.
   - `unit`: it proves a code path, not a fact about each file; one synthetic or single-file case in the crate's unit tests gives the same proof. Name the unit test that already does, or say the row is missing. It leaves the suite.
   - `milestone`: a fact about every file that nothing cheaper shows. It stays and runs at a milestone only.
   - `package`: under 5 s solo and specific to one family; it may run in that family's package gate.
   Give the wall each verdict class frees.
4. **The gate a package should run:** each step of the check with its recorded wall without the client suites (schemas, lint, deny, coverage, the debug suites; EDIT-COLOR-APPLY-2's log is `C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/agent-a8712dd08da455405/target/scratch/edit-color-apply-2/gate.log` if it is still there), `verify`'s wall, and every other step past 60 s (the instrumented coverage build, a release rebuild only the suite needs). Propose the gate that proves a package in under 5 minutes on a loaded machine, and the one milestone command.
5. **The cause,** one paragraph, plainly: which brief lines, which habit of the coordinator and which missing rule let a whole-client suite become every package's gate, let each feature package add another whole-client test, and let three speed packages tune the suite without questioning it. Then one rule a hook or the xtask can check.
6. **The same in this repository, as a list only** (10 minutes at most): any step of a 036 package's gates or of a landing whose median wall passed 10 minutes in the last 7 days (`cargo xtask joblog`, `reports/perf.jsonl`, `ddon-harness-orchestration board`), with its median then and now.

## Rules

Read-only. Run no build and no conformance test: this is about recorded times, and `D:` has 2 GB free. Read the explorer only through `git -C D:/ddon-client-explorer` and plain file reads. Never write into `D:/DDON_02030004`, `D:/ddon-data-s2` or `D:/ddon-client-explorer`. Never delete files by hand. Say "N of M" with M stated, and label every number measured, recorded (from a Status line or handoff) or estimated.

## Done

`timeline.tsv`, `runs.tsv` and `tests.tsv` under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/conformance-waste-1/`, written by scripts under its `scripts/`. Your final message is the report (the hook saves it as `conformance-waste-1/report.md`), at most 700 words: the timeline with its decision points, the cost, the verdict counts with the time each frees, the proposed package gate and milestone command, the cause and the rule, and **the change list for one implementer**: per file what is deleted or moved, the `xtask` change, and the lines of the explorer's `AGENTS.md` that change.
