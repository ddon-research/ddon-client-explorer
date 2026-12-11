Slots: none.

# Brief: plan-TEST-BINARIES-1: one integration test binary per explorer crate (037 B2320)

Role: implementer, plan-TEST-BINARIES-1. Backlog B2320 (037). Size M. Time box: 2 hours. At 1 hour 45, commit and end with a handoff and receipt.

IDA: none.

## Why

The user, 2026-12-06: "Please revamp the pipeline" (the explorer's GitHub CI). CI-REVAMP-1 (explorer main cfb5dab, receipt `specs/037-client-explorer/research/scripts/ci-revamp-1/receipt.md`) cut CI to one MSVC job. It expects the job to take 22-24 minutes, against a target under 15. Its main cost is about 170 integration test executables (107 in `ddon-client`), each linked separately: in the coverage build and in every local `cargo xtask check` alike.

**The count:** moves 0 of 037's lead. It saves the link time of about 165 test executables on each CI run and on each local check.

## Do

1. **Measure first:** the local `cargo xtask coverage` and `cargo xtask check` wall times, and the number of test executables per crate (`tests/*.rs`).
2. **Consolidate.** In each crate with more than one file under `tests/`, make one integration test binary: `tests/it/main.rs` (or the crate's existing name for it) with `mod` for each former file. Keep every test's name and module path readable, and keep the `#[ignore]` and GPU-skip names that CI-REVAMP-1's `coverage --no-gpu` matches (`a_gltf_document_is_drawn`, `a_model_file_is_exported_in_memory_and_drawn`). Shared helpers become one module, never a copy. Fixtures under `tests/` keep their paths.
3. **Measure again:** the same two wall times and the executables' count. A test that ran before and does not run now is a failure: compare the test lists (`cargo test -- --list`) before and after, by name.
4. **Prove on GitHub:** after the coordinator merges and pushes `main`, CI runs once. Name the expected time in the receipt.

## Where you work

- The D: lane worktree `D:/ddon-client-explorer-wt/model-vertex-1`, with `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -C test-binaries-1 main` (main is cfb5dab or later).
- `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/test-binaries-1` and `CARGO_LLVM_COV_TARGET_DIR=C:/t/tb1`.
- Push nothing. The coordinator merges the lane branch into the explorer's main and pushes it.
- Your receipt goes on branch `037-test-binaries-1` from develop in your own worktree, with the handoff under `specs/037-client-explorer/research/test-binaries-1/`.

## Rules

- **Explorer practice:** comments describe the code as it is, with no reconstructor references. Tests use the public API, in case tables.
- **Memory:** `CARGO_BUILD_JOBS=8`.

## Gates

| Gate | Seconds |
|---|---|
| the explorer's `cargo xtask check` on the lane | the measured value, before and after |

## Done

- The receipt gives: the executables' count per crate, before and after; the two wall times, before and after; the test lists compared (same names, none lost).
- `done = "B2320"`.
