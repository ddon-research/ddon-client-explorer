# ddon-deflate

zlib 1.3.1's raw deflate at level 6 (`deflateInit2(6, Z_DEFLATED, -15, 8,
Z_DEFAULT_STRATEGY)` and one `deflate(Z_FINISH)`), written bit for bit as zlib writes it: the
stream the client's archive entries hold, so a rewritten archive matches the original byte for
byte.

```rust
let raw = ddon_deflate::deflate_raw_level6(b"hello hello hello");
assert!(!raw.is_empty());
```

The crate is a Rust port of zlib 1.3.1's `deflate.c` and `trees.c` by Jean-loup Gailly and Mark
Adler, altered to its one level and window; zlib's notice is `LICENSE-ZLIB`. The crate's own
code is under the repository's licence, `LICENSE`.
