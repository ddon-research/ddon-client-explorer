# Handoff: plan-LAST-READERS-3 (037 B2073)

State: done. rPriorityThink and rPawnAIAction read their one client file each and write it back byte for byte, with the two element classes of the PC build 03040008.

## The lead number

`verify` from the release CLI over `D:/DDON_02030004/nativePC/rom`:

| Where | Lead line |
|---|---|
| main ae3773e, before (LAST-READERS-2's handoff) | 289 of 291 (the brief's 289 of 295 counts M-295-1's four new classes) |
| 6ff3d0e (this branch, main 93e6a52 merged) | **291 of 291**; 0 classes with files and no reader |
| f8ed693, the tip (main 6b1b94b merged, which carries M-295-1) | **295 of 295**; 0 classes with files and no reader; classes framed 2 |

This package moved it by 2. Per class on the tip: `rPriorityThink rTbl2 1 1 1 load-deep` and `rPawnAIAction rTbl2 1 1 1 load-deep`.

## Where the code is

- Lane `D:/ddon-client-explorer-wt/montage-1`, branch `last-readers-3`, tip `f8ed693`, every commit signed (`G`), nothing pushed.
- Commits over main ae3773e: 8f5c1de (merge of `last-readers-2-paa-wip`; one conflict in `members.rs`, the WIP's side kept), 7b536ef (the readers), b2d09f1 (merge of main 93e6a52), 6ff3d0e (clippy), f8ed693 (merge of main 6b1b94b, clean).
- The tip holds main: `git merge-tree --write-tree main HEAD` gives `831cc5ea…`, which is the tip's tree.

## What changed

- **The generator (`xtask/src/tbl2.rs`, `source.rs`):** `SUPPLIED` replaces `INLINED_LOADS`. It holds four texts, each named by the binary and the functions' addresses. `Source::supply` indexes a text, and each method the text defines replaces the sources' bodies of that method, so a stubbed `load` gives way.
  - `cPrioThkCmdIsPhotoAct`: registered at 0x1A66F70, derives from cPrioThkCmdIsBase, and takes its base's `load` (0xAE7780, the bool mIs).
  - `cPrioThkCmdAddEnemyHp::load` 0xAE6D90 and `cPrioThkCmdAddEnemyRange::load` 0xAE6E10: each reads mFilter, then mIsMax or mIsFar. These replace the sources' `DDON_STUB`s. The file uses neither class, but a stubbed variant refuses the whole list.
  - `cPawnActInterPhotoAction`: registered at 0x1A3B9C0, `load` 0x8D0180, `save` 0x8D32F0. It reads an f32 and a u32 into the first two members. The text names them as its base's mLifeFrame and mDisableNotice, as every sibling's `load` reads them first. That naming is an inference: the PC build registers no property names for them.
  - Each of those texts is cited as `2022_01_29_DDO_DUMP_FIX.exe (PC build 03040008)`.
- **Citations in the output:** each variant of a DTI-chosen enum now names the files its declaration and its `load` come from. So `classes.rs` cites the PC executable and these addresses for the three PC-loaded classes. Every other variant's doc line gained its header and `.cpp` (generated churn).
- **The files:** `priothk.ptk` has 192 codes and 696 commands, one of them the photo action test. `pwact_tbl.paa` has 354 actions and 614 interfaces; the one PhotoAction holds 150.0 and 0, its constructor's defaults.
- **PS4 route:** both are `Ps4Route::Same`, as every generated rTbl2 class is: each value is at its own width, with no pointer. The PS4 build has neither PC class, so a PS4 file never holds their ids. The layout of the rest does not differ.
- **The catalog row:** "a class without a reader" moved from `paa` to `cdt` (rAIConditionTree, a DTI class with no reader). No class that M counts is left without a reader: M-295-1's rLinkageEnemy (`.lae`) landed on main with its reader, so `lae` would have broken at that merge. `cdt` is a class M does not count, because it has no client file.
- `unread.txt` lost rPawnAIAction and rPriorityThink. Schemas were added for both classes, and `rWeatherInfoTbl.schema.json` changed with its variants' doc lines.

## Rows

- `crates/ddon-client/tests/pawn_ai.rs`, 27 rows:
  - the round trips: no record, one, and many, for each class;
  - each command's DTI id and reads (IsPhotoAct, AddEnemyHp, AddEnemyRange, and one class from the sources);
  - the PhotoAction and the none interface (MtObject's id);
  - empty files, ids no class has, and trailing bytes, for each class;
  - another version kept as bytes;
  - 6 field-table rows.
- `xtask/src/tbl2/tests.rs`: 3 rows (92 to 95). A supplied load replaces a stub; a supplied class reads by its base's load; a text without the load leaves the stub refused.
- Conformance `tbl2`: a new row, `the_pawns_priorities_give_their_commands_and_write_back`. The paa row now asserts 354 actions and one PhotoAction.

## Gates

| Gate | Result | Seconds |
|---|---|---|
| `cargo xtask check` (on 6ff3d0e) | ok: schemas 0.2, lint 12.3, deny 4.3, coverage 551.4 | 570 |
| First `check` (b2d09f1) | failed in clippy: `expect` in a helper returning `Result` (fixed in 6ff3d0e) | 222 |
| `cargo xtask conformance tbl2`, `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` | 3 of 3 ok (the rows 0.03 s; the debug build was cold) | 286 |
| `cargo xtask tbl2 --source D:/ddon-data-s2 --check` | current: 166 of 169 classes, framed 21 of 57 | about 5 |
| xtask tbl2 tests with `DDON_DATA_S2` | 95 passed | 24 (the tests) |
| `pawn_ai` + `catalog` | 27 + 34 passed | under 1 |
| release build + `verify` (tip f8ed693) | 295 of 295 | build 657, verify 140 |

- After the last merge of main (f8ed693): I reran the schemas check, the catalog and pawn_ai rows, and `verify`. The full `check` was not rerun, because the merge was clean in files this branch does not touch.
- The first release build failed in rustc with "memory allocation of 1044480 bytes failed" (STATUS_STACK_BUFFER_OVERRUN): the machine was under load. The retry with `-j 8` passed.

## Notes

- D had 34 GB free at the end, near the brief's 30 GB floor. The lane's `target/` holds debug, release, xtask and llvm-cov builds.
- `target/lr3_patch.py` in the lane is an empty file I created by mistake. It sits in the ignored `target/` and is left in place.
- Scratch logs (check, verify) are under the agent worktree's `target/scratch/last-readers-3/`. They are not committed.
