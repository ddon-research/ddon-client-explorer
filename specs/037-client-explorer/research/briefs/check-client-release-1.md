Slots: none.

# Brief: plan-CHECK-CLIENT-RELEASE-1: `cargo xtask check` runs coverage without the client folder and the client conformance suites in release beside it, each step named with its time (037 B119)

Role: implementer, plan-CHECK-CLIENT-RELEASE-1. Backlog B119 (037). Size S. Time box: 1.5 hours. At 1.25 hours, commit and end with a handoff.

IDA: none.

Usage: MODEL-EFFECT-PATH-1 (2026-12-02) found that with `DDON_CLIENT_DIR` set, the explorer's `cargo xtask check` runs the whole-client conformance suites inside `cargo llvm-cov`, a debug instrumented build: 16 of the 19 tests in `ddon-cli`'s conformance binary ran past 60 s, and the binary ended with exit 143, so that form of the gate never finished (log `D:/ddon-client-explorer-wt/core-1/target/scratch/model-effect-path-1/check-native.log`, its last 30 lines). The agent ran the suites in release by hand instead (`cargo test --release --locked -p ddon-cli -p ddon-client-fs --test conformance`, passed). Every explorer package's gate pays this, so the fix speeds every package after it.

**Coordinator's rulings (2026-12-02, PREP9):**
- First in core-1 (it speeds every later explorer gate); TEXTURE-RESOLVE-1 follows it there.

## Where you work

Disjoint from every running package (only `xtask/`, the explorer's `AGENTS.md` and README): by reuse in the core lane's `D:/ddon-client-explorer-wt/core-1`, before TEXTURE-RESOLVE-1 takes it, or in `D:/ddon-client-explorer-wt/montage-1`, as the coordinator places it; a new branch from the worktree's root: `git switch -c check-client-release-1 main` (main 4b2c5c0). core-1's target stays in the worktree while D has over 20 GB free; montage-1's is `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/montage-1`. Scratch under `C:/ddon-dwarf-reconstructor-rust/target/scratch/check-client-release-1/`.

The explorer's `AGENTS.md` is binding: tooling lives in `xtask`; tests drive public entries, deterministic, no wall clock in a test, no process environment shared between tests (`.ast-grep/rules/no-env-mutation.yml`); comments as the code is now. Never push; never write into the client folders.

**Running beside you:** MOTION-POSE-1 (B78) edits `Cargo.lock`. If you add `ddon-client-fs` to `xtask/Cargo.toml`, the lockfile gains one line in xtask's entry; whichever lands later rebases.

## What exists on main 4b2c5c0 (check, do not redo)

- `xtask/src/main.rs`: `Task::Check` (l. 99-105) runs `Schemas { check: true }`, `Lint`, `Deny`, `Coverage` in turn; `cargo` and `tool` (l. 189-210) spawn a child that inherits the whole environment, `DDON_CLIENT_DIR` included, and print `xtask: <program> <args>` but no time.
- `xtask/src/coverage.rs` `run` (l. 41-73): `cargo llvm-cov --workspace --exclude xtask --locked --json --summary-only --output-path target/coverage/summary.json`, then the 80% floor per crate (`per_crate`, `below_floor`, tested in its own `mod tests`, l. 120-182).
- **The client suites:** two test targets read the folder, both through `ddon_client_fs::ClientFolder::from_env()` and both reporting `conformance: unavailable (…)` without it: `crates/ddon-cli/tests/conformance/` (`main.rs` and the family modules; `support.rs`) and `crates/ddon-client-fs/tests/conformance.rs`. `crates/ddon-cli/tests/binary.rs` already clears the variable for its child (`env_remove(ddon_client_fs::CLIENT_DIR_VAR)`, l. 21). The variable's name is `ddon_client_fs::CLIENT_DIR_VAR`.
- **CI** (`.github/workflows/ci.yml` l. 44-51) runs `cargo xtask lint`, `coverage`, `deny` with no client folder, so the floors already hold without the client: removing the variable from coverage moves no floor that CI checks.
- **The explorer's `AGENTS.md`** (Commands, l. 8-9) says `check` is `lint`, `deny`, `coverage`; it does not yet name the release conformance run that the coordinator's briefs ask for.
- `xtask/Cargo.toml` depends on `ddon-cli` and `ddon-client`, not `ddon-client-fs`.

## Do

1. **Measure first, from the code:** list every test target that reads the client folder (`rg -l 'from_env\(|CLIENT_DIR_VAR' crates/*/tests`); expected the two above. Record the coverage summary of a `cargo xtask coverage` run with the variable unset (the floors after the change) in the handoff.
2. **Coverage without the client:** the coverage child runs with `DDON_CLIENT_DIR` removed (`Command::env_remove`, through `tool`'s spawn given an environment rule, not a second spawn helper), so the conformance suites report `unavailable` and return at once under llvm-cov.
3. **Conformance in release:** a new task `Task::Conformance` and a fourth step of `check` after `Coverage`: when `ClientFolder::from_env()` is `Available`, `cargo test --release --locked -p ddon-cli -p ddon-client-fs --test conformance -- --nocapture` with the variable kept; when it is `Unavailable`, the step prints `xtask: conformance: unavailable (<reason>)` and passes, as the suites themselves do (a check that did not run is `unavailable`, never passed: say so in the line). The decision is a public function of the xtask library (for example `xtask::check::conformance_step(&ClientFolder) -> Option<Vec<String>>`, the arguments or none), tested with rstest rows for `Available` (native folder, rom folder) and each `Unavailable` variant; the spawn itself is not tested.
4. **Each step named with its time:** `check` prints `xtask: step <name> took <s> s` after each of its steps (schemas, lint, deny, coverage, conformance), and on a failure names the step that failed. The clock is read in `main.rs`'s step loop only; no test reads it.
5. **Docs:** the explorer's `AGENTS.md` Commands lines say `check` is `lint`, `deny`, `coverage` (without the client folder) and, when `DDON_CLIENT_DIR` names it, the client conformance suites in release; `Task::Check`'s doc comment says the same; the README's xtask row if it lists the steps.

## Files

`xtask/src/main.rs` (the task, the step loop, the timing), `xtask/src/coverage.rs` (the environment rule), a new `xtask/src/check.rs` and its line in `xtask/src/lib.rs`, a new `xtask/tests/check.rs`, `xtask/Cargo.toml` (`ddon-client-fs`) and `Cargo.lock` (shared with MOTION-POSE-1), the explorer's `AGENTS.md`, the README's xtask row. No crate under `crates/`.

## Never

Run the conformance suites under coverage; drop a suite from the release run; mutate the process environment in a test; push; write into the client folders.

## Done

- `cargo xtask check` with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` finishes green, its output naming each step and its time (coverage and conformance at least), and the same with the variable unset printing `conformance: unavailable`. Put both times in the handoff (the log path under scratch).
- The coverage floors as before (step 1's summary).
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
