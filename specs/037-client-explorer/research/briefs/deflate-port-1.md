Slots: none.

# Brief: plan-DEFLATE-PORT-1: our own bit-exact port of C zlib's level-6 deflate, replacing the zlib-bitexact-rs fork (037 B2236)

Role: implementer, plan-DEFLATE-PORT-1. Backlog B2236 (037). Size M-L. Time box: 3 hours. At 2 hours 45, commit and end with a handoff (`cut short: …` with what is left).

IDA: none.

## Why

**The user (2026-12-05):** "If the lib we use already needs our own fixes, let's just go for our own port." The explorer rewrites game archives byte for byte, which needs zlib 1.3.1's raw deflate at level 6 (`deflateInit2(6, Z_DEFLATED, -15, 8, Z_DEFAULT_STRATEGY)` + one `deflate(Z_FINISH)`), bit-exact. Today it calls one function, `zlib_bitexact_rs::deflate_raw_level6` (`crates/ddon-client/src/container/zlib.rs:44`), from a fork of zlib-bitexact-rs (BSD-3-Clause) that already needed our level-6 patch and an overflow fix (B2174: `fill_window`'s `match_start -= wsize` wraps in C's `uInt`). Reading archives uses flate2/miniz_oxide and stays.

**The port:** from **C zlib 1.3.1's source** (`deflate.c`: `deflate_slow`, `fill_window`, `longest_match`, the hash; `trees.c`: the static and dynamic Huffman trees, `_tr_flush_block`; the bit buffer), level 6 only (`configuration_table[6]`: good 8, lazy 16, nice 128, chain 128). Port from zlib's C, not from the fork's Rust. zlib's licence asks only that the source keep its notice: put zlib's licence text in the new crate's folder and a line in its module docs saying it is a port of zlib 1.3.1's deflate (Jean-loup Gailly and Mark Adler). C's unsigned wraparound is explicit `wrapping_*` where C relies on it.

**The count:** moves none of 037's numbers; it removes the forked dependency.

## Do

1. **Fetch C zlib 1.3.1's source** (the official release tarball from zlib.net or the madler/zlib tag `v1.3.1`; check its published SHA-256) into the lane's `target/scratch/`, as reference only; never vendor the C.
2. **The crate:** `crates/ddon-deflate` in the explorer workspace (MIT OR Apache-2.0 for our code, with zlib's notice beside it as above), one public function `deflate_raw_level6(&[u8]) -> Vec<u8>`, no dependencies, `forbid(unsafe_code)`, rows in `tests/` as rstest tables.
3. **The oracle, in order:**
   - byte-identical against the fork's `deflate_raw_level6` on the fork's own rows and on seeded inputs (empty, 1 byte, repetitive, text, 4 MiB noise, sizes around the window 32 KiB and 64 KiB), the fork as a dev-dependency only for this comparison;
   - byte-identical on the game's compressed archive entries: the existing archive rewrite conformance rows (`cargo xtask conformance archive` and the rewrite rows TOC-1 added) with the explorer switched to `ddon-deflate`.
4. **Switch:** `ddon-client`'s zlib writer calls `ddon_deflate::deflate_raw_level6`; drop `zlib-bitexact-rs` from the workspace, `deny.toml`, `externals.tsv` and `crates.tsv` (add the new crate's row); remove the fork dev-dependency once the comparison rows have run, keeping their expected outputs as checked-in bytes or hashes.

## Where you work

- **A new explorer worktree on C:** (the D: lane is GUI-0's): `git -C D:/ddon-client-explorer worktree add C:/ddon-client-explorer-wt/deflate-port-1 -b deflate-port-1 main` (main at 0827062 or later); build only what you test (`-p ddon-deflate -p ddon-client`) until the final `check`. C: has about 119 GB free; stop under 80 GB. Before you hand back: `cargo clean`, and leave the worktree for the coordinator to remove after the merge.
- **The explorer's `AGENTS.md` binds you:** comments state what the code is now, with no references to the reconstructor or its packages; tests drive the public API, in `tests/` as rstest tables; no `unwrap`, no `#[cfg(test)]` in `src/`; public items documented.
- **Memory:** `CARGO_BUILD_JOBS=12`; one heavy gate at a time.
- Files the handoff cites are committed under `specs/037-client-explorer/research/deflate-port-1/` on your agent worktree's branch.

## Gates

| Gate | Seconds |
|---|---|
| `cargo test -p ddon-deflate` | measure it |
| `cargo xtask conformance archive` (with `DDON_CLIENT_DIR`) | measure it |
| The xtask's `check` | about 820 to 1,200 |

- Commits are signed. Push nothing. Never contact the zlib-bitexact-rs upstream. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`.

## Done

- The crate with its rows; byte identity against the fork and on the archive rows; the explorer switched and the fork dependency gone; the tip holding main; the handoff with each gate's seconds and the C: free space; `done = "B2236"`.
