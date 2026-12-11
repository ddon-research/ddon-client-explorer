# Handoff: plan-DEFLATE-PORT-1 (037 B2236)

Explorer worktree `C:/ddon-client-explorer-wt/deflate-port-1`, branch `deflate-port-1` from main 0827062:

- `2c4d77f` (G) ddon-deflate: zlib 1.3.1's level-6 raw deflate, ported; the archive writer uses it
- `8d5f674` (G) deny.toml: BSD-3-Clause stays, for encoding_rs's index data

Nothing pushed. `cargo clean` done; the worktree stays for the coordinator to remove after the merge.

## What changed

- `crates/ddon-deflate` (pure layer, no dependencies, `unsafe_code` forbidden by the workspace lint):
  one public function `deflate_raw_level6(&[u8]) -> Vec<u8>`. Ported from C zlib 1.3.1's source
  (official tarball, SHA-256 `9a93b2b7dfdac77ceba5a558a580e74667dd6fede4585b91eefb60f03b72df23`,
  matching the published hash; kept only in the lane's `target/scratch/`, never vendored):
  `deflate.c`'s `fill_window`, `slide_hash`, `longest_match`, `deflate_slow`, the hash; `trees.c`'s
  static tables (const-evaluated), `build_tree`, `gen_bitlen`, `gen_codes`, `scan_tree`/`send_tree`
  (one run walker), `build_bl_tree`, `send_all_trees`, `compress_block`, `_tr_flush_block`,
  `_tr_stored_block`, the bit buffer. `ct_data`'s two unions are kept as two `u16` fields (`fc`, `dl`).
  Explicit wraps where C relies on them: `match_start -= wsize` (u32 `wrapping_sub`), the TOO_FAR
  difference, `opt_len`/`static_len` (u64 wrapping, as `build_tree`'s `opt_len--` wraps on a near-empty
  block). zlib's `insert` is always zero in one call over the whole input and is left out (stated in the
  module docs); the window is zero-initialised, which equals zlib's `high_water` zeroing for every byte
  `longest_match` reads.
- Licence: the crate is `license.workspace` (MIT, the repository's), with zlib's `LICENSE` copied as
  `LICENSE-ZLIB` and a line in the crate docs and README naming the port and its authors. The brief said
  "MIT OR Apache-2.0 for our code"; the workspace is MIT only and has no Apache licence file, so I kept
  the workspace's licence.
- `ddon-client`'s `container/zlib.rs` calls `ddon_deflate::deflate_raw_level6`. `zlib-bitexact-rs` is
  gone from `Cargo.toml`, `Cargo.lock`, `ddon-client`, and `deny.toml`'s `allow-git`; `BSD-3-Clause`
  stays in `deny.toml`'s licences with a new reason (encoding_rs needs it: the first check failed there).
  `crates.tsv` gains `ddon-deflate pure - -` and ddon-client's edge; `externals.tsv` never listed the
  fork (not a heavy crate), so no row changed there. `xtask/src/public_api.rs` lists ddon-deflate, with
  its snapshot `xtask/public-api/ddon-deflate.txt`. `[profile.dev.package.ddon-deflate] opt-level = 3`.

## The oracle

1. Against the fork's `deflate_raw_level6` (tag v0.131.1-level6, a dev-dependency only for this, with
   `overflow-checks = false` on it since its debug build panics at the B2174 wrap):
   - 26 rows, byte-identical (`against_fork.rs`, `against_fork.txt`): the fork's 14 corpus inputs plus
     2 bytes, text 1 MiB, noise 4 MiB, mixed at 32767/32768/32769/65535/65536/65537 and 1 MiB, a
     four-letter alphabet at 65537 and 1 MiB.
   - 4,600 seeded random inputs up to 200 KB of five kinds (small alphabets, runs, back-references up to
     70 KB, ramps, near references), byte-identical (`fuzz_against_fork.rs`: 600 rounds at seed
     0x2545F491, then 4,000 at 0x7F4A7C15; 1.8 s and 11.6 s). Not committed in the explorer.
   - The fork then left the workspace; `tests/deflate.rs` keeps the 26 rows with each stream's length
     and SHA-256.
2. The game's entries: `ddon-client-explorer verify D:/DDON_02030004/nativePC --recompress` (release,
   199 s): ARCC 319,558 entries, all inflated, 318,034 reproduced, the same 1,524 kept streams the
   fork left (037 B2/B58/B116 record 1,524); `verify-recompress.txt`.
   `cargo xtask conformance archive` passes (4 rows, 1 milestone row ignored; 225.5 s including the
   debug build). TOC-1's rewrite rows are not on explorer main, so they did not run here.

## Gates

| Gate | Seconds |
|---|---|
| `cargo test -p ddon-deflate` (26 rows + doc test) | 1.5 warm (rows 0.14) |
| `cargo xtask conformance archive` (`DDON_CLIENT_DIR=D:/DDON_02030004/nativePC`) | 225.5, build included |
| `verify --recompress` over the client (release) | 199 |
| `cargo xtask check` | first run failed at deny (BSD-3-Clause, fixed); rerun ok 612 (doc 202, coverage 396, lint 9.4; cold doc 559.5, lint 138.5); `check.txt` |

Coverage: ddon-deflate 90.0% (600 of 667), workspace 88.0%. C: free: 119 GB at start, 93 GB before
`cargo clean` (59.5 GiB), 148 GB after.
