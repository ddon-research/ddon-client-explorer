# Handoff: plan-LEDGER-1 (037 B2093, plan-P0)

2026-12-03, 22:03Z to 2026-12-04, 00:10Z (2 h 07 of the 3-hour turn). State: done, all four
steps. The lead number moved by 0 through this package, as briefed: `verify` now prints it.
On the tip, which holds main with both reader lanes merged, it reads **273 of 291**.

## The tip

- Lane `D:/ddon-client-explorer-wt/core-1`, branch `ledger-1`, tip `c9ac263`, signed, clean.
  It holds main `388a6f2` (merged at `bec82b8`, no conflict).
- `git merge-tree --write-tree main HEAD` = `43a940472df75480b2c85d9946976806e42bf322`, clean.
- Step 1 was handed over at `a4cedf5` and is in main (`410ec5d`). The commits after it:

| Commit | What |
|---|---|
| `502e75b` | export: a file's class is found by its extension as spelled, then without case (step 3) |
| `ab06f9b` | verify: each class's level, the files kept whole, the regions' bytes, the lead line (step 2) |
| `d94362b` | `verify --entries`: every archive entry read by its class (step 4) |
| `03993e1` | an entry that is an archive is written back as one, its own entries read in turn |
| `3782d22` | the entry summary counts an archive format's lines as one class |
| `bec82b8` | merge of main |
| `c9ac263` | the 13 classes the two lanes gave a reader leave `unread.txt` (31 to 18 lines) |

## Done, against the brief

**Step 1, the three collision points** (in main since `410ec5d`):
- `crates/ddon-cli/tests/conformance/unread.txt`, one class per line. The row fails on a
  class with files and no reader that the file does not name. A line whose class has a
  reader is reported and tolerated, so a reader package does not touch the file. A strict
  list would have made the two running lanes conflict: git refuses two deletions of
  neighbouring lines (measured with `git merge-file`), and their 13 classes are neighbours
  of each other in four places. Both lanes merged after it without touching the file.
- `lib.rs`: one doc line per module, sorted, `//! - [`name`] (rClass)`.
- Schemas: each class's schema comes from a generator of its own, and a generic type's
  definition carries its parameter (`List_CAISensorNodeRes`, `Tbl2Body_CBitTable`,
  `Slot_MsgData`). 295 definitions renamed once; the 266 files are equal to the old ones but
  for the names (`schema_iso.py` beside this file: 0 differ). The two lanes then added 13
  schema files and rewrote none of the others (`git diff --stat` of the merge at `bec82b8`).

**Step 2, the ledger.** `verify`'s class line is now
`class, format, files, read, round trip, level, carried, region bytes, first failure`, and
its last line is the lead:

    lead: classes read 273 of 291; classes writing back 273; files carried 0; classes framed 8

- Levels over the 272 classes with loose files (rArchive apart): **264 load-deep, 8 framed,
  0 carried**. Files carried: **0 of the 316,783** class files read (335,701 with the 18,918
  archives); this is measured on every file of every class (`version_status()` of the model
  read), so the 27 classes the static check left out have their number: 0.
- A model says what it keeps as bytes: `Resource::region()`, set by the resource
  attribute's new argument `region = V34.data`. The 8 framed classes, with each region's
  bytes over every file and its share of the files' bytes (`framed-share.tsv`):

| Class | Files | Region bytes | Share of the files |
|---|---|---|---|
| rMaterial | 14,122 | 43,599,932 | 0.801 |
| rDDOModelMontage | 2,038 | 7,593,120 | 0.982 |
| rMotionList | 1,818 | 380,848,240 | 0.998 |
| rDDOModelMontageEm | 336 | 520,128 | 0.972 |
| rArchiveListArray | 256 | 2,311,436 | 0.843 |
| rRigidBody | 83 | 32,688 | 0.228 |
| rSoundDirectionalSet | 1 | 72 | 0.209 |
| rSoundCurveSet | 1 | 7,464 | 0.076 |

**Step 3, the uppercase extensions.** `export` lowercased the extension before the catalog
lookup, so the 5 classes whose extension has a capital were no class's: rDamageSpecialAdj
(`damage_spAdj`), rErosionShakeConvert (`ero_addTime`), rErosionSmallInfoRes
(`eroSmall_info`), rErosionSuperInfoRes (`eroSuper_info`), rOcdImmuneParamRes (`oIp`).
`crates/ddon-cli/tests/export_extensions.rs` has 8 rows through `run` (the five, the
capital in lower and in upper case, a lowercase extension in upper case); 7 failed before
the fix.

**Step 4, the entry census** (26 minutes of its 2 hours). `verify --entries` reads every
archive entry by the class its DTI id names, writes it back and compares:

- **319,556 entries**: 318,777 read and written back byte for byte in 273 classes (1,995
  of them are archives inside archives, id lists, written back through the container), 776
  in the 18 classes with no reader, 3 of an id the DTI table does not know (`53dec7d3`,
  386 bytes, the loose `.lae` files).
- **M is confirmed: 291** (290 with rArchive apart). The entries name the same classes as
  the loose trees: 273 read on both sides, the same 18 unread with 776 files and 776
  entries, the regions' bytes the same sum, 434,913,080. One class differs in number,
  rPlayerExpTable with 2 loose files and 1 entry (`loose_vs_entries.py`).
- 0 entries carried, the same 8 classes framed.
- The cited lines of the run are in `verify-entries.cut.tsv`.

## Gates, on the tip `c9ac263`

| Gate | Result | Seconds |
|---|---|---|
| xtask `check` | exit 0 | steps 643 s (schemas 2.8, lint 174.9, deny 23.2, coverage 442.1) on a loaded machine; 208 s on the run before the merge (lint 14.7, coverage 190.6) |
| xtask `conformance only_fall gui framed` | 3 passed, exit 0 | tests 23.9 s (10.6 s before the merge); 258 s wall with the debug rebuild |
| release `verify <rom>` | exit 0, 335,701 of 335,701 files | 64, 69, 72, 113 and 89 s over five runs (72 s on main before this package) |
| release `verify <rom> --entries` | exit 0 | 111, 106 and 119 s |

The census is an option because it adds about 40 s; the plain run stays what it was.
The unfiltered `conformance` was not run.

## What a reader package does now

Its modules, its tests, its schema files, one `catalog.rs` line and one `lib.rs` doc line.
It leaves `unread.txt` alone. If its class keeps a region to the file's end as bytes, the
resource attribute names it (`region = V2.data`): without that the ledger counts the class
load-deep. Nothing checks this yet; the 13 classes merged today have no such field (`rg ':
Rest'` over the merged tree finds the 8 only).

## What is left

Nothing of the brief. Two limits of the meter, each moving no count:

- **"load-deep" here means no file kept whole and no region to the file's end.** A buffer in
  the middle of a file kept as bytes (the plan's sample names rEffectList at 1.00) is not
  seen by the ledger, so 264 is an upper bound on the plan's load-deep. Counting it needs
  each model to report its byte buffers; it would move "classes framed" up, the lead number
  by 0.
- **The stale-line report is the only prompt to prune `unread.txt`.** It is at 18 lines for
  18 unread classes on the tip.

No `AGENTS.md` change. No receipt ledger: the brief's gates run in the explorer's
repository, and this file is the hand-back the brief names.
