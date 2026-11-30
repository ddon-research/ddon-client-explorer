# Recompressing the PC client's archive entries

The measurement behind `ddon-container`'s rewrite route (E1, 2026-11-30).

## The run

- **The input:** the PC client 02030004's `nativePC/rom`: 18,918 `.arc` files (16,923 ARCC,
  1,995 ARCS), 319,556 entries.
- **The command:** `ddon-client-explorer verify D:/DDON_02030004/nativePC/rom --recompress`
  (release build, x86_64-pc-windows-msvc, 378 s on 32 threads).
- **What "reproduced" means:** the entry's content, inflated and deflated again by
  `ddon_container::deflate` (zlib-bitexact-rs's level-6 configuration, the level-6 zlib header,
  the Adler-32), then zero-padded to 8 bytes, equals the entry's stored bytes, record included.

## The result

`verify-recompress.tsv` holds the report's rows:

| Format | Files | Identical | Entries | Inflated to `orgsize` | Reproduced |
|---|---|---|---|---|---|
| ARCC | 16,923 | 16,923 | 319,556 | 319,556 | 318,032 (99.52%) |
| ARCS | 1,995 | 1,995 | 0 | 0 | — |

**1,524 entries are not reproduced**, in 1,273 archives (`kept-streams.tsv`: the archive, then
the entry's path). 1,523 of them are under `ui\` (1,096 in `quest\` archives, 348 in `ui\`
archives); one is under `param\`. An unchanged entry keeps its stored stream, so these round-trip
like every other; only an edit of one of them writes a stream the client's tool would not have.

The prototype's sample (EXPLORER-SCOPE-0, the first 3 entries of each of 372 archives) found
27 of 858 not reproduced by the C zlib 1.4 at level 6; the whole client's rate is lower, 0.48%.
Which compressor or level wrote the 1,524 is not known: the next step is to try the other
levels and strategies on them alone.
