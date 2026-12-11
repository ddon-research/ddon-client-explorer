Slots: none.

# Brief: plan-ZLIB-OVERFLOW-1: the overflow in the bit-exact deflate's `fill_window`, fixed in the fork with a row (037 B2174)

Role: implementer, plan-ZLIB-OVERFLOW-1. Backlog B2174 (037). Size S. Time box: 1 hour. At 50 minutes, commit and end with a handoff.

IDA: none.

## Why

TOC-1 found that `zlib-bitexact-rs` (the explorer's bit-exact deflate, the fork at `D:/zlib-bitexact-rs`, origin `https://github.com/ddon-research/zlib-bitexact-rs`, licence BSD-3-Clause) panics on an arithmetic overflow in debug builds on 4 MiB of noise: `fill_window` subtracts without a check (`wsize - more`, `src/deflate.rs` about line 224); 1 MiB works, and release builds wrap the subtraction silently. Every packed archive the explorer writes goes through it. The fork's tip is fb00b87 (tag `v0.131.1-level6`), which explorer `Cargo.toml` line 56 pins.

**The user (2026-12-05):** "It's OK to push the fork on GitHub, just don't create any upstream PRs." The coordinator pushes; you push nothing.

**The count:** moves none of 037's numbers; it removes a live defect from the archive writer.

## Do

1. **A row that fails first:** 4 MiB of seeded noise compressed at level 6 and decompressed back byte for byte, in the fork's `tests/` (debug build: it must panic before the fix).
2. **The fix** in `fill_window`: the arithmetic of the original zlib's `fill_window` (C zlib 1.2.x `deflate.c`), whose output this crate reproduces bit for bit; output for every existing row unchanged byte for byte.
3. **Proof:** the fork's tests in debug and release; the 4 MiB row passing; the existing bit-exact rows unchanged.
4. **The tag:** commit signed and tag `v0.131.2-level6` locally on the fork; the explorer's pin moves later, in PUBLISH-READY-1 (the explorer lane is CLI-HIDE-1's).

## Rules

- Work in `D:/zlib-bitexact-rs` on a new branch `overflow-1` from its main; push nothing, never open a PR or issue upstream (`github.com/danifunker/zlib-bitexact-rs`).
- Keep its LICENSE and copyright notice as they are.
- **Memory:** `CARGO_BUILD_JOBS=12`. D: has about 137 GB free: clean the fork's `target/` release profile before you hand back.
- Your agent worktree's branch holds only the handoff under `specs/037-client-explorer/research/zlib-overflow-1/`.

## Gates

| Gate | Seconds |
|---|---|
| The fork's tests, debug and release | measure them |

## Done

- The failing row before and passing after, the fix with its reference to C zlib's arithmetic, the existing rows unchanged, the local tag, the handoff with the commit and tag for the coordinator to push; `done = "B2174"`.
