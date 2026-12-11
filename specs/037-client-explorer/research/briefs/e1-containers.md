Slots: none.

# Brief: plan-E1-CONTAINERS: ARC, ARCC and ARCS read and written byte for byte, `extract` and `verify` (037 B2)

Role: implementer, plan-E1-CONTAINERS. Time box: 3 hours. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

## Where you work

- **Only** in the explorer's worktree `D:/ddon-client-explorer-wt/e1-containers` (branch `e1-containers`, made from `main`). Never modify `C:/ddon-dwarf-reconstructor-rust` or `D:/ddon-client-explorer` (the main checkout), and never push: the coordinator merges your branch into `main`.
- That repository's rules are its `AGENTS.md`. Read it first and follow it. Its gate is `cargo xtask check` (lint, deny, coverage).
- **This is not the reconstructor's process** (the user, 2026-11-30: "don't try to enforce weird train concepts there"). There are no receipts, trains, corpus or golden, and no `receipt` commands. The checks are unit tests (rstest case tables, synthetic files the schema writes) plus conformance tests that run on the real client folder. `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` names it, and a test reports `unavailable` without it. If a hook of the reconstructor asks for a receipt, answer with your handoff.
- **The architecture and engineering practices are the reconstructor's** (the user, 2026-11-30), as the explorer's AGENTS.md states them: typed errors, ordered collections, no `unsafe`, no `unwrap`, structs for grouped values, enums for bool choices, crates for formats and ciphers, 800 lines per file, outcome tests only. A trait is a port only with two real implementations. Facts come from the reconstructor, never a code dependency.

## The work (the scope's E1)

The scope: `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe section C:/ddon-dwarf-reconstructor-rust/specs/031-hybrid-reconstruction/research/scripts/explorer-scope-0/scope.md 'The phases'`, with `'The prototype's results'` and `'The CLI's modes and crates'`. The prototype `…/explorer-scope-0/proto/` is our own code: port it rather than starting over. The zlib choice is in `…/explorer-scope-0/zlib-followup.md`.

1. **`ddon-container`:** the ARC, ARCC and ARCS headers and `RESOURCE_INFO` (the `orgsize:29`/`quality:3` bit field) with binrw. Add the Blowfish layer (`blowfish` `Blowfish<LE>`) with the PC client's public ARCC key embedded, which the user ruled on 2026-11-28. Copy the key from the reconstructor's `crates/reconstructor-harness/cpp/fixtures.cpp` and never print it. The archive's layout covers offsets, zero gaps and 0x8000 alignment. Each entry keeps its stored stream, so an unchanged archive writes back byte for byte.
2. **zlib:**
   - Read through flate2 and miniz_oxide.
   - Rewrite an edited entry at level 6 with zlib-bitexact-rs and the 19-line level patch, from a fork only until upstream takes it; ms-compress is the fallback if cargo-deny refuses the fork's source.
   - Measure how many entries an inflate-then-deflate reproduces (the prototype's C zlib reproduced 831 of 858), and record the 27 that none reproduces: they keep their stored stream.
3. **The CLI:**
   - `extract <rom> <out> [--filter glob]`;
   - `verify <rom>` for archives: read, write and compare every `.arc`, with a per-format report.

   Each subcommand goes in its own module; `main.rs` gets one registration line, since E2 adds its own beside it.

## Done

- 18,918 of 18,918 `.arc` round-trip byte for byte in the conformance test.
- Every entry inflates with `orgsize` matching (319,556).
- The recompression count is measured.
- `cargo xtask check` passes, and the commits are signed on `e1-containers`.
- Your final message: what works, the counts, the crates added (with version and licence), and what is left.
