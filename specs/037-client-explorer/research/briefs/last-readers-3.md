Slots: none.

# Brief: plan-LAST-READERS-3: rPriorityThink and rPawnAIAction read and written back with their two PC classes (037 B2073)

Role: implementer, plan-LAST-READERS-3. Backlog B2073 (037). Size S-M. Time box: 2 hours 30. At 2 hours 15, commit and end with a handoff.

IDA: none.

## Why

The lead number of spec 037: classes read and written back byte for byte, of 295. It is **289** on explorer main ae3773e. **This package moves it by 2, to 291.**

LAST-READERS-2 stopped each class's single file on an element class no season 2 source names. DTI-IDS-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/dti-ids-1/report.md`; read it whole, with its `scripts/ptk_walk.py` and `paa_walk2.py`) named both classes in the PC 03040008 executable `2022_01_29_DDO_DUMP_FIX.exe`:
- **0x6901500b is `cPrioThkCmdIsPhotoAct`:**
  - it derives from `cPrioThkCmdIsBase`, and its registration is at 0x1A66F70;
  - its `load` is inherited (0xAE7780) and reads one bool into `mIs`;
  - with it, `priothk.ptk` reads 26,603 of 26,603 bytes (192 of 192 codes).
- **0x1392b6e7 is `cPawnActInterPhotoAction`:**
  - it derives from `cPawnActInterBase`, and its registration is at 0x1A3B9C0;
  - its `load` (0x8D0180) reads an f32, then a u32, and its `save` (0x8D32F0) writes the same;
  - its constructor's defaults are 150.0 and 0;
  - with it, `pwact_tbl.paa` reads 79,044 of 79,044 bytes (354 records).

These are leads from another build. Every byte of both files is read, and the one PhotoAction instance holds the constructor's defaults. The readers cite the executable and these addresses, and say it is build 03040008.

## Do

1. **rPriorityThink:**
   - add `cPrioThkCmdIsPhotoAct` to the DTI-chosen command list LAST-READERS-2 built (the generator's `readMtArrayEx`);
   - a class without its own `load` takes its base's;
   - register the class, with its rows, a conformance row, and `verify` 1 of 1.
2. **rPawnAIAction:**
   - start from side branch `last-readers-2-paa-wip` (442f045), which has the inlined `cPawnActInter` load;
   - add `cPawnActInterPhotoAction`;
   - register the class, with its rows, a conformance row, and `verify` 1 of 1.
3. **PS4 route:** each class gets `Same` or `Refused` by name. The PS4 build lacks both element classes.
4. **The catalog test's "class without a reader" row:** when no unread class is left in `rom`, move it to a class M counts that still has none (M-295-1 may still be reading the four new ones), or drop the row and say why.

## Where you work

- **The lane:** the explorer is its own repository. Your code lane is `D:/ddon-client-explorer-wt/montage-1` (LAST-READERS-2's lane, merged, its build warm). Start the branch there:
  - `git -C D:/ddon-client-explorer-wt/montage-1 switch -c last-readers-3 main` (main is ae3773e or later);
  - then `git -C D:/ddon-client-explorer-wt/montage-1 merge last-readers-2-paa-wip`.
- **Build and disk:** no `CARGO_TARGET_DIR`. D has about 65 GB free: stop and say so under 30 GB.
- **Scratch and handoff files:** scratch goes under your agent worktree's `target/scratch/last-readers-3/`. Anything the handoff cites is committed under `specs/037-client-explorer/research/last-readers-3/` on your agent worktree's branch.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - the domain takes bytes and reads no file;
  - a layout cites its source by function and address;
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - tests go in `tests/`, as rstest tables, through public entries;
  - no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, and no committed game file.
- **Other lanes:** M-295-1 (lane verify-unread-1) and REGIONS-MONTAGE-1 (font-read-1) work at the same time. Merge main before you hand back.

## Gates

| Gate | Seconds |
|---|---|
| The xtask's `check` | about 400 to 650 |
| `cargo xtask conformance tables tbl2`, with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` | about 160 |
| `verify` from the release CLI | about 130 to 670 on a loaded machine |
| Your rows | seconds |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- both classes 1 of 1 in `verify`, with their citations;
- the lead line before and after (289 to 291 of 295, or as M-295-1 has moved it);
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/last-readers-3/handoff.md`, with each gate's seconds.
