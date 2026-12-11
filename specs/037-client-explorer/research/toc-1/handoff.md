# TOC-1 handoff (037 B2153)

Explorer branch `toc-1` in `D:/ddon-client-explorer-wt/verify-unread-1`: commit f331080 (the change), then 31b13cb (main c853551 merged in). Nothing pushed. Moves none of 037's counts; it is the GUI tree's base.

## What landed in the explorer

- **Tables from the prefix:** this was already in `ArchiveIndex::build` (64 KiB first read, one more read when the table is longer). New: `ArchiveTable::byte_len`, so the read prefix is cut to the table's own bytes for the cache.
- **Single-entry reads:** already in `ArchiveIndex::read_entry`. New: rows that count the bytes read.
- **The tree's extension filter** (the user's addition): `ArchiveIndex::tree_entries()` keeps a record when `catalog::by_extension(extension_of(type_id))` finds a class, and counts every other record by extension in `TreeEntries::skipped`. Nothing is dropped silently.
- **The cache:** `TableCache` (postcard, magic `DDONIDX1`) keeps each archive's table bytes under a `Stamp` (size and modified time). `ArchiveIndex::build_cached` moves the unchanged tables out of the old cache and reads only the changed archives' prefixes. `stamps()` stats the listed archives without walking the folder.
- **CLI:** `index [--dir] [--cache FILE [--rescan]]` prints the archives, id lists and records, the kept and skipped counts (each skipped extension with its count), the unindexed archives and `tables <n> cached <m> read`. It is also in the README's table.
- **New dependency:** postcard 1.1 (MIT OR Apache-2.0), which pulls in cobs and embedded-io (MIT OR Apache-2.0).

## The index measured (release build, `D:/DDON_02030004/nativePC/rom`)

The machine was at 100% CPU from other agents during every run (`Win32_Processor.LoadPercentage` 100), so wall times vary up to fourfold between runs. The ranges below are the runs I made.

| Run | Wall | Peak working set |
|---|---|---|
| Before: walk + every table read (`index`), warm | 15 to 25 s (one outlier 70 s) | 178 to 179 MB |
| First run of the session (closest to cold) | 17.7 s | not measured |
| `--cache`, first run (walk, read, write 26.7 MB cache) | 25 s | not measured |
| **After: `--cache`, from the cache (stat 18,918 archives, no walk, 0 tables read)** | **1.2 to 2.2 s (one 4.2 s)** | 240 to 272 MB |
| `--cache --rescan` (walk, all tables from the cache) | 14 s | not measured |

- **Cold is unavailable.** No standby-list flush tool is on the machine, and running a downloaded, elevated one was out of scope.
- **The walk dominates.** `fd -e arc` alone took 28 to 47 s under the same load. `rom` holds 176,799 folders, and only 919 of them hold archives. The rescan with every table cached (14 s) against the cached list (2 s) puts the walk at about 12 s of a 15 to 20 s build. The 18,918 prefix reads are the rest.
- **What the cache costs:** about 60 MB more peak memory (the decoded cache beside the index).
- **The rule for the GUI:** open from `--cache`'s list, then rescan in the background to find archives a patch added.

Counts (the `index-*.out.txt` files): 16,923 resource archives, 1,995 ARCS, 319,556 records, 0 unindexed.

## The extension filter on the client

- **Kept:** 317,558 records in 290 extensions.
- **Skipped:** 1,998 records in 2 extensions:
  - `arc`: 1,995 records (rArchive entries, no catalog class);
  - `53dec7d3`: 3 records (a DTI id the type table does not know).
- **Extensions shared by two classes:** none. None of the type table's 292 extensions is shared, so there is no shared-extension row. The filter uses `catalog::by_extension` as it is.

## Rows

All in `crates/ddon-client-fs/tests/index.rs` unless marked: 33 tests in 1.0 s, and the CLI's `archives` suite 16 in 0.26 s.

- `a_large_archive_is_indexed_from_its_first_bytes`, 3 rows (ARC and ARCC with the table inside the first read; ARCC with 900 records, past it). Each counts the bytes read exactly: 65,536, or 65,536 plus 72,008, from a file of over 4 MB.
- `one_entry_reads_from_its_stored_bytes_alone`, 4 rows (compressed and stored-block content, in ARC and ARCC). The bytes read equal `datasize`, between 1 MiB neighbours.
- `the_tree_keeps_the_catalog_s_extensions_and_counts_the_others`, 3 rows (`tex` kept; `arc` skipped; an unknown id's `00000007` skipped). Plus the tree's order row.
- `a_cached_table_is_taken_while_its_archive_s_stamp_holds`, 5 rows (no cache, unchanged, resized, touched, removed). Each checks the reused and read counts, the cache's archives and the same records as a direct build.
- `a_file_that_is_no_cache_is_refused`, 3 rows.
- In the CLI's `tests/archives.rs`, `index_counts_the_tree_s_records_and_reuses_its_cache`, 4 rows (uncached, first, second, rescan).
- In conformance `archive`, `a_large_archive_reads_its_table_and_one_entry_alone`, 2 rows:
  - `character_edit_001.arc`: 741 records, table from 65,536 of 212,979,144 bytes;
  - `st0200.arc`: 786 records, 65,536 of 159,965,056 bytes;
  - each archive's largest and smallest entry read from exactly its stored bytes (`conformance-archive.log`).

## Gates

| Gate | Seconds |
|---|---|
| Focused rows (fs `index` and CLI `archives`, built) | 1.0 and 0.26 |
| `cargo xtask conformance archive` (`DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`) | 377 in all, almost all of it building the debug test binary on a cold lane target; rows 0.32 s (2 of 173 run) |
| `cargo xtask check` (on the merged tip 31b13cb) | 789, exit 0 (coverage 398; ddon-client-fs 94.0%, workspace 88.2%; steps in `check-steps.log`) |
| `git merge-tree --write-tree main HEAD` | clean: 932ab28b, the tip's own tree (31b13cb) |

## Observed, not fixed

zlib-bitexact-rs's `deflate.rs:225` panics with "attempt to subtract with overflow" in a debug build on 4 MiB of noise. 1 MiB is fine, and release builds do not check the overflow. It is a lead for the fork; the rows use 1 MiB.
