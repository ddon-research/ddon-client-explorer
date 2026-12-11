Slots: none.

# Brief: plan-CI-REVAMP-1: the explorer's GitHub CI as one green MSVC job (037 B2319)

Role: implementer, plan-CI-REVAMP-1. Backlog B2319 (037). Size S. Time box: 90 minutes. At 80 minutes, commit and end with a handoff and receipt.

IDA: none.

## Why

The user, 2026-12-06: "Why is GHA for ddon client explorer still running a failed windows-msvc check in parallel to windows-gnu? … I only use MSVC on my machine. I don't see the point. And why is the GNU one successful and faster? Please revamp the pipeline."

The explorer's `.github/workflows/ci.yml` (`D:/ddon-client-explorer`) has two jobs, both on `windows-latest`:
- `check (x86_64-pc-windows-msvc)` runs `cargo xtask lint`, `doc`, `coverage` and `deny`.
- `build (x86_64-pc-windows-gnu)` runs only `cargo build --target x86_64-pc-windows-gnu`.

The GNU job runs no test, so it is green, and at about 15 minutes it is faster. The MSVC job has been red on every push since 2026-12-05 20:39. The last three runs (47566644251, 47582556254, 47585504828) each took about 28 minutes before failing at `cargo xtask coverage`. The failing test is `ddon-cli`'s `tests/render.rs`: its drawing cases (`a_gltf_document_is_drawn`, `a_model_file_is_exported_in_memory_and_drawn`) kill the test process with `0xc0000005` (STATUS_ACCESS_VIOLATION) on the runner, which has no GPU. The renderer (`ddon-render`, e969f04) crashes there instead of refusing.

Hosted minutes are the user's free tier, so a run must be green and short.

## Do

1. **One job.** Remove the GNU job and every mention of the GNU target (`ci.yml`, README, docs, `rust-toolchain.toml` targets if any). Keep the MSVC job.
2. **The renderer refuses cleanly without a usable adapter.** Where `ddon-render` requests its wgpu adapter and device, a missing adapter, or a device or offscreen pass that fails, becomes a typed error (`no usable graphics adapter: …`). The CLI's `render` turns it into a refusal with a non-zero exit, never a crash. Add an outcome test of that refusal by forcing the no-adapter path through the public API (an adapter request that returns none, injected the way the crate injects its other inputs), not by an environment check inside the code.
3. **The drawing tests in CI.** A drawing test needs a real GPU. On a machine without one it is `unavailable`, never passed (AGENTS.md: a check that did not run is never a pass). In CI, run the workspace's tests with the drawing cases skipped by name. The job's log prints `unavailable: the drawing tests need a GPU (N skipped)`. Locally, `cargo xtask check` still runs them all. Keep coverage at 80%: if skipping them drops a crate below it, say which and by how much, and cover the refusal path instead of lowering the bar.
4. **Shorter.**
   - Measure each step's time on the last red run (`gh run view 47585504828`).
   - Have tests run once: coverage already runs them, so the doc step should not run the unit tests again.
   - Make sure `~/.cargo/bin`'s tools (ast-grep, cargo-public-api) are reused from the cache rather than rebuilt on each run.
   - State the expected total. The target is under 15 minutes.
5. **Prove it.** Run the explorer's local `cargo xtask check` on the lane. Then push the branch and start one run with `gh workflow run ci.yml --ref ci-revamp-1` (one run only; the free tier). Read its result: green, its wall time, and the `unavailable` line. If it is red, fix and rerun at most twice.

## Where you work

- The D: lane worktree `D:/ddon-client-explorer-wt/model-vertex-1`, with `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -C ci-revamp-1 main`.
- `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/ci-revamp-1` and `CARGO_LLVM_COV_TARGET_DIR=C:/t/cr1`.
- Pushing the explorer branch `ci-revamp-1` to its origin is allowed for step 5. Never push `main`: the coordinator merges.
- Your receipt goes on branch `037-ci-revamp-1` from develop in your own worktree, with the handoff under `specs/037-client-explorer/research/ci-revamp-1/`.

## Rules

- **Explorer practice:** comments describe the code as it is, with no reconstructor references. Dev tooling stays out of the product crates. Tests use the public API, in case tables.
- **Memory:** `CARGO_BUILD_JOBS=8`.

## Done

- The receipt gives: the workflow's steps with their times before and after; the hosted run's id, result and wall time; the skipped drawing tests by name; coverage per crate.
- `done = "B2319"` only when the hosted run on the branch is green.
