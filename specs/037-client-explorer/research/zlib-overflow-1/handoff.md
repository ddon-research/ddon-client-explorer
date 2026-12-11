# Handoff: plan-ZLIB-OVERFLOW-1 (037 B2174)

The fork `D:/zlib-bitexact-rs`, branch `overflow-1` from `main` (fb00b87):

- commit `2168baaa67387e29f6b05db94d31ea55b3b88e5f` (signed, `G`): fix: fill_window's slide wraps match_start as C zlib's uInt does (0.131.2)
- tag `v0.131.2-level6` (signed, annotated) on that commit, local only. Nothing pushed; the coordinator pushes `overflow-1` (or fast-forwards `main` to it) and the tag.

## The defect

The overflow was not `wsize - more` (that length is always at least `wsize - MIN_LOOKAHEAD`, since
the slide runs only at `strstart >= wsize + MAX_DIST`) but the line after it, `src/deflate.rs:225`,
`self.match_start -= wsize;`: after a long run with no match (noise), the last match lies more than
`wsize` back when the window slides. C zlib 1.3.1's `deflate.c` `fill_window` does
`s->match_start -= wsize;` on a `uInt` (`deflate.h`), which wraps; a wrapped `match_start` is never
read as a position (the next match sets it first). The fix is `wrapping_sub`, which release builds
already did, so the output is unchanged byte for byte.

## Proof

- Before the fix (debug): `tests/roundtrip.rs` both rows panicked at `src\deflate.rs:225:17: attempt to subtract with overflow`.
- After: the fork's tests pass in debug (golden vectors 1, roundtrip 2, unit 1) and release; the golden vectors (`tests/golden.rs`, byte-exact against zlib 1.3.1's committed output) pass unchanged. Each run of the whole suite takes about 1.3 to 1.6 s warm (debug build 5.8 s, release 4.6 s cold).
- The rows: 4 MiB of seeded xorshift noise at the default level (`deflate_raw`) and at level 6 (`deflate_raw_level6`), inflated back by `miniz_oxide` 0.8 (MIT OR Zlib OR Apache-2.0), a dev-dependency only: the crate stays zero-dependency.

Also in the commit: the version `0.131.2+ddon-level6` (Cargo.toml, Cargo.lock), README's fork line, and a CHANGELOG entry. LICENSE and the copyright notice are untouched.

## Left

- The explorer's pin (`Cargo.toml` line 56) moves to `v0.131.2-level6` in PUBLISH-READY-1, after the push.
- `cargo clippy --all-targets -- -D warnings` on the fork fails on four `needless_range_loop` in `src/trees.rs` (324, 327, 330, 401), present on `main` before this branch and untouched here.
- The fork's release profile was cleaned (`cargo clean --release`); its debug target stays.
