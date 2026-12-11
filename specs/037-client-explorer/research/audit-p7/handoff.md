# plan-AUDIT-P7: the audit on explorer main f813433 (B2095, B2149)

Explorer main **f813433**, branch `audit-p7` in `D:/ddon-client-explorer-wt/model-vertex-1`, no code change. The binary is a release `ddon-client-explorer.exe` built once (`cargo build --release --locked -p ddon-cli`, `CARGO_BUILD_JOBS=8`, 571 s). The client is `D:/DDON_02030004/nativePC/rom`, read only. Run 2026-12-06.

## The lead: unchanged, 295 of 295

| Number | 2026-12-04 (REGIONS-MATERIAL-1 tip) | Today (f813433) | Command, wall |
|---|---|---|---|
| M (classes with files) | 295 | **295** | `verify <rom>`, 64 s |
| Classes read | 295 | **295** | the same |
| Classes writing back | 295 | **295** | the same |
| Files carried | 0 | **0** | the same |
| Classes framed | 0 (main 5cf66f1) | **0**: every class row with files is `load-deep` (294 rows, rArchive's two formats have no level) | the same |
| Files read and written back | 336,475 (walking `rom` alone) | **356,445 of 356,445** (`rom` and the folders beside it; 16,925 ARCC and 1,995 ARCS archives among them) | the same |
| Archive entries by class | 319,556 at 273 classes (12-03) | **319,553 of 319,558** read and written back at 291 entry classes; 0 carried | `verify --entries <rom>`, 98 s |

- `verify.txt:312` and `verify-entries.txt:609` end `lead: classes read 295 of 295; classes writing back 295; files carried 0`. Both exit 0. No class row has a first failure.
- The 2 extra entries (319,558, not 319,556) come from the folders beside `rom`: `verify` now walks them. `nativePC/sa/DX9/launcher.arc` and `root.arc` are the only archives outside `rom`. `index` over `rom` alone still counts 319,556 records (`index.txt`).
- The walls are lower than 12-04's 346 s: the files were in the OS cache.

### Findings: 5 archive entries the entry census reads by no class

`verify-entries.txt:604-607`:

- **`02358e1a`, 2 entries, 8,360,712 bytes.** These are new to the census. They come from the two launcher archives under `nativePC/sa/DX9/`, the only archives `verify` reads outside `rom`. No class in the catalog has that type id. The project's coverage rule makes this a gap to close: proposed as a backlog item below.
- **`53dec7d3`, 3 entries, 386 bytes.** This is rLinkageEnemy's id. Its loose `.lae` files are read and round-trip (`verify.txt`, the rLinkageEnemy row: 3 of 3). The entry census still looks classes up by DTI id, and the DTI table has no name for this id, so its 3 entries stay unread. This was known at LEDGER-1, and M-295-1 added the reader without mapping the id. Proposed as a backlog item below.

Neither one reopens a class: every class with files reads and round-trips.

## The full conformance once

`cargo xtask conformance` with no filter (every row in release, milestone rows included), `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`, exit 0, **3,361 s** (the release test build included).

| Crate | Rows passed | Failed | Seconds |
|---|---|---|---|
| ddon-cli | 97 | 0 | 1,078.8 |
| ddon-client | 18 | 0 | 25.2 |
| ddon-client-fs | 1 | 0 | 7.9 |
| ddon-export | 36 | 0 | 909.9 |
| ddon-gui | 1 | 0 | 26.8 |
| ddon-schema | 32 | 0 | 81.7 |
| **All** | **185** | **0** | |

- Among the rows: 18,918 archives repacked from their extraction, 18,918 identical. `mod diff` and `mod build` sampled 1,892 archives with 0 failed.
- **Reported `unavailable`, never passed (`conformance.cut.txt`):**
  - the shader disassembly and HLSL compile: no `fxc` on PATH. The packages still pack back byte for byte.
  - the PS4 shaders: `DDON_PS4_CLIENT_DIR` names no folder.

## Field values against the engine's

- **The engine side:** the reconstructor's field dump from the newest harness bundle, `output_2026-12-06_024_merge1151.harness/runs_<root>.jsonl`. 163 table roots dumped records (the plan says 164).
- **The explorer side:** `export --to json` on the same loose file.
- **The sample:** 10 files a root, seed 2095 (`fields_sample.py`, output `fields_sample.json`, 84 s).
- **How a field is matched:** the dump field's name, with MT's `m` prefix dropped, against the document record's key, ignoring letter case and underscores. Floats compare by their bits. A field the document holds as no scalar is not compared, and is never counted equal.

| Count | Value |
|---|---|
| Roots | 163 |
| Files sampled | 756 |
| Files compared | 710 |
| Fields equal | **150,049** |
| Fields differing | **0** |
| Fields not compared | 64,286 (dump `unprinted`, a key the document names otherwise, or an array or struct value) |
| Exports failed | 0 |

- **No class reopens.**
- **The 46 sampled files not compared:**
  - 35 are empty tables (0 records on both sides). They are in rBitTable, rEmScaleTable, rEmSoundTable, rIKCtrl, rLegCtrl, rRageTable, rReaction and rTbl2ChatMacro.
  - rShotReqInfo2 (10): the dump prints only `mData`, as `unprinted`.
  - rEmblemColorTable (1): the dump prints only `mColorNo`, and the document's records hold the colour's bytes `rr gg bb aa`.
- **12 roots have no field compared** (`totals.roots_no_field_compared`). The causes are the same three: empty tables, `unprinted` members, or keys the document names otherwise.
- **What the sample does not prove:** a member the dump omits or does not print. That is the plan's own false-pass row for S3.

## B2149: the mod route on today's build

| Step | Command (scripts unchanged) | Result on f813433 | As before |
|---|---|---|---|
| Motion 3 and 4: the Blender loop, Leo's `np400000_co` motion 6 | `motion-import-nodes-1/scripts/run_check.sh <exe> <work>`, 84 s | unedited at 30 fps: `identical`, 8,584 kept, exit 0. Three edits at 30 fps: `changed`, 5 relaid, exit 0. Re-export against the edit: largest rotation 0.1422 degrees, translation 0.0000. 24 fps: 27 `not-applied` off the 1/30 s grid, exit 1, refused by name as designed. | the same as MOTION-IMPORT-NODES-1's numbers (`motion-check.txt`) |
| Enemy 5 and 6: the goblin `mod build` and `mod check`, motion 1 | `mod-check-1/scripts/run_loop_enemy.sh <exe> <work> 1`, 14 s | build exit 0 (2 files). Check exit 0: 0.0042 cm over 7,774 vertices, 0.0560 degrees over 48 channels, 255 of 255 entries read back, 253 of 253 unchanged byte for byte. | the same as MOD-CHECK-1's (`goblin-loop-m1.txt`) |
| The goblin, motion 0 (a `D_MOTION` sharer; outside the cell, a limit by name) | the same script, motion 0 | `mod build` exit 1 with 3 `not-applied` findings (tracks 5, 23, 26: "does not give the document's values within one step"). MOD-CHECK-1 had 22. | improved by MOTION-RELAYOUT-2 (`goblin-loop.txt`) |

**The mod route's cells motion 3, motion 4 and enemy 5 hold on f813433.** 24 of 24 now rests on today's main.

## Proposed backlog items (037)

1. **SA-LAUNCHER-ENTRIES:** the 2 entries of type id `02358e1a` (8.36 MB) in `nativePC/sa/DX9/launcher.arc` and `root.arc`, read by no class. Name their class from the launcher's code, then read and write them back. This adds a class to M once it is named, so it moves the lead's denominator.
2. **LAE-ENTRY-ID:** the entry census maps `53dec7d3` to rLinkageEnemy, the class its loose files already read as. 3 entries become read; moves no count.

## Files

All of them are in this folder.

- `verify.txt`, `verify-entries.txt`, `index.txt`: whole outputs. Each is under 30 KB.
- `fields_sample.py`, `fields_sample.json`.
- `motion-check.txt`, `goblin-loop.txt`, `goblin-loop-m1.txt`.
- `conformance.cut.txt`.
